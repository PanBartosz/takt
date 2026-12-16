use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::Value;
use std::{
    env,
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Hash)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(self) -> i32 {
        self.y + self.h
    }
    pub fn area(self) -> i64 {
        self.w as i64 * self.h as i64
    }
    pub fn center(self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }
    pub fn has(self, (x, y): (i32, i32)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn clip(self, b: Self) -> Option<Self> {
        let (x, y) = (self.x.max(b.x), self.y.max(b.y));
        let (w, h) = (
            self.right().min(b.right()) - x,
            self.bottom().min(b.bottom()) - y,
        );
        (w > 0 && h > 0).then_some(Self { x, y, w, h })
    }
    pub fn translated(self, x: i32, y: i32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..self
        }
    }
    pub fn scaled(self, r: f64) -> Self {
        let n = |x: i32| (x as f64 * r).round() as i32;
        Self::new(
            n(self.x),
            n(self.y),
            n(self.right()) - n(self.x),
            n(self.bottom()) - n(self.y),
        )
    }
    pub fn minus(self, b: Self) -> Vec<Self> {
        let Some(c) = self.clip(b) else {
            return vec![self];
        };
        [
            Self::new(self.x, self.y, self.w, c.y - self.y),
            Self::new(self.x, c.bottom(), self.w, self.bottom() - c.bottom()),
            Self::new(self.x, c.y, c.x - self.x, c.h),
            Self::new(c.right(), c.y, self.right() - c.right(), c.h),
        ]
        .into_iter()
        .filter(|r| r.w > 0 && r.h > 0)
        .collect()
    }
}

#[derive(Clone, Debug)]
pub struct Window {
    pub id: String,
    pub pid: u32,
    pub class: String,
    pub title: String,
    pub rect: Rect,
    pub visible: Vec<Rect>,
    pub focused: bool,
    pub scale: f64,
}
impl Window {
    pub fn target(&self, r: Rect) -> Option<Rect> {
        self.visible
            .iter()
            .filter_map(|v| v.clip(r))
            .filter(|q| q.w >= 4 && q.h >= 4)
            .max_by_key(|q| (q.has(r.center()), q.area()))
    }
}
#[derive(Clone, Debug)]
pub struct Monitor {
    pub name: String,
    pub rect: Rect,
    pub scale: f64,
    pub focused: bool,
    pub windows: Vec<Window>,
    pub bar: Option<Rect>,
}
pub fn runtime() -> Result<PathBuf> {
    Ok(PathBuf::from(
        env::var_os("XDG_RUNTIME_DIR").context("missing XDG_RUNTIME_DIR")?,
    ))
}
fn hypr(cmd: &str) -> Result<Value> {
    let addr = runtime()?
        .join("hypr")
        .join(env::var("HYPRLAND_INSTANCE_SIGNATURE")?)
        .join(".socket.sock");
    let mut conn = UnixStream::connect(addr)?;
    conn.set_read_timeout(Some(Duration::from_millis(150)))?;
    conn.write_all(cmd.as_bytes())?;
    let mut data = Vec::with_capacity(4096);
    conn.take(16 * 1024 * 1024).read_to_end(&mut data)?;
    Ok(serde_json::from_slice(&data)?)
}
fn i(v: &Value) -> i32 {
    v.as_i64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or_default()
        .clamp(-1_000_000, 1_000_000) as i32
}
fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
pub fn monitors() -> Result<Vec<Monitor>> {
    parse(hypr("j/monitors")?, hypr("j/clients")?)
}
fn parse(ms: Value, cs: Value) -> Result<Vec<Monitor>> {
    let mut output = vec![];
    for m in ms.as_array().context("missing monitors")? {
        let scale = m["scale"].as_f64().unwrap_or(1.).clamp(0.5, 8.);
        let (mut w, mut h) = (i(&m["width"]), i(&m["height"]));
        if i(&m["transform"]) % 2 != 0 {
            std::mem::swap(&mut w, &mut h)
        }
        let screen = Rect::new(
            i(&m["x"]),
            i(&m["y"]),
            (w as f64 / scale).round() as i32,
            (h as f64 / scale).round() as i32,
        );
        if screen.w < 1 || screen.h < 1 || m["disabled"] == true {
            continue;
        }
        let (ws, sp) = (
            i(&m["activeWorkspace"]["id"]),
            i(&m["specialWorkspace"]["id"]),
        );
        let mut clients: Vec<_> = cs
            .as_array()
            .context("missing clients")?
            .iter()
            .filter(|c| {
                let id = i(&c["workspace"]["id"]);
                c["mapped"] == true
                    && c["hidden"] != true
                    && (id == ws || (sp != 0 && id == sp) || c["pinned"] == true)
            })
            .collect();
        clients.sort_by_key(|c| {
            let history = i(&c["focusHistoryID"]);
            let focused = history == 0;
            (
                i(&c["workspace"]["id"]) != sp,
                !(focused && c["floating"] == true),
                i(&c["fullscreen"]) == 0,
                c["floating"] != true,
                history < 0,
                history,
            )
        });
        let mut visible = vec![screen];
        let mut windows = vec![];
        let mut bar = None;
        let top = i(&m["reserved"][1]);
        if (12..=96).contains(&top) && clients.iter().all(|c| i(&c["fullscreen"]) != 2) {
            bar = Some(Rect { h: top, ..screen });
        }
        for c in clients {
            let rect = Rect::new(
                i(&c["at"][0]),
                i(&c["at"][1]),
                i(&c["size"][0]),
                i(&c["size"][1]),
            );
            if rect.w <= 0 || rect.h <= 0 {
                continue;
            }
            let pieces: Vec<_> = visible
                .iter()
                .filter_map(|r| r.clip(rect))
                .filter(|r| r.w >= 4 && r.h >= 4)
                .collect();
            if pieces.is_empty() {
                continue;
            }
            windows.push(Window {
                id: s(&c["address"]),
                pid: c["pid"].as_u64().unwrap_or(0) as u32,
                class: s(&c["class"]),
                title: s(&c["title"]),
                rect,
                visible: pieces,
                scale,
                focused: i(&c["focusHistoryID"]) == 0,
            });
            visible = visible.into_iter().flat_map(|r| r.minus(rect)).collect();
        }
        output.push(Monitor {
            name: s(&m["name"]),
            rect: screen,
            scale,
            focused: m["focused"] == true,
            windows,
            bar,
        });
    }
    ensure!(!output.is_empty(), "no active outputs");
    output.sort_by_key(|m| (m.rect.x, m.rect.y));
    Ok(output)
}
pub fn cursor() -> Result<(i32, i32)> {
    let c = hypr("j/cursorpos")?;
    Ok((i(&c["x"]), i(&c["y"])))
}
pub fn wait_unmapped(needle: &str) {
    // Avoid capturing the launcher or a fading QuickShell panel.
    for _ in 0..45 {
        if hypr("j/layers")
            .ok()
            .is_none_or(|v| !v.to_string().contains(needle))
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn occlusion() {
        let a = Rect::new(-8, 0, 45, 20);
        let b = Rect::new(0, 3, 14, 8);
        let parts = a.minus(b);
        assert_eq!(
            parts.iter().map(|p| p.area()).sum::<i64>(),
            a.area() - b.area()
        );
        assert!(parts.iter().all(|p| p.clip(b).is_none()));
    }
    #[test]
    fn scale() {
        let r = Rect::new(40, 159, 134, 51).scaled(0.6);
        assert_eq!(r, Rect::new(24, 95, 80, 31))
    }
}
