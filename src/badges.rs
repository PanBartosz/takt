//! Placement in logical monitor coordinates. Indices always refer to the
//! original scan, even when the visible subset or the stacking order changes.
use crate::{
    config::{LabelLayout, Settings},
    desktop::Rect,
    engine::Target,
};
use anyhow::Result;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Badge {
    pub index: usize,
    pub rect: Rect,
}

/// Owned by one output surface, recreated on every scan and monitor change.
#[derive(Default)]
pub struct Layout {
    fixed: Option<Vec<Badge>>,
    last: Vec<Badge>,
    fading: Vec<Badge>,
    prefix: String,
}

impl Layout {
    // Reuse the previous frame's geometry, including classic layout. Never
    // reflow discarded labels or make them part of the current selection.
    pub fn transition(
        &mut self,
        prefix: &str,
        visible: &[Badge],
        targets: &[Target],
        fade: bool,
    ) -> &[Badge] {
        if self.prefix != prefix {
            self.fading.clear();
            if fade && prefix.starts_with(&self.prefix) {
                self.fading.extend(
                    self.last
                        .iter()
                        .filter(|b| !targets[b.index].label.starts_with(prefix))
                        .copied(),
                );
            }
            self.prefix.clear();
            self.prefix.push_str(prefix);
        }
        self.last.clear();
        self.last.extend_from_slice(visible);
        &self.fading
    }
    pub fn visible(
        &mut self,
        ctx: &cairo::Context,
        bounds: Rect,
        opt: &Settings,
        targets: &[Target],
        prefix: &str,
        rotation: usize,
    ) -> Result<Vec<Badge>> {
        let fixed = opt.layout != LabelLayout::Classic;
        if !fixed || self.fixed.is_none() {
            let on_screen: Vec<_> = targets
                .iter()
                .enumerate()
                .filter(|(_, t)| {
                    bounds.has(t.rect.center()) && (fixed || t.label.starts_with(prefix))
                })
                .map(|(i, t)| (i, t.rect))
                .collect();
            let mut placed = Vec::with_capacity(on_screen.len());
            let h = opt.size + 6;
            for &(index, r) in &on_screen {
                let code = targets[index].label.to_ascii_uppercase();
                let w = ctx.text_extents(&code)?.x_advance().ceil() as i32 + 2 * (4 + opt.padding);
                let (x, y) = r.center();
                let top = match opt.placement.as_str() {
                    "top" => r.y - 2,
                    "bottom" => r.bottom() - h + 2,
                    _ => y - h / 2,
                };
                let origin = Rect::new(x - w / 2, top, w, h);
                let rect = match opt.layout {
                    LabelLayout::Classic => place(bounds, origin, r, &placed),
                    LabelLayout::Corner => clamp(bounds, Rect::new(r.x, r.y, w, h)),
                    LabelLayout::Mixed => mixed(bounds, origin, (index, r), &placed, &on_screen),
                };
                placed.push(Badge { index, rect });
            }
            if !fixed {
                return Ok(placed);
            }
            self.fixed = Some(placed);
        }
        let mut visible: Vec<_> = self
            .fixed
            .as_ref()
            .unwrap()
            .iter()
            .copied()
            .filter(|b| targets[b.index].label.starts_with(prefix))
            .collect();
        if opt.layout == LabelLayout::Corner && rotation != 0 {
            rotate_stacks(&mut visible, rotation);
        }
        Ok(visible)
    }
}

fn clamp(bounds: Rect, r: Rect) -> Rect {
    Rect {
        x: r.x.clamp(bounds.x, (bounds.right() - r.w).max(bounds.x)),
        y: r.y.clamp(bounds.y, (bounds.bottom() - r.h).max(bounds.y)),
        ..r
    }
}

