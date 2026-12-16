use crate::{
    ax::{Registry, Snapshot},
    capture,
    config::Settings,
    desktop::{Monitor, Rect, Window},
    vision,
};
use rayon::prelude::*;
use serde::Serialize;
use std::time::{Duration, Instant};

// A busy registry delays every window. Let discovery borrow up to 14 ms
// from provider queries while keeping the original 60 ms deadline.
const DISCOVERY_LIMIT: Duration = Duration::from_millis(28);
const PROVIDER_LIMIT: Duration = Duration::from_millis(46);
const SCAN_LIMIT: Duration = Duration::from_millis(60);

fn provider_deadline(start: Instant, ready: Instant) -> Instant {
    (ready + PROVIDER_LIMIT).min(start + SCAN_LIMIT)
}

fn discover(start: Instant) -> Result<Registry, &'static str> {
    let end = start + DISCOVERY_LIMIT;
    Registry::find(end).map_err(|_| {
        if Instant::now() >= end {
            "registry-timeout"
        } else {
            "no-bus"
        }
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Filter {
    #[default]
    All,
    Fields,
    Buttons,
    Links,
    Windows,
}
impl Filter {
    pub fn accepts(self, role: u32) -> bool {
        match self {
            Self::All => true,
            Self::Fields => matches!(role, 12 | 40 | 52 | 61 | 76 | 77 | 79),
            Self::Buttons => matches!(role, 7 | 8 | 35 | 43 | 44 | 45 | 62 | 129 | 130),
            Self::Links => role == 88,
            Self::Windows => false,
        }
    }
}
#[derive(Clone, Default, Debug, Serialize)]
pub struct Target {
    #[serde(skip)]
    pub access: crate::adapters::Access,
    #[serde(skip)]
    pub identity: crate::labels::Identity,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ctrl_click: bool,
    pub rect: Rect,
    pub source: &'static str,
    pub role: u32,
    pub label: String,
    pub window: usize,
}
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    #[serde(skip)]
    pub id: String,
    pub adapter: &'static str,
    pub class: String,
    pub output: String,
    pub via: &'static str,
    pub api: usize,
    pub scaled: usize,
    pub visual: usize,
    pub regions: Vec<Rect>,
    pub api_us: u64,
    pub vision_us: u64,
    pub capture_error: Option<String>,
}
#[derive(Default, Debug, Serialize)]
pub struct Report {
    pub windows: Vec<Diagnostic>,
    pub targets: Vec<Target>,
    pub registry_us: u64,
    pub total_us: u64,
}

pub fn labels(n: usize, s: &Settings) -> Vec<String> {
    use std::collections::VecDeque;
    let alphabet = s.alphabet.as_bytes();
    let half = alphabet.len().div_ceil(2);
    let mut leaves: VecDeque<Vec<u8>> = alphabet.iter().take(n).map(|c| vec![*c]).collect();
    // Expand full leaves only, so no complete code can prefix another.
    while leaves.len() < n {
        let mut prefix = leaves.pop_back().unwrap();
        let chars = if !s.alternate {
            alphabet
        } else if alphabet[..half].contains(prefix.last().unwrap()) {
            &alphabet[half..]
        } else {
            &alphabet[..half]
        };
        let count = (n - leaves.len()).min(chars.len());
        for c in chars.iter().take(count).rev() {
            prefix.push(*c);
            leaves.push_front(prefix.clone());
            prefix.pop();
        }
    }
    let mut codes: Vec<_> = leaves
        .into_iter()
        .map(|b| String::from_utf8(b).unwrap())
        .collect();
    if s.spread_initials() {
        codes.sort_by_cached_key(|x| x.bytes().rev().collect::<Vec<_>>())
    } else {
        codes.sort_by_key(|v| v.len())
    }
    codes
}
fn gather(
    w: &Window,
    reg: Result<&Registry, &'static str>,
    opt: &Settings,
    end: Instant,
) -> Snapshot {
    if opt.filter == Filter::All
        && (opt.strategy == "vision"
            || (opt.strategy == "auto"
                && opt
                    .visual_apps
                    .iter()
                    .any(|a| w.class.eq_ignore_ascii_case(a))))
    {
        return Snapshot {
            via: "visual-request",
            ..Default::default()
        };
    }
    let reg = match reg {
        Ok(reg) => reg,
        Err(via) => {
            return Snapshot {
                via,
                ..Default::default()
            };
        }
    };
    // GPUI rebuilds its accessibility snapshot at the next frame. Leave
    // time for that frame only on Herdr, without slowing other windows.
    let adapter = crate::adapters::select(w, opt);
    let end = end + adapter.extra_time();
    match reg.scan(w, end, opt.link_mode) {
        Ok(mut snapshot) => {
            adapter.enrich(w, opt, &mut snapshot, end);
            snapshot
        }
        Err(_) => Snapshot {
            via: if Instant::now() >= end {
                "timeout"
            } else {
                "provider-error"
            },
            ..Default::default()
        },
    }
}
fn fallback_regions(w: &Window, ax: &Snapshot, opt: &Settings) -> Vec<Rect> {
    if opt.strategy == "atspi" || opt.filter != Filter::All {
        return vec![];
    }
    if let Some(regions) = crate::adapters::select(w, opt).fallback(w, ax) {
        return regions;
    }
    if let Some(area) = ax.dialog {
        return w
            .visible
            .iter()
            .filter_map(|r| r.clip(area))
            .flat_map(|shown| {
                if ax.items.is_empty() {
                    vec![shown]
                } else {
                    ax.holes.iter().filter_map(|r| r.clip(shown)).collect()
                }
            })
            .collect();
    }
    if ax.items.is_empty() {
        return w.visible.clone();
    }
    let mut holes: Vec<Rect> = ax
        .holes
        .iter()
        .flat_map(|r| w.visible.iter().filter_map(|v| r.clip(*v)))
        .collect();
    // A browser exposing its chrome only is a frequent failure without
    // renderer accessibility. Keep the toolbar, restrict vision to its body.
    if ax.items.iter().all(|i| i.rect.bottom() <= w.rect.y + 140)
        && w.rect.h > 380
        && ax.items.len() <= 16
        && holes.is_empty()
    {
        let top = ax
            .items
            .iter()
            .map(|i| i.rect.bottom())
            .max()
            .unwrap_or(w.rect.y)
            + 3;
        let body = Rect::new(w.rect.x, top, w.rect.w, w.rect.bottom() - top);
        holes.extend(w.visible.iter().filter_map(|r| r.clip(body)));
    }
    holes
}
fn output(
    m: &Monitor,
    registry: Result<&Registry, &'static str>,
    opt: &Settings,
    deadline: Instant,
) -> Report {
    let mut report = Report::default();
    let mut pending = Vec::new();
    let local: Vec<_> = m
        .windows
        .par_iter()
        .map(|w| {
            let t = Instant::now();
            let ax = gather(w, registry, opt, deadline);
            let dur = t.elapsed().as_micros() as u64;
            let regions = fallback_regions(w, &ax, opt);
            (w, ax, dur, regions)
        })
        .collect();
    for (index, (w, ax, api_us, regions)) in local.into_iter().enumerate() {
        report.windows.push(Diagnostic {
            id: w.id.clone(),
            adapter: crate::adapters::select(w, opt).name(),
            class: w.class.clone(),
            output: m.name.clone(),
            via: ax.via,
            api: ax.items.len(),
            scaled: ax.scaled,
            visual: 0,
            regions: regions.clone(),
            api_us,
            vision_us: 0,
            capture_error: None,
        });
        report.targets.extend(
            ax.items
                .into_iter()
                .filter(|i| opt.filter.accepts(i.role))
                .map(|i| Target {
                    identity: crate::labels::Identity::new(
                        Some(w),
                        w.rect,
                        if i.role == 79 {
                            ax.terminals
                                .iter()
                                .find(|r| r.has(i.rect.center()))
                                .copied()
                                .unwrap_or(i.rect)
                        } else {
                            i.rect
                        },
                        i.role,
                        &i.access,
                    ),
                    source: if i.access.web.is_some() {
                        "dom"
                    } else {
                        "atspi"
                    },
                    access: i.access,
                    ctrl_click: i.role == 88 && ax.terminals.iter().any(|r| r.has(i.rect.center())),
                    rect: i.rect,
                    role: i.role,
                    window: index,
                    label: String::new(),
                    pinned: false,
                }),
        );
        pending.extend(regions.into_iter().map(|r| (index, r)));
    }
    if opt.bar
        && opt.filter == Filter::All
        && opt.scope != "window"
        && opt.strategy != "atspi"
        && let Some(r) = m.bar
    {
        pending.push((report.windows.len(), r));
        report.windows.push(Diagnostic {
            id: String::new(),
            adapter: "bar",
            class: "desktop-bar".into(),
            output: m.name.clone(),
            via: "layer",
            api: 0,
            scaled: 0,
            visual: 0,
            regions: vec![r],
            api_us: 0,
            vision_us: 0,
            capture_error: None,
        });
    }
    if pending.is_empty() {
        return report;
    }
    // A single transfer per output. Only requested regions are segmented.
    let bounds = pending
        .iter()
        .map(|(_, r)| *r)
        .reduce(|a, b| {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            Rect::new(
                x,
                y,
                a.right().max(b.right()) - x,
                a.bottom().max(b.bottom()) - y,
            )
        })
        .unwrap();
    let shot = match capture::grab(&m.name, m.rect, bounds) {
        Ok(shot) => shot,
        Err(e) => {
            for (i, _) in pending {
                report.windows[i].capture_error = Some(e.to_string())
            }
            return report;
        }
    };
    let scale = shot.scale();
    let results: Vec<_> = pending
        .into_par_iter()
        .map(|(i, r)| {
            let t = Instant::now();
            let roi = r.translated(-bounds.x, -bounds.y).scaled(scale);
            let rects = shot
                .image()
                .crop(roi)
                .map(|img| vision::detect(img, scale, &opt.targets))
                .unwrap_or_default();
            (i, r, rects, t.elapsed().as_micros() as u64)
        })
        .collect();
    for (i, b, rects, dur) in results {
        let d = &mut report.windows[i];
        d.vision_us += dur;
        let rects = if let Some(w) = m.windows.get(i) {
            crate::adapters::select(w, opt).refine(w, opt, d.via, b, rects)
        } else {
            rects
        };
        for r in rects {
            let Some(rect) = r.translated(b.x, b.y).clip(b) else {
                continue;
            };
            if report.targets.iter().any(|t| {
                t.rect.has(rect.center())
                    || rect.has(t.rect.center())
                        && t.rect
                            .clip(rect)
                            .is_some_and(|p| p.area() * 4 >= t.rect.area() * 3)
            }) {
                continue;
            }
            report.targets.push(Target {
                identity: crate::labels::Identity::new(
                    m.windows.get(i),
                    m.rect,
                    rect,
                    0,
                    &Default::default(),
                ),
                ctrl_click: false,
                rect,
                source: "vision",
                role: 0,
                label: String::new(),
                window: i,
                ..Default::default()
            });
            d.visual += 1;
        }
    }
    report
}
pub fn select(mut screens: Vec<Monitor>, s: &Settings, cycle: usize) -> Vec<Monitor> {
    if s.scope == "all" && cycle == 0 && s.mode != "recursive_grid" {
        return screens;
    }
    let i = (screens.iter().position(|m| m.focused).unwrap_or(0) + cycle) % screens.len();
    let mut screen = screens.remove(i);
    if s.scope == "window" {
        screen.windows.truncate(1)
    }
    vec![screen]
}
// A streaming agent can scroll between showing the overlay and typing a
// hint. Recheck the terminal region and the link without capturing pixels.
pub fn link_present(monitors: &[Monitor], rect: Rect, words: bool) -> bool {
    let Some(w) = monitors
        .iter()
        .flat_map(|m| &m.windows)
        .find(|w| w.class == crate::herdr::CLASS && w.visible.iter().any(|v| v.has(rect.center())))
    else {
        return false;
    };
    let start = Instant::now();
    Registry::find(start + DISCOVERY_LIMIT)
        .and_then(|r| r.scan(w, start + Duration::from_millis(96), words))
        .is_ok_and(|ax| {
            ax.terminals.iter().any(|area| area.has(rect.center()))
                && ax.items.iter().any(|i| i.role == 88 && i.rect == rect)
        })
}
pub fn scan(screens: &[Monitor], s: &Settings) -> Report {
    let start = Instant::now();
    if s.filter == Filter::Windows {
        let mut report = Report::default();
        for m in screens {
            for w in &m.windows {
                if let Some(&rect) = w.visible.iter().max_by_key(|r| r.area()) {
                    let window = report.windows.len();
                    report.windows.push(Diagnostic {
                        id: w.id.clone(),
                        class: w.class.clone(),
                        output: m.name.clone(),
                        via: "compositor",
                        adapter: "window",
                        api: 0,
                        scaled: 0,
                        visual: 0,
                        regions: vec![],
                        api_us: 0,
                        vision_us: 0,
                        capture_error: None,
                    });
                    report.targets.push(Target {
                        window,
                        rect,
                        source: "window",
                        identity: crate::labels::Identity::new(
                            Some(w),
                            w.rect,
                            rect,
                            0,
                            &Default::default(),
                        ),
                        ..Default::default()
                    });
                }
            }
        }
        report.total_us = start.elapsed().as_micros() as u64;
        return report;
    }
    let registry = if s.strategy == "vision" && s.filter == Filter::All {
        Err("visual-request")
    } else {
        discover(start)
    };
    let ready = Instant::now();
    let mut report = Report {
        registry_us: ready.duration_since(start).as_micros() as u64,
        ..Default::default()
    };
    let deadline = provider_deadline(start, ready);
    let registry = registry.as_ref().map_err(|&reason| reason);
    let results: Vec<_> = screens
        .par_iter()
        .map(|m| output(m, registry, s, deadline))
        .collect();
    for mut v in results {
        let offset = report.windows.len();
        for t in &mut v.targets {
            t.window += offset
        }
        report.windows.extend(v.windows);
        report.targets.extend(v.targets)
    }
    if s.link_mode && report.windows.iter().any(|w| w.via == "herdr") {
        // Keep a blank terminal blank. A missing caption should not turn
        // into a Ctrl-click on a pane's close button or on the desktop bar.
        let has_cells = report.targets.iter().any(|t| t.ctrl_click);
        report.targets.retain(|t| {
            t.ctrl_click
                || !has_cells && report.windows[t.window].via == "herdr" && t.source == "vision"
        });
    }
    report.targets.sort_by_key(|t| {
        (
            t.source == "vision",
            t.window,
            t.rect.center().1 / 10,
            t.rect.x,
            t.rect.y,
        )
    });
    report.total_us = start.elapsed().as_micros() as u64;
    report
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_discovery_shares_the_original_scan_budget() {
        let start = Instant::now();
        let ms = |n| start + Duration::from_millis(n);
        assert_eq!(provider_deadline(start, ms(2)), ms(48));
        assert_eq!(provider_deadline(start, ms(14)), ms(60));
        assert_eq!(provider_deadline(start, ms(24)), ms(60));
        assert_eq!(provider_deadline(start, start + DISCOVERY_LIMIT), ms(60));
    }
    #[test]
    fn codes() {
        for n in [0, 1, 7, 19, 20, 21, 32, 200, 201, 800, 1950] {
            for a in ["abcd", "asdfgqwerthjklyuiopn", "abcde"] {
                let s = Settings {
                    alphabet: a.into(),
                    ..Default::default()
                };
                let mut keys = labels(n, &s);
                assert_eq!(keys.len(), n);
                keys.sort();
                assert!(keys.windows(2).all(|p| !p[1].starts_with(&p[0])));
                for k in keys {
                    let left = &a[..a.len().div_ceil(2)];
                    assert!(
                        k.as_bytes()
                            .windows(2)
                            .all(|p| left.contains(p[0] as char) != left.contains(p[1] as char))
                    )
                }
            }
        }
    }
    #[test]
    fn adjacent_native_column_survives_terminal_split_gaps() {
        let bounds = Rect::new(0, 0, 1024, 800);
        let w = Window {
            id: "herdr".into(),
            pid: 0,
            class: crate::herdr::CLASS.into(),
            title: String::new(),
            rect: bounds,
            visible: vec![bounds],
            focused: true,
            scale: 1.,
        };
        let ax = Snapshot {
            via: "herdr",
            items: vec![crate::ax::Item {
                access: Default::default(),
                rect: Rect::new(20, 350, 70, 18),
                role: 79,
            }],
            terminals: vec![Rect::new(0, 60, 654, 340), Rect::new(0, 432, 654, 350)],
            covered: vec![Rect::new(0, 0, 1024, 36)],
            ..Default::default()
        };
        assert_eq!(
            fallback_regions(&w, &ax, &Settings::default()),
            [Rect::new(654, 36, 370, 764)]
        );
    }

    #[test]
    fn hybrid_is_local() {
        use crate::ax::Item;
        let r = Rect::new(-900, 20, 900, 450);
        let hole = Rect::new(-890, 90, 680, 360);
        let w = Window {
            id: String::new(),
            pid: 0,
            class: "test".into(),
            title: String::new(),
            rect: r,
            visible: vec![r],
            focused: true,
            scale: 1.,
        };
        let mut a = Snapshot::default();
        let mut cfg = Settings::default();
        assert_eq!(fallback_regions(&w, &a, &cfg), [r]);
        a.items.push(Item {
            access: Default::default(),
            rect: Rect::new(-70, 260, 44, 28),
            role: 43,
        });
        assert!(fallback_regions(&w, &a, &cfg).is_empty());
        a.holes.push(hole);
        assert_eq!(fallback_regions(&w, &a, &cfg), [hole]);
        cfg.strategy = "atspi".into();
        assert!(fallback_regions(&w, &a, &cfg).is_empty());
    }
}
