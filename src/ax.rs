//! Fresh snapshots, never cached coordinates. Every independent window has
//! its own connection and deadline, so a hung toolkit cannot block siblings.
mod gpui;
use crate::{
    bus::{Bus, Msg, Object},
    desktop::{Rect, Window},
    herdr,
};
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    ffi::CStr,
    time::{Duration, Instant},
};

const ACC: &CStr = c"org.a11y.atspi.Accessible";
const ROLES: &[u32] = &[
    6, 7, 8, 10, 11, 12, 13, 15, 18, 26, 32, 33, 35, 37, 40, 43, 44, 45, 47, 51, 52, 56, 57, 58,
    60, 61, 62, 76, 77, 78, 79, 82, 88, 90, 91, 95, 106, 107, 129, 130,
];
// A generic HTML container is actionable only if the accessible provider
// explicitly reports an action on the object itself, not on its ancestor.
const GENERIC: &[u32] = &[27, 39, 73, 83, 85];
const ENABLED: u32 = 1 << 8;
const VISIBLE: u32 = 1 << 30;
const SHOWING: u32 = 1 << 25;
const EDITABLE: u32 = 1 << 7;
const FOCUSABLE: u32 = 1 << 11;
const SELECTABLE: u32 = 1 << 22;
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    #[serde(skip)]
    pub access: crate::adapters::Access,
    pub rect: Rect,
    pub role: u32,
}
#[derive(Default, Debug, Serialize)]
pub struct Snapshot {
    pub document: Option<Rect>,
    pub terminals: Vec<Rect>,
    pub covered: Vec<Rect>,
    pub dialog: Option<Rect>,
    pub items: Vec<Item>,
    pub holes: Vec<Rect>,
    pub via: &'static str,
    pub scaled: usize,
    pub count: usize,
}

