//! Compile-time registry. Adapters only see their own window and its deadline.
//! All enrichment is optional. Losing a provider leaves ordinary AT-SPI intact.
use crate::{
    ax::Snapshot,
    bus::Object,
    config::Settings,
    desktop::{Rect, Window},
    herdr,
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct Access {
    pub object: Option<Object>,
    pub web: Option<crate::browser::Handle>,
}

pub trait Adapter: Sync {
    fn name(&self) -> &'static str;
    fn supports(&self, w: &Window, opt: &Settings) -> bool;
    fn extra_time(&self) -> Duration {
        Duration::ZERO
    }
    fn enrich(&self, _w: &Window, _opt: &Settings, _tree: &mut Snapshot, _deadline: Instant) {}
    /// None delegates to ordinary per-window fallback. Some(empty) opts out.
    fn fallback(&self, _w: &Window, _tree: &Snapshot) -> Option<Vec<Rect>> {
        None
    }
    /// Postprocess a single crop, still in local logical coordinates.
    fn refine(
        &self,
        _w: &Window,
        _opt: &Settings,
        _via: &str,
        _area: Rect,
        hits: Vec<Rect>,
    ) -> Vec<Rect> {
        hits
    }
    fn capabilities(&self) -> &'static [&'static str];
}
struct Standard;
impl Adapter for Standard {
    fn name(&self) -> &'static str {
        "standard"
    }
    fn supports(&self, _: &Window, _: &Settings) -> bool {
        true
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &["atspi", "vision", "copy"]
    }
}
struct Herdr;
impl Adapter for Herdr {
    fn name(&self) -> &'static str {
        "herdr"
    }
    fn supports(&self, w: &Window, _: &Settings) -> bool {
        w.class == herdr::CLASS
    }
    fn refine(
        &self,
        w: &Window,
        opt: &Settings,
        via: &str,
        b: Rect,
        rects: Vec<Rect>,
    ) -> Vec<Rect> {
        if via == "herdr-new-menu" {
            crate::herdr::menu_rows(rects, b.w)
        } else if via == "herdr"
            && opt.targets == "compact"
            && b.h * 2 > w.rect.h
            && b.w * 2 < w.rect.w
            && w.rect.right() - b.right() < 24
        {
            crate::herdr::file_rows(rects, b.w)
        } else {
            rects
        }
    }
    fn fallback(&self, w: &Window, ax: &Snapshot) -> Option<Vec<Rect>> {
        if ax.via == "herdr-new-menu"
            && let Ok((x, y)) = crate::desktop::cursor()
            && w.rect.has((x, y))
        {
            // personal-tabs requests a 250 x 512 pointer popup. Herdr moves it
            // in from the window edges and fits its height to its contents.
            let left = x.min(w.rect.right() - 258).max(w.rect.x);
            let top = y.min(w.rect.bottom() - 520).max(w.rect.y);
            let bounds = Rect::new(left, top, 250, 512);
            return Some(w.visible.iter().filter_map(|r| r.clip(bounds)).collect());
        }

        if ax.dialog.is_some() || ax.items.is_empty() {
            return None;
        }
        if ax.via == "herdr" {
            // Keep visual fallback on untagged mods and native surfaces, not
            // on every word of an annotated terminal.
            let panes =
                ax.terminals
                    .iter()
                    .chain(&ax.covered)
                    .copied()
                    .chain(ax.items.iter().filter_map(|item| {
                        // Every terminal has a full-width focusable pane header.
                        let r = item.rect;
                        (item.role == 43
                            && ax.terminals.iter().any(|t| {
                                (t.y - r.bottom()).abs() < 50
                                    && r.x <= t.x
                                    && r.right() >= t.right()
                            }))
                        .then_some(r)
                    }));
            // Cut vertical columns first. Otherwise a 26px pane header or a
            // split gap slices the adjacent file list horizontally and loses
            // rows there when we discard small margins.
            let transpose = |r: Rect| Rect::new(r.y, r.x, r.h, r.w);
            return Some(panes.fold(w.visible.clone(), |areas, term| {
                areas
                    .into_iter()
                    .flat_map(|r| transpose(r).minus(transpose(term)))
                    .map(transpose)
                    .filter(|r| r.w >= 40 && r.h >= 34)
                    .collect()
            }));
        }

        None
    }
    fn extra_time(&self) -> Duration {
        Duration::from_millis(36)
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &["atspi", "gpui", "terminal", "links", "vision"]
    }
}
const REGISTRY: &[&dyn Adapter] = &[&Herdr, &crate::browser::Brave, &Standard];
pub fn select(w: &Window, opt: &Settings) -> &'static dyn Adapter {
    REGISTRY
        .iter()
        .copied()
        .find(|a| a.supports(w, opt))
        .unwrap_or(&Standard)
}
pub fn catalog() -> serde_json::Value {
    serde_json::Value::Array(
        REGISTRY
            .iter()
            .map(|a| serde_json::json!({"id":a.name(),"capabilities":a.capabilities()}))
            .collect(),
    )
}

/// Only read a single explicitly selected label, never text being edited.
pub fn copy(t: &crate::engine::Target) -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    ensure!(t.role != 40 && !t.ctrl_click, "protected or unsupported");
    let value = if let Some(web) = &t.access.web {
        web.request(true)?.context("no text")?
    } else {
        crate::ax::copy_label(
            t.access.object.as_ref().context("missing provider")?,
            t.role,
        )?
    };
    ensure!(
        !value.trim().is_empty() && value.len() <= 16 * 1024,
        "empty or oversized"
    );
    let mut child = Command::new("/usr/bin/wl-copy")
        .args(["--type", "text/plain;charset=utf-8"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let result = child
        .stdin
        .take()
        .context("missing stdin")?
        .write_all(value.as_bytes());
    let status = child.wait()?;
    result?;
    ensure!(status.success(), "clipboard unavailable");
    Ok(())
}
