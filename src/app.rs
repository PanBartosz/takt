use crate::{
    Request,
    config::{LabelLayout, Palette, Settings},
    desktop::{self, Monitor, Rect},
    engine::{self, Filter, Report},
    labels::Memory,
    platform::{Key, Platform},
    render::{self, Page, View},
    socket,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::PermissionsExt,
            net::{UnixDatagram, UnixListener, UnixStream},
        },
    },
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

#[derive(Default, Debug, Copy, Clone, PartialEq)]
enum Action {
    #[default]
    Left,
    Copy,
    Pin,
    Link,
    Right,
    Middle,
    Double,
    Hover,
    Drag,
    Repeat,
}
#[derive(Default)]
struct Scroll {
    key: Option<char>,
    next: Option<Instant>,
    pending: f64,
    horiz: bool,
}
impl Scroll {
    fn step(&mut self, c: char, hold: bool) {
        let h = matches!(c, 'h' | 'l');
        if h != self.horiz {
            self.pending = 0.;
            self.horiz = h
        }
        let amount = if matches!(c, 'u' | 'd') { 28. } else { 3. };
        self.pending += if matches!(c, 'k' | 'h' | 'u') {
            -amount
        } else {
            amount
        };
        if hold {
            self.key = Some(c);
            self.next = Some(Instant::now() + Duration::from_millis(240))
        }
    }
    fn tick(&mut self, platform: &Platform) -> Result<()> {
        if let (Some(key), Some(next)) = (self.key, self.next)
            && Instant::now() >= next
        {
            self.step(key, false);
            self.next = Some(Instant::now() + Duration::from_millis(45))
        }
        if self.pending != 0. {
            let d = if self.pending.abs() < 0.20 {
                self.pending
            } else {
                self.pending * 0.26
            };
            platform.scroll(self.horiz, d)?;
            self.pending -= d;
        }
        Ok(())
    }
}
/// Keep the original display and client of a drag even if the second
/// endpoint is chosen on another output with Tab.
#[derive(Debug, PartialEq)]
struct Anchor {
    point: (i32, i32),
    output: String,
    bounds: Rect,
    client: Option<(String, Rect, String)>,
}
impl Anchor {
    fn at(screens: &[Monitor], point: (i32, i32)) -> Option<Self> {
        let m = screens.iter().find(|m| m.rect.has(point))?;
        let client = m
            .windows
            .iter()
            .find(|w| w.visible.iter().any(|v| v.has(point)))
            .map(|w| (w.id.clone(), w.rect, w.title.clone()));
        Some(Self {
            point,
            output: m.name.clone(),
            bounds: m.rect,
            client,
        })
    }
    fn valid(&self, screens: &[Monitor]) -> bool {
        Self::at(screens, self.point).as_ref() == Some(self)
    }
}
struct Fade {
    start: Instant,
    next: Instant,
    duration: Duration,
}
impl Fade {
    fn new(style: &str) -> Self {
        let start = Instant::now();
        let ms = match style {
            "swiss" | "industrial" => 52,
            "classic" | "studio" => 86,
            _ => 68,
        };
        Self {
            start,
            next: start + Duration::from_millis(17),
            duration: Duration::from_millis(ms),
        }
    }
    fn opacity(&self) -> f64 {
        let remaining = 1. - self.start.elapsed().as_secs_f64() / self.duration.as_secs_f64();
        0.32 * remaining.max(0.).powi(2)
    }
}
struct Session {
    fade: Option<Fade>,
    selected_window: Option<String>,
    pin_target: Option<usize>,
    pin_code: String,
    notice: String,
    opt: Settings,
    pal: Palette,
    preview: bool,
    page: Page,
    action: Action,
    drag: Option<Anchor>,
    report: Report,
    prefix: String,
    rotation: usize,
    grid: Vec<Rect>,
    ring: Option<(i32, i32)>,
    ring_until: Option<Instant>,
    scroll: Scroll,
    cycle: usize,
    screens: Vec<Monitor>,
    pending: bool,
    buffer: Vec<Key>,
    reply: Option<UnixStream>,
    waiter: Option<UnixStream>,
    started: Instant,
    frame_us: Option<u64>,
    submitted_us: Option<u64>,
}
impl Session {
    fn view(&self) -> View<'_> {
        let prompt = if !self.notice.is_empty() {
            self.notice.as_str()
        } else if self.preview {
            self.pal.language.pick(
                "Preview   ·   Clicks disabled",
                "Podgląd   ·   kliknięcia wyłączone",
            )
        } else {
            match self.action {
                Action::Left => match self.opt.filter {
                    Filter::Fields => self.pal.language.pick("Text fields", "Pola do pisania"),
                    Filter::Buttons => self.pal.language.pick("Buttons", "Przyciski"),
                    Filter::Links => self.pal.language.pick("Links", "Odsyłacze"),
                    Filter::Windows => self.pal.language.pick(
                        "Choose a window   ·   then type a target label",
                        "Wybierz okno    ·    potem wpisz kod elementu",
                    ),
                    Filter::All if self.selected_window.is_some() => {
                        self.pal.language.pick("Selected window", "Wybrane okno")
                    }
                    Filter::All => "",
                },
                Action::Copy => self.pal.language.pick(
                    "Copy address or label   ·   no click",
                    "Kopiuj adres lub etykietę    ·    bez klikania",
                ),
                Action::Pin => self.pal.language.pick(
                    "Pick a target to pin or unpin",
                    "Wybierz cel do przypięcia lub odpięcia",
                ),
                Action::Link => self.pal.language.pick(
                    "Open link   ·   Ctrl + click",
                    "Otwórz odsyłacz    ·    Ctrl + klik",
                ),
                Action::Right => self.pal.language.pick("Right click", "Prawy przycisk"),
                Action::Middle => self.pal.language.pick("Middle click", "Środkowy przycisk"),
                Action::Double => self.pal.language.pick("Double click", "Dwuklik"),
                Action::Hover => self.pal.language.pick("Hover", "Najedź"),
                Action::Repeat => self
                    .pal
                    .language
                    .pick("Repeat   ·   Esc   Finish", "Seria    ·    Esc   Zakończ"),
                Action::Drag => {
                    if self.drag.is_none() {
                        self.pal
                            .language
                            .pick("Drag   ·   start", "Przeciągnij   ·   początek")
                    } else {
                        self.pal
                            .language
                            .pick("Drag   ·   end", "Przeciągnij   ·   koniec")
                    }
                }
            }
        };
        View {
            fade: self.fade.as_ref().map_or(0., Fade::opacity),
            palette: &self.pal,
            opt: &self.opt,
            targets: &self.report.targets,
            prefix: &self.prefix,
            rotation: self.rotation,
            page: self.page,
            grid: self.grid.last().copied().unwrap_or_default(),
            prompt,
            waiting: self.pending && self.page == Page::Hints,
            ring: self.ring,
        }
    }
    fn ack(&mut self) {
        if let Some(mut reply) = self.reply.take() {
            let _ = write!(
                reply,
                "{}",
                json!({"targets":self.report.targets.len(),"scan_us":self.report.total_us,"submitted_us":self.submitted_us,"frame_us":self.frame_us})
            );
        }
    }
    fn done(&mut self, reason: &str) {
        self.ack();
        if let Some(mut conn) = self.waiter.take() {
            let _ = conn.write_all(reason.as_bytes());
        }
    }
}
struct Daemon {
    memory: Arc<Mutex<Memory>>,
    platform: Platform,
    session: Option<Session>,
    generation: u64,
    tx: mpsc::Sender<(u64, Report)>,
    signal: UnixDatagram,
}
impl Daemon {
    fn finish(&mut self, why: &str) -> Result<()> {
        self.generation += 1;
        if let Some(mut s) = self.session.take() {
            s.done(why)
        }
        self.platform.close()?;
        Ok(())
    }
    fn draw(&mut self) -> Result<()> {
        let Some(s) = self.session.as_mut() else {
            return Ok(());
        };
        let view = s.view();
        let first = s.submitted_us.is_none() && !view.waiting;
        self.platform
            .render(&view, first.then_some(self.generation))?;
        if first {
            s.submitted_us = Some(s.started.elapsed().as_micros() as u64)
        }
        Ok(())
    }
    fn begin(&mut self, mut request: Request, reply: UnixStream, started: Instant) -> Result<()> {
        self.finish("")?;
        if request.opt.filter != Filter::All {
            request.opt.mode = "hints".into()
        }
        let page = match request.cmd.as_str() {
            "actions" => Page::Menu,
            "scroll" => Page::Scroll,
            _ if request.opt.mode == "recursive_grid" => Page::Grid,
            _ => Page::Hints,
        };
        let preview = request.cmd == "preview";
        let mut ack = Some(reply);
        let waiter = if preview || request.cmd == "run" {
            ack.take()
        } else {
            None
        };
        let mut scroll = Scroll::default();
        if let Some(c) = request.direction {
            scroll.step(c, false)
        }
        self.session = Some(Session {
            fade: None,
            selected_window: None,
            pin_target: None,
            pin_code: String::new(),
            notice: String::new(),
            opt: request.opt,
            pal: request.palette,
            preview,
            page,
            action: Action::Left,
            drag: None,
            scroll,
            cycle: 0,
            screens: vec![],
            grid: vec![],
            report: Report::default(),
            prefix: String::new(),
            rotation: 0,
            pending: false,
            ring: None,
            ring_until: None,
            buffer: vec![],
            started,
            reply: ack,
            waiter,
            submitted_us: None,
            frame_us: None,
        });
        self.refresh()
    }
    fn refresh(&mut self) -> Result<()> {
        self.generation += 1;
        let id = self.generation;
        let s = self.session.as_mut().unwrap();
        let all = desktop::monitors()?;
        let mut cfg = s.opt.clone();
        cfg.hover_mode = s.action == Action::Hover;
        if s.action == Action::Link {
            cfg.link_mode = true;
            cfg.targets = "words".into();
        }
        if s.page == Page::Grid {
            cfg.mode = "recursive_grid".into()
        }
        if cfg.filter == Filter::Windows {
            cfg.mode = "hints".into();
            if cfg.scope == "window" {
                cfg.scope = "screen".into();
            }
        }
        if let Some(selected) = s.selected_window.as_ref() {
            s.screens = all.clone();
            for m in &mut s.screens {
                m.windows.retain(|w| &w.id == selected);
                m.bar = None
            }
            s.screens.retain(|m| !m.windows.is_empty());
            if s.screens.is_empty() {
                return self.finish("");
            }
            cfg.scope = "window".into();
        } else {
            s.screens = engine::select(all.clone(), &cfg, s.cycle);
        }
        s.notice.clear();
        s.fade = None;
        s.pin_target = None;
        s.pin_code.clear();
        let m = &s.screens[0];
        let grid = if cfg.scope == "window" {
            m.windows
                .first()
                .and_then(|w| w.rect.clip(m.rect))
                .unwrap_or(m.rect)
        } else {
            m.rect
        };
        s.grid = vec![grid];
        s.ring = None;
        s.ring_until = None;
        s.buffer.clear();
        s.prefix.clear();
        s.rotation = 0;
        s.report = Report::default();
        s.pending = s.page == Page::Hints;
        if let Err(e) = self.platform.open(&all, &s.screens) {
            self.finish("")?;
            return Err(e);
        }
        if s.pending {
            let monitors = s.screens.clone();
            let tx = self.tx.clone();
            let notify = self.signal.try_clone()?;
            rayon::spawn(move || {
                let res = engine::scan(&monitors, &cfg);
                let _ = tx.send((id, res));
                let _ = notify.send(&[1]);
            })
        }
        self.draw()
    }
    fn result(&mut self, id: u64, mut res: Report) -> Result<()> {
        if self.generation != id {
            return Ok(());
        }
        let Some(s) = &mut self.session else {
            return Ok(());
        };
        s.pending = false;
        let mut settings = s.opt.clone();
        settings.link_mode = s.action == Action::Link;
        settings.hover_mode = s.action == Action::Hover;
        if s.selected_window.is_some() {
            settings.scope = "window".into()
        }
        self.memory
            .lock()
            .unwrap()
            .assign(&mut res, &settings, !s.preview);
        s.report = res;
        let keys = std::mem::take(&mut s.buffer);
        if s.page == Page::Hints {
            self.draw()?;
            for k in keys {
                if self.generation != id {
                    break;
                }
                self.key(k)?;
            }
        }
        Ok(())
    }
    fn page(&mut self, page: Page) -> Result<()> {
        let s = self.session.as_mut().unwrap();
        if page == Page::Scroll
            || (page == Page::Menu
                && (matches!(s.action, Action::Link | Action::Hover)
                    || s.opt.filter == Filter::Windows))
        {
            // Discard the pre-scroll positions and any late scan. Returning
            // via Space must select from the new viewport.
            self.generation += 1;
            s.report = Report::default();
            s.pending = false;
            s.opt.filter = Filter::All;
        }
        if matches!(page, Page::Menu | Page::Scroll) {
            s.action = Action::Left;
            s.pin_target = None;
            s.notice.clear();
        }
        s.fade = None;
        s.page = page;
        s.prefix.clear();
        s.rotation = 0;
        s.buffer.clear();
        s.scroll = Scroll::default();
        self.draw()
    }
    fn key(&mut self, k: Key) -> Result<()> {
        let Some(s) = &mut self.session else {
            return Ok(());
        };
        if s.ring.is_some() {
            return Ok(());
        }
        if !k.down {
            if s.scroll.key == k.letter() {
                s.scroll.key = None;
                s.scroll.next = None
            }
            return Ok(());
        }
        if matches!(k.code, 1 | 110) {
            let empty =
                s.preview && !s.pending && s.page == Page::Hints && s.report.targets.is_empty();
            return self.finish(if empty { "empty" } else { "" });
        }
        if let Some(i) = s.pin_target {
            if matches!(k.code, 28 | 96) {
                let result =
                    self.memory
                        .lock()
                        .unwrap()
                        .pin(&s.report.targets[i], &s.opt, &s.pin_code);
                if let Err(message) = result {
                    s.notice = format!(
                        "{}    ·    Backspace   {}",
                        s.pal.language.pick(message.0, message.1),
                        s.pal.language.pick("Edit", "Popraw")
                    );
                    return self.draw();
                }
                s.action = Action::Left;
                return self.refresh();
            }
            if k.code == 14 {
                s.pin_code.pop();
            } else if let Some(c) = k.letter()
                && s.pin_code.len() < 4
            {
                s.pin_code.push(c)
            }
            s.notice = pin_prompt(&s.pin_code, s.pal.language);
            return self.draw();
        }
        if k.code == 15 {
            s.selected_window = None;
            s.cycle += 1;
            if s.page != Page::Grid {
                s.page = Page::Hints
            }
            return self.refresh();
        }
        if k.code == 57 && s.page != Page::Menu {
            if s.preview {
                return self.finish("");
            }
            s.drag = None;
            return self.page(Page::Menu);
        }
        match s.page {
            Page::Menu => {
                s.page = Page::Hints;
                match k.letter() {
                    Some('p') => return self.finish("settings"),
                    Some(c @ ('f' | 'b' | 'a' | 'w')) => {
                        s.opt.filter = match c {
                            'f' => Filter::Fields,
                            'b' => Filter::Buttons,
                            'a' => Filter::Links,
                            _ => Filter::Windows,
                        };
                        if c == 'w' {
                            s.selected_window = None;
                        }
                        s.opt.mode = "hints".into();
                        return self.refresh();
                    }
                    Some('k') => {
                        s.action = Action::Pin;
                        s.opt.mode = "hints".into();
                    }
                    Some('y') => {
                        s.action = Action::Copy;
                        s.opt.mode = "hints".into();
                    }
                    Some('g') => {
                        s.opt.filter = Filter::All;
                        s.opt.mode = "recursive_grid".into();
                        s.page = Page::Grid;
                        return self.refresh();
                    }
                    Some('s') => return self.page(Page::Scroll),
                    Some('t') => {
                        s.cycle += 1;
                        return self.refresh();
                    }
                    Some('r') => s.action = Action::Right,
                    Some('l') => {
                        s.opt.filter = Filter::All;
                        s.action = Action::Link;
                        if s.opt.mode == "recursive_grid" {
                            s.page = Page::Grid;
                        }
                        return self.refresh();
                    }
                    Some('m') => s.action = Action::Middle,
                    Some('d') => s.action = Action::Double,
                    Some('h') => {
                        s.action = Action::Hover;
                        if s.opt.mode != "recursive_grid"
                            && s.opt.browser
                            && s.screens
                                .iter()
                                .flat_map(|m| &m.windows)
                                .any(|w| w.class.eq_ignore_ascii_case("brave-browser"))
                        {
                            return self.refresh();
                        }
                    }
                    Some('v') => s.action = Action::Drag,
                    Some('c') => s.action = Action::Repeat,
                    _ if k.code == 57 => {
                        s.action = Action::Left;
                        if s.opt.filter != Filter::All {
                            s.opt.filter = Filter::All;
                            return self.refresh();
                        }
                    }
                    _ => {
                        s.page = Page::Menu;
                        return Ok(());
                    }
                }
                if s.opt.mode == "recursive_grid" {
                    s.page = Page::Grid;
                    return self.refresh();
                }
                if s.report.targets.is_empty() && !s.pending {
                    return self.refresh();
                }
            }
            Page::Scroll => {
                if let Some(c) = k.letter()
                    && "hjklud".contains(c)
                {
                    s.scroll.step(c, true)
                }
                return Ok(());
            }
            Page::Grid => {
                let b = *s.grid.last().unwrap();
                if k.code == 14 && s.grid.len() > 1 {
                    s.grid.pop();
                } else if matches!(k.code, 28 | 96) {
                    return self.activate(b.center(), k);
                } else if let Some(c) = k.letter()
                    && let Some(i) = render::GRID.find(c)
                {
                    let next = render::subgrid(b, i);
                    if next.w.max(next.h) <= 6 {
                        return self.activate(next.center(), k);
                    }
                    s.grid.push(next)
                } else {
                    return Ok(());
                }
            }
            Page::Hints => {
                if s.pending {
                    if s.buffer.len() < 20 {
                        s.buffer.push(k)
                    }
                    return Ok(());
                }
                if matches!(k.code, 28 | 96) {
                    return self.refresh();
                }
                s.notice.clear();
                // KEY_DOT changes the paint order only. Space still opens actions.
                if k.code == 52 && s.opt.layout == LabelLayout::Corner {
                    s.rotation = s.rotation.wrapping_add(1);
                    return self.draw();
                }
                if k.code == 14 {
                    s.fade = None;
                    s.prefix.pop();
                } else if let Some(c) = k.letter() {
                    s.prefix.push(c);
                    if let Some(t) = s.report.targets.iter().find(|t| t.label == s.prefix) {
                        let xy = t.rect.center();
                        return self.activate(xy, k);
                    }
                    if !s
                        .report
                        .targets
                        .iter()
                        .any(|t| t.label.starts_with(&s.prefix))
                    {
                        s.prefix.pop();
                        return Ok(());
                    }
                    s.fade = (s.pal.animate && s.opt.transitions).then(|| Fade::new(&s.pal.style));
                } else {
                    return Ok(());
                }
                s.rotation = 0;
            }
        }
        self.draw()
    }
    fn activate(&mut self, pos: (i32, i32), key: Key) -> Result<()> {
        let s = self.session.as_mut().unwrap();
        s.fade = None;
        if s.preview {
            let reason = if s.report.targets.is_empty() && s.page == Page::Hints {
                "empty"
            } else {
                ""
            };
            return self.finish(reason);
        }
        let Some(target) = Anchor::at(&s.screens, pos) else {
            return self.finish("");
        };
        if s.action == Action::Drag && s.drag.is_none() {
            s.drag = Some(target);
            s.prefix.clear();
            s.rotation = 0;
            s.grid.truncate(1);
            return self.draw();
        }
        // Reject stale hints on workspace/layout changes, including popups that
        // appeared after selection began. A multi-step drag never holds a button
        // while a target is being chosen.
        let current = desktop::monitors()?;
        if !target.valid(&current) || s.drag.as_ref().is_some_and(|from| !from.valid(&current)) {
            return self.finish("");
        }
        let selected = s
            .report
            .targets
            .iter()
            .position(|t| s.page == Page::Hints && t.label == s.prefix);
        if let Some(i) = selected {
            let t = &s.report.targets[i];
            if s.opt.filter == Filter::Windows {
                s.selected_window = Some(s.report.windows[t.window].id.clone());
                s.opt.filter = Filter::All;
                return self.refresh();
            }
            if s.action != Action::Copy
                && t.access
                    .web
                    .as_ref()
                    .is_some_and(|handle| handle.request(false).is_err())
            {
                return self.refresh();
            }
            if s.action == Action::Pin {
                s.pin_target = Some(i);
                s.pin_code = if t.pinned {
                    t.label.clone()
                } else {
                    String::new()
                };
                s.notice = pin_prompt(&s.pin_code, s.pal.language);
                return self.draw();
            }
            if s.action == Action::Copy {
                if crate::adapters::copy(t).is_ok() {
                    return self.finish("");
                }
                s.notice = s
                    .pal
                    .language
                    .pick(
                        "No accessible label or address   ·   Choose another target",
                        "Brak dostępnego tekstu lub adresu   ·   Wybierz inny cel",
                    )
                    .into();
                s.prefix.clear();
                return self.draw();
            }
        }
        let mut action = s.action;
        if s.opt.modifiers && action == Action::Left {
            if key.shift {
                action = Action::Right
            } else if key.ctrl {
                action = Action::Middle
            }
        }
        let terminal_link = s.report.targets.iter().find(|t| {
            matches!(action, Action::Left | Action::Repeat | Action::Link)
                && s.page == Page::Hints
                && t.ctrl_click
                && t.label == s.prefix
        });
        if terminal_link
            .is_some_and(|link| !engine::link_present(&current, link.rect, action == Action::Link))
        {
            return self.refresh();
        }
        let ring = s.opt.ring && action != Action::Repeat;
        if ring {
            s.ring = Some(pos);
            self.platform.render(&s.view(), None)?;
        } else {
            self.platform.close()?
        }
        if let Some(from) = &s.drag {
            self.platform.drag(from.point, pos)?
        } else {
            let origin = if s.opt.smooth && s.pal.animate {
                desktop::cursor().ok()
            } else {
                None
            };
            self.platform.slide(origin, pos)?;
            if action == Action::Link || terminal_link.is_some() {
                self.platform.ctrl_click()?;
            } else if action != Action::Hover {
                self.platform.click(
                    match action {
                        Action::Right => 273,
                        Action::Middle => 274,
                        _ => 272,
                    },
                    action == Action::Double,
                )?;
            }
        }
        if let Some(i) = selected
            && matches!(action, Action::Left | Action::Repeat)
        {
            self.memory
                .lock()
                .unwrap()
                .clicked(&s.report.targets[i], &s.opt);
        }
        if action == Action::Repeat {
            std::thread::sleep(Duration::from_millis(85));
            return self.refresh();
        }
        if ring {
            s.ring_until = Some(Instant::now() + Duration::from_millis(90));
            Ok(())
        } else {
            self.finish("")
        }
    }
    fn command(&mut self, mut conn: UnixStream) -> Result<()> {
        let started = Instant::now();
        conn.set_read_timeout(Some(Duration::from_millis(80)))?;
        conn.set_write_timeout(Some(Duration::from_millis(180)))?;
        let mut data = vec![];
        (&mut conn).take(32 * 1024).read_to_end(&mut data)?;
        let mut req: Request = serde_json::from_slice(&data)?;
        req.opt.filter = req.filter;
        req.opt.validate()?;
        // A replay belongs to a just-mapped session. A late prefix must
        // neither open a new overlay nor downgrade Scroll back to Menu.
        if req.replay
            && self.session.as_ref().is_none_or(|s| {
                s.started.elapsed() > Duration::from_millis(450)
                    || s.ring.is_some()
                    || (req.cmd == "actions" && s.page == Page::Scroll)
            })
        {
            return Ok(());
        }
        match req.cmd.as_str() {
            "memory" | "forget" => {
                let mut m = self.memory.lock().unwrap();
                if req.cmd == "forget" {
                    m.clear(&req.clear)?;
                }
                let mut stats = m.stats();
                stats["browser"] = crate::browser::available().into();
                write!(conn, "{stats}")?;
            }
            "status" => {
                let state = if let Some(s) = &self.session {
                    json!({
                        "mode": format!("{:?}",s.page).to_lowercase(),
                        "targets": s.report.targets.len(), "pending": s.pending,
                        "filter":s.opt.filter,"narrowed":s.selected_window.is_some(),
                        "pinning":s.pin_target.is_some(),"action":format!("{:?}",s.action).to_lowercase(),
                        "frame_us": s.frame_us, "submitted_us": s.submitted_us,
                        "theme": s.pal.theme, "style": s.pal.style, "preview": s.preview,
                        "layout": s.opt.layout, "spread_initials": s.opt.spread_initials(),
                        "rotation": s.rotation
                    })
                } else {
                    json!({"mode":"idle"})
                };
                write!(conn, "{state}")?;
            }
            "query" => {
                if let Some(s) = &self.session {
                    serde_json::to_writer(&mut conn, &s.report)?
                } else {
                    if req.opt.filter != Filter::All {
                        req.opt.mode = "hints".into()
                    }
                    if req.opt.filter == Filter::Windows && req.opt.scope == "window" {
                        req.opt.scope = "screen".into();
                    }
                    let ms = engine::select(desktop::monitors()?, &req.opt, 0);
                    let memory = self.memory.clone();
                    let generation = memory.lock().unwrap().generation();
                    rayon::spawn(move || {
                        let mut result = engine::scan(&ms, &req.opt);
                        memory
                            .lock()
                            .unwrap()
                            .inspect(&mut result, &req.opt, generation);
                        if let Ok(data) = serde_json::to_vec(&result) {
                            let _ = conn.write_all(&data);
                        }
                    });
                }
            }
            "cancel" => self.finish("")?,
            "actions" | "scroll" if self.session.is_some() => {
                let s = self.session.as_mut().unwrap();
                if !s.preview {
                    s.drag = None;
                    let buffered = std::mem::take(&mut s.buffer);
                    self.page(if req.cmd == "scroll" {
                        Page::Scroll
                    } else {
                        Page::Menu
                    })?;
                    for k in buffered {
                        self.key(k)?;
                        self.key(Key { down: false, ..k })?;
                    }
                    if let Some(c) = req.direction
                        && self.session.is_some()
                    {
                        self.session.as_mut().unwrap().scroll.step(c, false)
                    }
                }
            }
            "toggle" | "run" if self.session.as_ref().is_some_and(|s| s.ring.is_none()) => {
                self.finish("")?
            }
            "toggle" | "run" | "show" | "scroll" | "actions" | "preview" => {
                self.begin(req, conn, started)?
            }
            _ => bail!("unknown request"),
        }
        Ok(())
    }
    fn tick(&mut self) -> Result<i32> {
        let mut wait = -1;
        if let Some(s) = self.session.as_mut() {
            if s.started.elapsed() > Duration::from_secs(150)
                || s.ring_until.is_some_and(|t| Instant::now() >= t)
            {
                self.finish("")?;
                return Ok(-1);
            }
            wait = if s.page == Page::Scroll && (s.scroll.pending != 0. || s.scroll.key.is_some()) {
                s.scroll.tick(&self.platform)?;
                8
            } else if s.ring_until.is_some() {
                12
            } else {
                250
            };
            if s.frame_us.is_none() && s.started.elapsed() > Duration::from_millis(350) {
                s.ack()
            }
            if let Some(fade) = &mut s.fade {
                let now = Instant::now();
                let done = now.duration_since(fade.start) >= fade.duration;
                let redraw = done || now >= fade.next;
                if redraw {
                    fade.next = (now + Duration::from_millis(17)).min(fade.start + fade.duration);
                }
                if done {
                    s.fade = None;
                } else {
                    wait = wait.min((fade.next - now).as_millis() as i32 + 1);
                }
                if redraw {
                    self.draw()?
                }
            }
        }
        Ok(wait)
    }
}
fn pin_prompt(code: &str, lang: crate::i18n::Language) -> String {
    if lang == crate::i18n::Language::English {
        return format!(
            "Code   {}_    ·    Enter   {}    Backspace   Undo    Esc   Cancel",
            code.to_ascii_uppercase(),
            if code.is_empty() { "Unpin" } else { "Save" }
        );
    }
    format!(
        "Kod   {}_    ·    Enter   {}    Backspace   Cofnij    Esc   Anuluj",
        code.to_ascii_uppercase(),
        if code.is_empty() { "Odepnij" } else { "Zapisz" }
    )
}
pub fn serve() -> Result<()> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(8)
        .build_global()?;
    let addr = socket()?;
    fs::create_dir_all(addr.parent().context("runtime directory")?)?;
    fs::set_permissions(addr.parent().unwrap(), fs::Permissions::from_mode(0o700))?;
    if addr.try_exists()? {
        ensure!(
            UnixStream::connect(&addr).is_err(),
            "takt is already running"
        );
        fs::remove_file(&addr)?;
    }
    let listener = UnixListener::bind(&addr)?;
    render::warm_fonts()?;
    let (tx, rx) = mpsc::channel();
    let (notify, receive) = UnixDatagram::pair()?;
    notify.set_nonblocking(true)?;
    receive.set_nonblocking(true)?;
    let mut app = Daemon {
        memory: Arc::new(Mutex::new(Memory::open())),
        platform: Platform::connect()?,
        session: None,
        generation: 0,
        tx,
        signal: notify,
    };
    loop {
        let p = &mut app.platform;
        p.queue.dispatch_pending(&mut p.state)?;
        if p.state.closed {
            p.state.closed = false;
            app.finish("")?;
        }
        for frame in std::mem::take(&mut app.platform.state.frames) {
            if frame == app.generation
                && let Some(s) = &mut app.session
            {
                s.frame_us = Some(s.started.elapsed().as_micros() as u64);
                s.ack()
            }
        }
        for k in std::mem::take(&mut app.platform.state.keys) {
            app.key(k)?
        }
        while let Ok((id, res)) = rx.try_recv() {
            app.result(id, res)?
        }
        let timeout = app.tick()?;
        let p = &mut app.platform;
        p.conn.flush()?;
        let Some(guard) = p.queue.prepare_read() else {
            continue;
        };
        let mut fds = [
            guard.connection_fd().as_raw_fd(),
            listener.as_raw_fd(),
            receive.as_raw_fd(),
        ]
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        // SAFETY: all three descriptors are held alive until poll returns.
        let count = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout) };
        if count < 0 {
            let e = std::io::Error::last_os_error();
            if e.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(e.into());
        }
        if fds[0].revents != 0 {
            if let Err(error) = guard.read()
                && !matches!(&error,wayland_client::backend::WaylandError::Io(e) if e.kind()==std::io::ErrorKind::WouldBlock)
            {
                return Err(error.into());
            }
        } else {
            drop(guard)
        }
        if fds[2].revents != 0 {
            while receive.recv(&mut [0]).is_ok() {}
        }
        if fds[1].revents != 0 {
            let (mut client, _) = listener.accept()?;
            if let Err(e) = app.command(client.try_clone()?) {
                let _ = write!(client, "error {e}");
                eprintln!("takt request: {e}");
                if app.session.as_ref().is_some_and(|s| s.screens.is_empty()) {
                    app.finish("")?
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::Window;
    #[test]
    fn drag_anchor_survives_focus_change_but_not_occlusion_or_replacement() {
        let rect = Rect::new(0, 0, 500, 500);
        let win = Window {
            id: "a".into(),
            pid: 99,
            class: "gtk".into(),
            title: "before".into(),
            rect,
            visible: vec![rect],
            focused: true,
            scale: 1.,
        };
        let mut screens = [Monitor {
            name: "m".into(),
            rect,
            scale: 1.,
            focused: true,
            windows: vec![win],
            bar: None,
        }];
        let a = Anchor::at(&screens, (8, 80)).unwrap();
        screens[0].focused = false;
        assert!(a.valid(&screens));
        screens[0].windows[0].id = "b".into();
        assert!(!a.valid(&screens));
        screens[0].windows[0].id = "a".into();
        screens[0].windows[0].visible.clear();
        assert!(!a.valid(&screens));
        assert!(!a.valid(&[]));
    }
}