// A touches B, B touches C: all three need to take turns on top. Only build
// components when requested, and only from badges matching the current prefix.
fn rotate_stacks(badges: &mut [Badge], steps: usize) {
    let mut seen = vec![false; badges.len()];
    let mut group = Vec::new();
    for start in 0..badges.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        group.clear();
        group.push(start);
        let mut pos = 0;
        while pos < group.len() {
            let rect = badges[group[pos]].rect;
            for j in start + 1..badges.len() {
                if !seen[j] && rect.clip(badges[j].rect).is_some() {
                    seen[j] = true;
                    group.push(j);
                }
            }
            pos += 1;
        }
        let k = steps % group.len();
        if k != 0 {
            group.sort_unstable();
            let original: Vec<_> = group.iter().map(|&i| badges[i]).collect();
            for (p, &i) in group.iter().enumerate() {
                badges[i] = original[(p + group.len() - k) % group.len()];
            }
        }
    }
}

fn mixed(
    bounds: Rect,
    origin: Rect,
    (index, r): (usize, Rect),
    placed: &[Badge],
    targets: &[(usize, Rect)],
) -> Rect {
    // Align wide rows with the start of the text. Keep icon labels centred.
    let Rect { w, h, y, .. } = origin;
    let x = r.center().0;
    let ideal = if r.w >= 52 && r.w * 2 >= r.h * 3 {
        r.x
    } else {
        origin.x
    };
    let mut best = origin;
    let mut loss = i64::MAX;
    let bottom = r.bottom() - h + 2;
    let alternate = if y == bottom { r.y - 2 } else { bottom };
    for ox in [
        ideal,
        r.x,
        r.right() - w,
        origin.x,
        r.x - w + 3,
        r.right() - 3,
        x - 3 * w / 2 - 2,
        x + w / 2 + 2,
    ] {
        for oy in [
            y,
            alternate,
            r.y - h + 3,
            r.bottom() - 3,
            y - h - 2,
            y + h + 2,
            y - 2 * h - 4,
            y + 2 * h + 4,
        ] {
            let a = clamp(bounds, Rect::new(ox, oy, w, h));
            let mut cost = i64::from((a.x - ideal).abs() + 2 * (a.y - y).abs());
            if cost >= loss {
                continue;
            }

            // Prefer a small shift to losing contact with the target.
            let cut = a.clip(r).map_or(0, Rect::area);
            if cut == 0 {
                cost += 240;
            } else if cut < a.area().min(r.area()) / 5 {
                cost += 21;
            }
            for prev in placed {
                if let Some(overlap) = a.clip(prev.rect) {
                    cost += 1500 + 12 * overlap.area();
                    if cost >= loss {
                        break;
                    }
                }
            }
            if cost >= loss {
                continue;
            }
            for &(j, target) in targets {
                if j != index
                    && let Some(cover) = a.clip(target)
                {
                    if a.has(target.center()) {
                        cost += 80;
                    }
                    cost += cover.area() / 10;
                    if cost >= loss {
                        break;
                    }
                }
            }
            if cost == 0 {
                return a;
            }
            if cost < loss {
                loss = cost;
                best = a;
            }
        }
    }
    best
}