pub struct Registry {
    pub address: String,
    apps: HashMap<u32, Vec<Object>>,
}
impl Registry {
    pub fn find(end: Instant) -> Result<Registry> {
        let address = if let Ok(a) = std::env::var("AT_SPI_BUS_ADDRESS") {
            a
        } else {
            let s = Bus::session()?;
            s.call(
                s.method(
                    &Object::new("org.a11y.Bus", "/org/a11y/bus"),
                    c"org.a11y.Bus",
                    c"GetAddress",
                )?,
                end,
            )?
            .str()
            .context("missing AT-SPI bus")?
        };
        let b = Bus::connect(&address)?;
        let root = Object::new("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root");
        let mut roots = b
            .call(b.method(&root, ACC, c"GetChildren")?, end)?
            .objects();
        roots.truncate(512);
        let dbus = Object::new("org.freedesktop.DBus", "/org/freedesktop/DBus");
        let mut requests = vec![];
        for r in &roots {
            let mut m = b.method(
                &dbus,
                c"org.freedesktop.DBus",
                c"GetConnectionUnixProcessID",
            )?;
            m.string(&r.0)?;
            requests.push(m);
        }
        let mut apps = HashMap::<u32, Vec<Object>>::new();
        for (r, reply) in roots.into_iter().zip(b.batch(requests, end)?) {
            if let Some(pid) = reply.and_then(|mut m| m.u()) {
                apps.entry(pid).or_default().push(r)
            }
        }
        Ok(Registry { address, apps })
    }
    pub fn scan(&self, w: &Window, end: Instant, link_mode: bool) -> Result<Snapshot> {
        let Some(apps) = self.apps.get(&w.pid) else {
            return Ok(Snapshot {
                via: "no-provider",
                ..Default::default()
            });
        };
        let c = Client {
            b: Bus::connect(&self.address)?,
            end,
        };
        let mut frames = vec![];
        let children = apps
            .iter()
            .map(|a| c.b.method(a, ACC, c"GetChildren"))
            .collect::<Result<_>>()?;
        for mut m in c.b.batch(children, end)?.into_iter().flatten() {
            frames.extend(m.objects())
        }
        frames.truncate(64);
        let Some((frame, base)) = c.frame(&frames, w)? else {
            return Ok(Snapshot {
                via: "no-frame",
                ..Default::default()
            });
        };
        if w.class == herdr::CLASS {
            return c.herdr_snapshot(frame, w, base, link_mode);
        }
        let mut via = "collection";
        let mut nodes = Vec::new();
        if let Some(matches) = c.matches(frame)?
            && !matches.is_empty()
        {
            nodes = c.describe(&matches)?;
        }
        if nodes.is_empty() {
            via = "walk";
            nodes = c.walk(frame, false)?;
        }
        // Chromium mixes physical Blink coordinates with logical browser chrome
        // even in WINDOW mode. Ask the document for its actual descendants, never
        // infer their membership from query order or desktop-wide process names.
        let mut documents: Vec<(Rect, f64, HashSet<Object>)> = vec![];
        for node in nodes.iter().filter(|n| n.role == 95).take(6) {
            let r = node.rect;
            let factor = document_factor(r, w, base);
            if factor != base
                && let Some(v) = c.matches(&node.obj)?
            {
                documents.push((r, factor, v.into_iter().collect()));
            }
        }
        // The middle of a multi-line link may belong to a different
        // paragraph. Get only a short range's geometry, never its text.
        // Range coordinates in Blink are relative to the document origin.
        let doc = nodes.iter().find(|n| n.role == 95).map(|n| n.rect);
        if let Some(doc) = doc {
            let cards: Vec<_> = nodes
                .iter()
                .filter(|n| n.role == 88 && n.rect.h > 90 && n.rect.w > 120)
                .map(|n| n.rect)
                .collect();
            let mut links: Vec<_> = nodes
                .iter_mut()
                .filter(|n| n.role == 88 && n.rect.h >= 23 && n.rect.w >= 18)
                .take(100)
                .collect();
            let requests = links
                .iter()
                .map(|n| {
                    let mut m =
                        c.b.method(&n.obj, c"org.a11y.atspi.Text", c"GetRangeExtents")?;
                    m.int(0)?;
                    m.int(3)?;
                    m.uint(1)?;
                    Ok(m)
                })
                .collect::<Result<Vec<_>>>()?;
            if let Ok(replies) = c.b.batch(requests, end) {
                for (n, msg) in links.iter_mut().zip(replies) {
                    if let Some([x, y, width, height]) = msg.and_then(|mut m| m.coordinates())
                        && x.unsigned_abs() < 500_000
                        && y.unsigned_abs() < 500_000
                        && (5..=5000).contains(&width)
                        && (5..=500).contains(&height)
                        && height * 16 < n.rect.h * 10
                    {
                        let first = Rect::new(x, y, width, height);
                        if let Some(part) = [first.translated(doc.x, doc.y), first]
                            .into_iter()
                            .filter_map(|r| r.clip(n.rect))
                            .filter(|r| r.area() * 4 >= first.area() * 3)
                            .min_by_key(|r| (r.y - n.rect.y).abs())
                        {
                            let full = n.rect;
                            n.rect = part;
                            // Hover cards may cover the first line but leave the
                            // last line reachable. Never copy the link contents.
                            if (part.x > full.center().0
                                || cards.iter().any(|r| r.has(part.center())))
                                && full.h < height * 5
                                && let Ok(last) = c.last_fragment(&n.obj, doc)
                                && full.has(last.center())
                                && !cards.iter().any(|r| *r != full && r.has(last.center()))
                                && last.h <= height + 3
                                && last.w >= 5
                                && last.h >= 5
                            {
                                n.rect = last;
                            }
                        }
                    }
                }
            }
        }
        // Browser engines often expose onclick as a section with Action.click.
        // Query these separately: a large passive document must never starve or
        // discard the normal controls. Use the same WINDOW transform as its DOM.
        if via == "collection"
            && let Some(doc) = nodes.iter().find(|n| n.role == 95)
        {
            let until = end.min(Instant::now() + Duration::from_millis(5));
            if until.saturating_duration_since(Instant::now()) > Duration::from_millis(1)
                && let Ok(extra) = c.custom_controls(&doc.obj, until)
            {
                if let Some((_, _, objects)) = documents.iter_mut().find(|(r, ..)| *r == doc.rect) {
                    objects.extend(extra.iter().map(|n| n.obj.clone()));
                }
                nodes.extend(extra);
            }
        }
        Ok(reduce(nodes, w, base, documents, via))
    }
}
fn document_factor(r: Rect, w: &Window, base: f64) -> f64 {
    let b = w.rect;
    if (w.scale - 1.).abs() > 0.01
        && (r.right() as f64 * base > b.w as f64 + 5. || r.bottom() as f64 * base > b.h as f64 + 5.)
        && ((r.bottom() as f64 / w.scale - b.h as f64).abs() < 60.
            || (r.w as f64 / w.scale - b.w as f64).abs() < 64.)
    {
        1. / w.scale
    } else {
        base
    }
}
fn candidate(role: u32, state: u32) -> bool {
    // GTK4 exports SENSITIVE for operable controls without the ENABLED bit.
    if state & (VISIBLE | SHOWING) != (VISIBLE | SHOWING)
        || state & (ENABLED | (1 << 24)) == 0
        || state & (1 << 6) != 0
    {
        return false;
    }
    match role {
        32 | 56 | 90 | 26 => state & (SELECTABLE | FOCUSABLE | EDITABLE) != 0,
        61 => state & EDITABLE != 0,
        6 | 18 | 60 | 78 | 82 | 95 => false,
        129 | 130 => true,
        _ => ROLES.contains(&role),
    }
}
fn reduce(
    nodes: Vec<Node>,
    w: &Window,
    base: f64,
    docs: Vec<(Rect, f64, HashSet<Object>)>,
    via: &'static str,
) -> Snapshot {
    let mut out = Snapshot {
        via,
        count: nodes.len(),
        ..Default::default()
    };
    let mut holes = vec![];
    for node in nodes {
        let mul = docs
            .iter()
            .find(|(_, _, set)| set.contains(&node.obj))
            .map(|(_, m, _)| *m)
            .unwrap_or_else(|| {
                if node.role == 95 {
                    document_factor(node.rect, w, base)
                } else {
                    base
                }
            });
        let raw = node.rect.scaled(mul).translated(w.rect.x, w.rect.y);
        if node.role == 95
            && raw.w > 0
            && raw.h > 0
            && out.document.is_none_or(|d| d.area() < raw.area())
        {
            out.document = Some(raw);
        }
        if w.class == herdr::CLASS
            && matches!(
                node.role,
                herdr::LOG | herdr::TOOLBAR | herdr::LIST | herdr::DIALOG
            )
        {
            if let Some(area) = raw.clip(w.rect) {
                match node.role {
                    herdr::LOG => out.terminals.push(area),
                    herdr::DIALOG => out.dialog = Some(area),
                    _ => out.covered.push(area),
                }
            }
            continue;
        }
        if mul != 1. {
            out.scaled += 1;
        }
        let Some(r) = w.target(raw) else { continue };
        if matches!(node.role, 6 | 18 | 60 | 78 | 82 | 95) && r.area() > 12000 {
            holes.push((r, node.role));
            continue;
        }
        if !(candidate(node.role, node.state) || GENERIC.contains(&node.role))
            || r.w < 5
            || r.h < 5
            || r.area() * 5 < raw.area()
            || (r.area() * 4 > w.rect.area() * 3 && node.role != 107)
        {
            continue;
        }
        out.items.push(Item {
            access: crate::adapters::Access {
                object: Some(node.obj),
                ..Default::default()
            },
            rect: r,
            role: node.role,
        });
    }
    if !out.terminals.is_empty() {
        gpui::clip_terminal_targets(&mut out);
    }
    // Prefer real widgets over their wrappers and ghost menu items of a closed combo box.
    out.items
        .sort_by_key(|i| (matches!(i.role, 32 | 56 | 90 | 35 | 26), i.rect.area()));
    let mut kept: Vec<Item> = vec![];
    for i in out.items.drain(..) {
        if kept.iter().any(|k| {
            let a = k.rect;
            let b = i.rect;
            let (x, y) = a.center();
            let (u, v) = b.center();
            (x - u).abs() < 6 && (y - v).abs() < 6
                || a.clip(b).is_some_and(|p| {
                    p.area() * 10 >= a.area().max(b.area()) * 7
                        || k.role == 11 && i.role == 35 && p.area() * 10 >= b.area() * 8
                        || matches!(i.role, 32 | 56 | 90 | 26) && p.area() * 10 >= a.area() * 9
                })
        }) {
            continue;
        }
        kept.push(i)
    }
    out.items = kept;
    // A toolbar does not make an otherwise opaque document accessible. Limit
    // fallback to the affected region. Never fill gaps between healthy links.
    for (r, role) in holes {
        let has_semantics = out
            .items
            .iter()
            .any(|i| r.has(i.rect.center()) && i.rect.area() * 2 < r.area());
        // A button in the transcript's margin (e.g. Copy) says nothing
        // about links drawn by the Markdown renderer inside the canvas.
        let transcript = w.class == herdr::CLASS && role == 6;
        if (transcript || !has_semantics)
            && (role != 95 || out.items.is_empty() || r.area() * 10 < w.rect.area() * 9)
            && !out.holes.iter().any(|o: &Rect| o.has(r.center()))
        {
            out.holes.push(r)
        }
    }
    out
}

