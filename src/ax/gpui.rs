//! Herdr-specific acquisition. AccessKit can drop retained views from the
//! tree when only a floating widget animates. Ask for a fresh frame, then
//! read a single coherent snapshot. No caching across terminal scrolls.
use super::{AccessibleRow, Client, Node, Object, Rect, Snapshot, Window, herdr, reduce};
use anyhow::Result;
use std::{
    collections::{HashMap, HashSet},
    thread,
    time::{Duration, Instant},
};

impl Client {
    pub(super) fn herdr_snapshot(
        &self,
        frame: &Object,
        w: &Window,
        base: f64,
        link_mode: bool,
    ) -> Result<Snapshot> {
        let previous: HashSet<_> = self
            .accesskit(frame)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(id, (role, ..))| {
                matches!(role, herdr::LOG | herdr::DOCUMENT).then_some(id)
            })
            .collect();
        let view = herdr::redraw(w.scale, link_mode);
        if view == herdr::View::NewMenu {
            return Ok(Snapshot {
                via: "herdr-new-menu",
                ..Default::default()
            });
        }
        let mut nodes = Vec::new();
        let mut best = (false, 0, 0);
        let mut first_ready = None;
        let start = Instant::now();
        if view != herdr::View::Unavailable {
            thread::sleep(Duration::from_millis(6));
        }
        let region = if link_mode {
            herdr::DOCUMENT
        } else {
            herdr::LOG
        };
        loop {
            let result = match self.walk(frame, true) {
                Ok(result) => result,
                Err(_) if !nodes.is_empty() => break,
                Err(e) => return Err(e),
            };
            let dialog = result.iter().any(|n| n.role == herdr::DIALOG);
            if dialog && view != herdr::View::Normal {
                return Ok(reduce(result, w, base, vec![], "herdr"));
            }
            if !dialog
                && !result
                    .iter()
                    .any(|n| matches!(n.role, herdr::LOG | herdr::DOCUMENT))
                && best.1 == 0
                && result.len() > nodes.len()
            {
                nodes = result;
            } else if view == herdr::View::Normal && !dialog {
                let fresh = result
                    .iter()
                    .filter(|n| n.role == region && !previous.contains(&n.obj))
                    .count();
                let mixed = result.iter().any(|n| previous.contains(&n.obj));
                if fresh > 0 && !mixed {
                    // A header-only repaint contains valid terminals but
                    // omits the tabs and action buttons. Wait for the full
                    // window refresh, without mixing different trees.
                    let toolbar = result.iter().any(|n| n.role == herdr::TOOLBAR);
                    let quality = (toolbar, fresh, result.len());
                    if quality >= best {
                        nodes = result;
                        best = quality;
                    }
                    // Header instances can publish in successive frames. On a
                    // cold tree (or after a pet animation) there may be no
                    // previous pane count. Allow the second repaint in that
                    // case, but preserve the last valid, fresh snapshot.
                    let ready = first_ready.get_or_insert_with(Instant::now);
                    if toolbar
                        && (fresh >= previous.len()
                            && (!previous.is_empty()
                                || fresh > 1
                                || ready.elapsed() >= Duration::from_millis(25)))
                        || best.0 && start.elapsed() >= Duration::from_millis(42)
                    {
                        break;
                    }
                }
            }
            if view == herdr::View::Unavailable
                || view == herdr::View::Overlay && start.elapsed() >= Duration::from_millis(32)
                || start.elapsed() >= Duration::from_millis(61)
                || Instant::now() + Duration::from_millis(8) >= self.end
            {
                break;
            }
            thread::sleep(Duration::from_millis(3));
        }
        // An unmodified host popup may expose no subtree. Never activate
        // the terminal or tab obscured by that popup.
        if view == herdr::View::Overlay {
            return Ok(Snapshot {
                via: "herdr-overlay",
                ..Default::default()
            });
        }
        if view == herdr::View::Normal && link_mode {
            for n in &mut nodes {
                if n.role == herdr::DOCUMENT {
                    n.role = herdr::LOG;
                }
            }
        }
        Ok(reduce(nodes, w, base, vec![], "herdr"))
    }
    // One GetItems replaces three D-Bus calls per object. A consistent
    // frame matters because AccessKit can evict nodes between two repaints.
    pub(super) fn accesskit(&self, frame: &Object) -> Option<HashMap<Object, AccessibleRow>> {
        let path = Object::new(&frame.0, "/org/a11y/atspi/cache");
        let req = self
            .b
            .method(&path, c"org.a11y.atspi.Cache", c"GetItems")
            .ok()?;
        let mut rows = self.b.call(req, self.end).ok()?.cache_items()?;
        rows.sort_by_key(|r| r.index);
        let mut tree = HashMap::<Object, AccessibleRow>::new();
        for row in rows {
            if row.obj.0 != frame.0 {
                continue;
            }
            let entry = tree.entry(row.obj.clone()).or_default();
            entry.0 = row.role;
            entry.1 = row.state;
            if row.parent.0 == frame.0 {
                tree.entry(row.parent).or_default().2.push(row.obj);
            }
        }
        tree.contains_key(frame).then_some(tree)
    }
}

// GPUI publishes rows even when scrolled off the edge of their panel.
// The traversal is breadth first, so parent clips are already resolved.
pub(super) fn clip_to_viewports(nodes: &mut Vec<Node>, clips: &HashMap<Object, Object>) {
    let mut bounds = HashMap::<Object, Rect>::new();
    nodes.retain_mut(|n| {
        if let Some(parent) = clips.get(&n.obj) {
            let Some(rect) = bounds.get(parent).and_then(|b| n.rect.clip(*b)) else {
                return false;
            };
            if rect.h < 5 || rect.w < 5 || rect.area() * 3 < n.rect.area() {
                return false;
            }
            n.rect = rect;
        }
        if matches!(n.role, herdr::DIALOG | herdr::LIST | herdr::TOOLBAR | 6) {
            bounds.insert(n.obj.clone(), n.rect);
        }
        true
    });
}

// personal-pets floats above the terminal, as do the buttons of its
// expanded panel. Use actual interactive bounds, without assuming a pet
// size, display corner or animation state.
pub(super) fn clip_terminal_targets(out: &mut Snapshot) {
    let in_terminal = |r: Rect| out.terminals.iter().any(|t| t.has(r.center()));
    let occluders: Vec<_> = out
        .items
        .iter()
        .filter(|i| i.role == 43 && in_terminal(i.rect))
        .map(|i| i.rect)
        .collect();
    if occluders.is_empty() {
        return;
    }
    out.items.retain_mut(|i| {
        if !matches!(i.role, 79 | 88) || !in_terminal(i.rect) {
            return true;
        }
        for &cover in &occluders {
            if !cover.has(i.rect.center()) {
                continue;
            }
            // A thin horizontal sliver can hit the neighbouring terminal
            // row. Keep the centre line of the original cell.
            let mask = Rect::new(cover.x, i.rect.y, cover.w, i.rect.h);
            let Some(r) = i
                .rect
                .minus(mask)
                .into_iter()
                .filter(|r| r.w >= 5)
                .max_by_key(|r| r.w)
            else {
                return false;
            };
            i.rect = r;
        }
        true
    });
}