fn place(bounds: Rect, origin: Rect, target: Rect, placed: &[Badge]) -> Rect {
    let mut best = origin;
    let mut loss = i64::MAX;
    for dy in [0, -1, 1, -2, 2] {
        for dx in [0, -1, 1] {
            let r = clamp(
                bounds,
                origin.translated(dx * (origin.w + 2), dy * (origin.h + 2)),
            );
            let (x, y) = (r.x, r.y);
            let mut cost = 0;
            for &Badge { rect: q, .. } in placed {
                if (r.y - q.y).abs() <= r.h
                    && let Some(part) = r.clip(q)
                {
                    cost += part.area()
                }
            }
            if cost == 0 && (r == origin || target.has(r.center())) {
                return r;
            }
            cost = cost * 50 + (x - origin.x).abs() as i64 + (y - origin.y).abs() as i64;
            if cost < loss {
                best = r;
                loss = cost
            }
            if loss < 50 {
                return best;
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use cairo::{Context, FontSlant, FontWeight, Format, ImageSurface};

    fn badge(index: usize, x: i32) -> Badge {
        Badge {
            index,
            rect: Rect::new(x, 10, 22, 18),
        }
    }

    #[test]
    fn classic_moves_a_colliding_label() {
        let bounds = Rect::new(0, 0, 800, 400);
        let a = badge(0, 10);
        let b = place(bounds, a.rect, a.rect, &[a]);
        assert!(b.clip(a.rect).is_none());
    }

    #[test]
    fn stacks_rotate_transitively_and_independently() {
        let order = [
            badge(0, 0),
            badge(1, 100),
            badge(2, 34),
            badge(3, 110),
            badge(4, 17),
            badge(5, 160),
        ];
        let mut visible = order;
        rotate_stacks(&mut visible, 1);
        assert_eq!(visible.map(|b| b.index), [4, 3, 0, 1, 2, 5]);
        rotate_stacks(&mut visible, 5);
        assert_eq!(visible, order);
    }

    fn target(label: &str, rect: Rect) -> Target {
        Target {
            ctrl_click: false,
            label: label.into(),
            rect,
            role: 0,
            source: "atspi",
            window: 0,
            ..Default::default()
        }
    }

    #[test]
    fn fixed_layouts_clip_to_monitor_and_filter_without_jumps() {
        let surface = ImageSurface::create(Format::ARgb32, 16, 16).unwrap();
        let ctx = Context::new(&surface).unwrap();
        ctx.scale(5. / 3., 5. / 3.);
        let bounds = Rect::new(-800, -50, 800, 400);
        let targets = [
            target("aa", Rect::new(-730, 4, 120, 21)),
            target("bb", Rect::new(-729, 6, 16, 16)),
            target("ac", Rect::new(-9, 339, 8, 9)),
            target("ad", Rect::new(16, 18, 30, 21)),
            target("ae", Rect::new(-250, 60, 16, 16)),
        ];
        for layout in [LabelLayout::Corner, LabelLayout::Mixed] {
            let opt = Settings {
                layout,
                ..Settings::default()
            };
            ctx.select_font_face(&opt.font, FontSlant::Normal, FontWeight::Bold);
            ctx.set_font_size(opt.size as f64);
            let mut state = Layout::default();
            let all = state.visible(&ctx, bounds, &opt, &targets, "", 0).unwrap();
            assert_eq!(all.len(), 4);
            for b in &all {
                assert_eq!(b.rect.clip(bounds), Some(b.rect));
            }
            let filtered = state.visible(&ctx, bounds, &opt, &targets, "b", 1).unwrap();
            assert_eq!(filtered, [all[1]]);
            assert_eq!(
                state.visible(&ctx, bounds, &opt, &targets, "", 0).unwrap(),
                all
            );
            if layout == LabelLayout::Corner {
                assert_eq!(all[0].rect.x, -730);
                assert_eq!(all[0].rect.y, 4);
                let rotated = state.visible(&ctx, bounds, &opt, &targets, "", 1).unwrap();
                assert_eq!(rotated[0], all[1]);
                assert_eq!(rotated[1], all[0]);
            } else {
                assert!(all[0].rect.clip(all[1].rect).is_none());
                assert_eq!(all[3].rect.center().0, targets[4].rect.center().0);
            }
        }
    }

    #[test]
    fn mixed_prefers_a_wide_rows_left_edge_and_honours_vertical_anchor() {
        let r = Rect::new(50, 80, 400, 40);
        let b = Rect::new(0, 0, 800, 400);
        for y in [78, 91, 104] {
            let a = mixed(b, Rect::new(237, y, 26, 18), (0, r), &[], &[(0, r)]);
            assert_eq!(a, Rect::new(50, y, 26, 18));
        }
    }
}