struct Node {
    obj: Object,
    role: u32,
    rect: Rect,
    state: u32,
}
pub fn copy_label(obj: &Object, role: u32) -> Result<String> {
    let end = Instant::now() + Duration::from_millis(85);
    let reg = Registry::find(end)?;
    let b = Bus::connect(&reg.address)?;
    let live = b.call(b.method(obj, ACC, c"GetRole")?, end)?.u();
    ensure!(live == Some(role) && role != 40, "stale control");
    if role == 88 {
        let mut uri = b.method(obj, c"org.a11y.atspi.Hyperlink", c"GetURI")?;
        uri.int(0)?;
        if let Ok(mut m) = b.call(uri, end)
            && let Some(s) = m.str()
            && !s.is_empty()
        {
            return Ok(s);
        }
    }
    let mut m = b.method(obj, c"org.freedesktop.DBus.Properties", c"Get")?;
    m.string("org.a11y.atspi.Accessible")?;
    m.string("Name")?;
    b.call(m, end)?.name().context("no caption")
}
type AccessibleRow = (u32, u32, Vec<Object>);
struct Client {
    b: Bus,
    end: Instant,
}
fn rect(m: Option<Msg>) -> Option<Rect> {
    checked_rect(m?.extents()?)
}
fn checked_rect([x, y, w, h]: [i32; 4]) -> Option<Rect> {
    (x.unsigned_abs() < 500_000
        && y.unsigned_abs() < 500_000
        && (1..=500_000).contains(&w)
        && (1..=500_000).contains(&h))
    .then_some(Rect::new(x, y, w, h))
}
impl Client {
    fn bounds(&self, obj: &Object) -> Result<Msg> {
        let mut m = self
            .b
            .method(obj, c"org.a11y.atspi.Component", c"GetExtents")?;
        m.uint(1)?;
        Ok(m)
    }
    fn frame<'a>(&self, frames: &'a [Object], w: &Window) -> Result<Option<(&'a Object, f64)>> {
        let mut v = vec![];
        for r in frames {
            v.push(self.bounds(r)?);
            v.push(self.b.method(r, ACC, c"GetState")?);
            if frames.len() > 1 {
                let mut m = self
                    .b
                    .method(r, c"org.freedesktop.DBus.Properties", c"Get")?;
                m.string("org.a11y.atspi.Accessible")?;
                m.string("Name")?;
                v.push(m)
            }
        }
        let mut replies = self.b.batch(v, self.end)?.into_iter();
        let mut best = None;
        let mut score = 0;
        for r in frames {
            let bounds = replies.next().flatten().and_then(|mut m| m.extents());
            let size = bounds.and_then(checked_rect);
            let state = replies
                .next()
                .flatten()
                .and_then(|mut m| m.state())
                .unwrap_or_default();
            let name = if frames.len() > 1 {
                replies
                    .next()
                    .flatten()
                    .and_then(|mut m| m.name())
                    .unwrap_or_default()
            } else {
                String::new()
            };
            // On Wayland GPUI exposes an unpositioned top-level with
            // physical child bounds. Never guess between ambiguous frames.
            if w.class == herdr::CLASS
                && bounds == Some([-1; 4])
                && (frames.len() == 1 || !name.is_empty() && name == w.title)
                && state & (VISIBLE | SHOWING) == VISIBLE | SHOWING
            {
                return Ok(Some((r, 1. / w.scale)));
            }
            let Some(a) = size else { continue };
            let dw = |factor: f64| {
                (a.w as f64 * factor - w.rect.w as f64).abs()
                    + (a.h as f64 * factor - w.rect.h as f64).abs()
            };
            let factor = if dw(1. / w.scale) + 3. < dw(1.) {
                1. / w.scale
            } else {
                1.
            };
            if dw(factor) > ((w.rect.w + w.rect.h) / 4) as f64 || state & (1 << 15) != 0 {
                continue;
            }
            let mut value = 3000 - dw(factor).min(2500.) as i32;
            if !name.is_empty() && w.title == name {
                value += 5000
            }
            if w.focused == (state & 2 > 0) {
                value += 200
            }
            if state & SHOWING != 0 {
                value += 100
            }
            if value > score {
                score = value;
                best = Some((r, factor))
            } else if value == score {
                // Same-process windows can share size and title. A tied
                // frame is ambiguous; use the local crop rather than guessing.
                best = None;
            }
        }
        Ok(best)
    }
    fn matches(&self, obj: &Object) -> Result<Option<Vec<Object>>> {
        let mut m = self
            .b
            .method(obj, c"org.a11y.atspi.Collection", c"GetMatches")?;
        m.rule(ROLES)?;
        Ok(self
            .b
            .batch(vec![m], self.end)?
            .pop()
            .flatten()
            .map(|mut m| m.objects()))
    }
    fn custom_controls(&self, doc: &Object, end: Instant) -> Result<Vec<Node>> {
        let mut m = self
            .b
            .method(doc, c"org.a11y.atspi.Collection", c"GetMatches")?;
        m.rule(GENERIC)?;
        let refs = self.b.call(m, end)?.objects();
        let refs = &refs[..refs.len().min(128)];
        let actions = refs
            .iter()
            .map(|r| {
                let mut action = self.b.method(r, c"org.a11y.atspi.Action", c"GetName")?;
                action.int(0)?;
                Ok(action)
            })
            .collect::<Result<Vec<_>>>()?;
        let controls = refs
            .iter()
            .zip(self.b.batch(actions, end)?)
            .filter_map(|(obj, msg)| {
                let name = msg?.str()?;
                matches!(
                    name.as_str(),
                    "click" | "press" | "activate" | "jump" | "open"
                )
                .then(|| obj.clone())
            })
            .collect::<Vec<_>>();
        let mut describe = vec![];
        for obj in &controls {
            describe.push(self.b.method(obj, ACC, c"GetRole")?);
            describe.push(self.bounds(obj)?);
        }
        let mut replies = self.b.batch(describe, end)?.into_iter();
        let mut out = vec![];
        for obj in controls {
            let role = replies
                .next()
                .flatten()
                .and_then(|mut m| m.u())
                .unwrap_or_default();
            if let Some(rect) = rect(replies.next().flatten())
                && GENERIC.contains(&role)
            {
                out.push(Node {
                    obj,
                    role,
                    rect,
                    state: VISIBLE | SHOWING | ENABLED,
                });
            }
        }
        Ok(out)
    }
    fn last_fragment(&self, o: &Object, doc: Rect) -> Result<Rect> {
        let mut m = self
            .b
            .method(o, c"org.freedesktop.DBus.Properties", c"Get")?;
        m.string("org.a11y.atspi.Text")?;
        m.string("CharacterCount")?;
        let count = self.b.call(m, self.end)?.count().context("missing count")?;
        ensure!(count > 3, "short link");
        let mut msg = self
            .b
            .method(o, c"org.a11y.atspi.Text", c"GetRangeExtents")?;
        msg.int(count - 2)?;
        msg.int(count)?;
        msg.uint(1)?;
        let [x, y, w, h] = self
            .b
            .call(msg, self.end)?
            .coordinates()
            .context("missing range")?;
        ensure!(
            x.unsigned_abs() < 500_000
                && y.unsigned_abs() < 500_000
                && (1..=5000).contains(&w)
                && (1..=500).contains(&h),
            "invalid fragment"
        );
        Ok(Rect::new(x + doc.x, y + doc.y, w, h))
    }
    fn describe(&self, refs: &[Object]) -> Result<Vec<Node>> {
        let mut out = vec![];
        for part in refs.chunks(96) {
            let mut v = vec![];
            for r in part {
                v.push(self.b.method(r, ACC, c"GetRole")?);
                v.push(self.bounds(r)?);
            }
            let mut replies = self.b.batch(v, self.end)?.into_iter();
            for obj in part {
                let role = replies
                    .next()
                    .flatten()
                    .and_then(|mut m| m.u())
                    .unwrap_or(0);
                if let Some(rect) = rect(replies.next().flatten())
                    && ROLES.contains(&role)
                {
                    out.push(Node {
                        obj: obj.clone(),
                        role,
                        rect,
                        state: VISIBLE | SHOWING | ENABLED,
                    });
                }
            }
        }
        let mut need: Vec<_> = out
            .iter_mut()
            .filter(|n| matches!(n.role, 32 | 56 | 90 | 26 | 61))
            .collect();
        for chunk in need.chunks_mut(128) {
            let v = chunk
                .iter()
                .map(|n| self.b.method(&n.obj, ACC, c"GetState"))
                .collect::<Result<Vec<_>>>()?;
            for (node, msg) in chunk.iter_mut().zip(self.b.batch(v, self.end)?) {
                node.state = msg.and_then(|mut m| m.state()).unwrap_or(0)
            }
        }
        Ok(out)
    }
    fn walk(&self, frame: &Object, gpui: bool) -> Result<Vec<Node>> {
        // GTK4 has lazy object paths and no Collection on many releases. Read
        // independent nodes by breadth, limiting outstanding method calls.
        let cache = gpui.then(|| self.accesskit(frame)).flatten();
        let mut q = vec![frame.clone()];
        let mut dialog = HashSet::new();
        let mut clips = HashMap::new();
        let mut visited = HashSet::new();
        let mut chosen = vec![];
        for _ in 0..36 {
            ensure!(Instant::now() < self.end, "AT-SPI deadline");
            if q.is_empty() || visited.len() >= 2000 {
                break;
            }
            let mut next = vec![];
            for chunk in q.chunks(64) {
                let rows: Vec<_> = if let Some(tree) = &cache {
                    chunk
                        .iter()
                        .map(|obj| tree.get(obj).cloned().unwrap_or_default())
                        .collect()
                } else {
                    let mut v = vec![];
                    for o in chunk {
                        v.push(self.b.method(o, ACC, c"GetRole")?);
                        v.push(self.b.method(o, ACC, c"GetState")?);
                        v.push(self.b.method(o, ACC, c"GetChildren")?);
                    }
                    let mut replies = self.b.batch(v, self.end)?.into_iter();
                    chunk
                        .iter()
                        .map(|_| {
                            let role = replies
                                .next()
                                .flatten()
                                .and_then(|mut m| m.u())
                                .unwrap_or(0);
                            let state = replies
                                .next()
                                .flatten()
                                .and_then(|mut m| m.state())
                                .unwrap_or(0);
                            let kids = replies
                                .next()
                                .flatten()
                                .map(|mut m| m.objects())
                                .unwrap_or_default();
                            (role, state, kids)
                        })
                        .collect()
                };
                for (obj, (role, state, kids)) in chunk.iter().zip(rows) {
                    // GPUI keeps the content underneath a modal in the
                    // same frame. Only its last dialog subtree is actionable.
                    if gpui && role == herdr::DIALOG {
                        dialog.clear();
                        dialog.insert(obj.clone());
                    }
                    if gpui && dialog.contains(obj) {
                        dialog.extend(kids.iter().cloned());
                    }
                    if candidate(role, state)
                        || matches!(role, 6 | 18 | 60 | 78 | 82 | 95)
                        || gpui
                            && matches!(
                                role,
                                herdr::LOG | herdr::DIALOG | herdr::LIST | herdr::TOOLBAR
                            )
                    {
                        chosen.push((obj.clone(), role, state))
                    }
                    if state & (1 << 6) == 0
                        && (gpui || !matches!(role, 43 | 88 | 62 | 79 | 40 | 116))
                    {
                        for k in kids {
                            if visited.len() < 2000 && visited.insert(k.clone()) {
                                if gpui {
                                    if matches!(
                                        role,
                                        herdr::DIALOG | herdr::LIST | herdr::TOOLBAR | 6
                                    ) {
                                        clips.insert(k.clone(), obj.clone());
                                    } else if let Some(parent) = clips.get(obj).cloned() {
                                        clips.insert(k.clone(), parent);
                                    }
                                }
                                next.push(k)
                            }
                        }
                    }
                }
            }
            q = next;
        }
        if !dialog.is_empty() {
            chosen.retain(|(obj, ..)| dialog.contains(obj));
        }
        let mut out = vec![];
        for part in chosen.chunks(128) {
            let v = part
                .iter()
                .map(|(r, ..)| self.bounds(r))
                .collect::<Result<Vec<_>>>()?;
            for ((obj, role, state), response) in part.iter().zip(self.b.batch(v, self.end)?) {
                if let Some(rect) = rect(response) {
                    out.push(Node {
                        obj: obj.clone(),
                        role: *role,
                        rect,
                        state: *state,
                    })
                }
            }
        }
        if gpui {
            gpui::clip_to_viewports(&mut out, &clips);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NORMAL: u32 = VISIBLE | SHOWING | ENABLED;
    fn window() -> Window {
        let rect = Rect::new(-1200, 40, 1200, 900);
        Window {
            id: "42".into(),
            pid: 2,
            title: String::new(),
            class: String::new(),
            scale: 5. / 3.,
            rect,
            visible: vec![rect],
            focused: true,
        }
    }
    fn node(id: &str, role: u32, rect: Rect) -> Node {
        Node {
            obj: Object::new(":1.2", id),
            role,
            rect,
            state: NORMAL,
        }
    }
    #[test]
    fn herdr_list_clips_partial_rows_and_hides_off_screen_descendants() {
        let dialog = node("/dialog", herdr::DIALOG, Rect::new(0, 0, 320, 160));
        let list = node("/list", herdr::LIST, Rect::new(10, 20, 200, 300));
        let hidden = node("/hidden", 43, Rect::new(10, 160, 200, 30));
        let partial = node("/partial", 43, Rect::new(10, 145, 200, 30));
        let clips = HashMap::from([
            (list.obj.clone(), dialog.obj.clone()),
            (hidden.obj.clone(), list.obj.clone()),
            (partial.obj.clone(), list.obj.clone()),
        ]);
        let mut nodes = vec![dialog, list, hidden, partial];
        gpui::clip_to_viewports(&mut nodes, &clips);
        assert_eq!(nodes.len(), 3);
        assert_eq!(nodes[2].rect, Rect::new(10, 145, 200, 15));
    }
    #[test]
    fn herdr_markdown_still_needs_fallback_next_to_copy_button() {
        let mut w = window();
        w.class = herdr::CLASS.into();
        let body = Rect::new(30, 200, 720, 550);
        let items = vec![
            node("/dialog", herdr::DIALOG, Rect::new(0, 100, 800, 700)),
            node("/content", 6, body),
            node("/copy", 43, Rect::new(680, 210, 26, 22)),
        ];
        let ax = reduce(items, &w, 1., vec![], "herdr");
        assert_eq!(ax.items.len(), 1);
        assert_eq!(ax.holes, vec![body.translated(w.rect.x, w.rect.y)]);
    }
    #[test]
    fn herdr_floating_pet_keeps_only_exposed_terminal_cells() {
        let mut w = window();
        w.class = herdr::CLASS.into();
        let items = vec![
            node("/terminal", herdr::LOG, Rect::new(0, 100, 800, 700)),
            node("/pet", 43, Rect::new(170, 206, 130, 120)),
            node("/link", 88, Rect::new(100, 200, 200, 20)),
            node("/covered", 88, Rect::new(210, 230, 50, 20)),
        ];
        let ax = reduce(items, &w, 1., vec![], "herdr");
        assert_eq!(ax.items.len(), 2);
        assert!(
            ax.items
                .iter()
                .any(|i| i.rect == Rect::new(-1100, 240, 70, 20))
        );
    }
    #[test]
    fn unavailable_static_and_defunct_are_not_controls() {
        assert!(!candidate(43, NORMAL & !SHOWING));
        assert!(!candidate(43, NORMAL & !ENABLED));
        assert!(!candidate(43, NORMAL | (1 << 6)));
        assert!(candidate(43, VISIBLE | SHOWING | (1 << 24)));
        assert!(candidate(61, NORMAL | EDITABLE));
        for role in [39, 61, 73, 83, 85, 116, 32, 56] {
            assert!(!candidate(role, NORMAL))
        }
    }
    #[test]
    fn physical_document_and_logical_chrome_can_mix() {
        let win = window();
        let body = Rect::new(0, 135, 2000, 1365);
        let factor = document_factor(body, &win, 1.);
        assert_eq!(factor, 0.6);
        assert_eq!(document_factor(Rect::new(0, 81, 1200, 819), &win, 1.), 1.);
        let button = node("/back", 43, Rect::new(20, 30, 30, 28));
        let link = node("/link", 88, Rect::new(50, 350, 120, 40));
        let docs = vec![(body, factor, HashSet::from([link.obj.clone()]))];
        let snap = reduce(
            vec![button, node("/doc", 95, body), link],
            &win,
            1.,
            docs,
            "test",
        );
        assert!(snap.holes.is_empty());
        assert_eq!(snap.items.len(), 2);
        assert!(
            snap.items
                .iter()
                .any(|i| i.rect == Rect::new(-1180, 70, 30, 28))
        );
        assert!(
            snap.items
                .iter()
                .any(|i| i.rect == Rect::new(-1170, 250, 72, 24))
        );
    }

    #[test]
    fn empty_canvas_with_toolbar_needs_only_one_visual_region() {
        let mut w = window();
        w.visible = w.rect.minus(Rect::new(-1100, 100, 200, 50));
        let canvas = Rect::new(0, 140, 800, 540);
        let button = Rect::new(12, 65, 30, 28);
        let snap = reduce(
            vec![
                node("/canvas", 6, canvas),
                node("/inner", 43, button),
                node("/outer", 56, button),
                node("/hidden", 43, Rect::new(130, 70, 34, 32)),
            ],
            &w,
            1.,
            vec![],
            "test",
        );
        assert_eq!(snap.items.len(), 1);
        assert_eq!(snap.holes, [canvas.translated(-1200, 40)]);
    }
}
