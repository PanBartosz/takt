//! Private request/reply transport. The extension sees no desktop geometry,
//! keyboard events, commands or filesystem. Only the explicit copy action
//! can return text. Validation just before pointer activation is mandatory.
use crate::{
    adapters::{Access, Adapter},
    ax::{Item, Snapshot},
    config::Settings,
    desktop::{self, Rect, Window},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    os::{
        fd::{AsFd, AsRawFd},
        unix::{
            fs::PermissionsExt,
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub struct Brave;
const ORIGIN: &str = "chrome-extension://bbdomommbfofemhpbbbfekbacimogopo/";
const MAX: usize = 512 * 1024;
#[derive(Clone, Debug)]
pub struct Handle {
    pub id: u64,
    pub site: u32,
    socket: PathBuf,
    tab: i32,
    page: u32,
    pos: [i32; 2],
}
fn directory() -> Result<PathBuf> {
    Ok(desktop::runtime()?.join("takt-web"))
}
fn sockets() -> Vec<PathBuf> {
    let Ok(dir) = directory().and_then(|d| Ok(fs::read_dir(d)?)) else {
        return vec![];
    };
    dir.flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("brave-"))
        .take(4)
        .map(|e| e.path())
        .collect()
}
pub fn available() -> bool {
    sockets()
        .iter()
        .any(|path| UnixStream::connect(path).is_ok())
}

fn read_message(mut r: impl Read) -> Result<Value> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_ne_bytes(len) as usize;
    ensure!(len > 0 && len <= MAX, "invalid message length");
    let mut bytes = vec![0; len];
    r.read_exact(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}
fn write_message(mut w: impl Write, v: &Value) -> Result<()> {
    let b = serde_json::to_vec(v)?;
    ensure!(b.len() <= MAX, "message too large");
    w.write_all(&(b.len() as u32).to_ne_bytes())?;
    w.write_all(&b)?;
    w.flush()?;
    Ok(())
}
fn exchange(path: &Path, v: Value, timeout: Duration) -> Result<Value> {
    let mut s = UnixStream::connect(path)?;
    s.set_read_timeout(Some(timeout))?;
    s.set_write_timeout(Some(timeout))?;
    write_message(&mut s, &v)?;
    read_message(s)
}
/// Launched exclusively by native messaging, independent of the lifetime of takt.service.
pub fn host(origin: &str) -> Result<()> {
    ensure!(origin == ORIGIN, "unexpected extension");
    let dir = directory()?;
    fs::create_dir_all(&dir)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    // A native host killed with its browser cannot unlink its socket.
    for entry in fs::read_dir(&dir)?.flatten() {
        use std::os::unix::fs::FileTypeExt;
        if entry.file_name().to_string_lossy().starts_with("brave-")
            && entry.file_type().is_ok_and(|t| t.is_socket())
            && UnixStream::connect(entry.path())
                .is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    let path = dir.join(format!("brave-{}", std::process::id()));
    let listener = UnixListener::bind(&path)?;
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = Cleanup(path);
    let mut serial = 0u32;
    let mut pending = std::collections::HashMap::<u32, (Instant, UnixStream)>::new();
    // Poll an unbuffered descriptor. A StdinLock can read ahead and hide the
    // second reply when two windows finish during one compositor frame.
    let mut input = fs::File::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    loop {
        let mut fds = [input.as_raw_fd(), listener.as_raw_fd()].map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
        // SAFETY: stdin and the listener remain open throughout the poll.
        let timeout = if pending.is_empty() { -1 } else { 200 };
        if unsafe { libc::poll(fds.as_mut_ptr(), 2, timeout) } < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            bail!("poll failed")
        }
        pending.retain(|_, (sent, _)| sent.elapsed() < Duration::from_millis(200));
        if fds[0].revents != 0 {
            let Ok(reply) = read_message(&mut input) else {
                break;
            };
            if let Some(id) = reply["serial"].as_u64().and_then(|n| u32::try_from(n).ok())
                && let Some((_, s)) = pending.remove(&id)
            {
                let _ = write_message(s, &reply["data"]);
            }
        }
        if fds[1].revents != 0 {
            let (mut s, _) = listener.accept()?;
            s.set_read_timeout(Some(Duration::from_millis(40)))?;
            s.set_write_timeout(Some(Duration::from_millis(40)))?;
            let Ok(q) = read_message(&mut s) else {
                continue;
            };
            if !matches!(q["op"].as_str(), Some("scan" | "check" | "copy")) {
                continue;
            }
            serial = serial.wrapping_add(1);
            if pending.len() >= 16 {
                continue;
            }
            pending.insert(serial, (Instant::now(), s));
            write_message(std::io::stdout().lock(), &json!({"serial":serial,"q":q}))?;
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct Page {
    tab: i32,
    page: u32,
    site: u32,
    width: i32,
    height: i32,
    hits: Vec<(u32, u32, [i32; 4])>,
    reject: Vec<usize>,
}

fn title_key(title: &str) -> u32 {
    let title = title.trim();
    let document = [" - Brave", " – Brave", " — Brave"]
        .iter()
        .find_map(|s| title.strip_suffix(s))
        .unwrap_or(title);
    document.trim().encode_utf16().fold(2166136261u32, |h, c| {
        (h ^ u32::from(c)).wrapping_mul(16777619)
    })
}
fn enrich(w: &Window, tree: &mut Snapshot, deadline: Instant, hover: bool) -> Result<()> {
    let sockets = sockets();
    if sockets.is_empty() {
        return Ok(());
    }
    let doc = tree
        .document
        .and_then(|r| r.clip(w.rect))
        .context("missing web document")?;
    ensure!(doc.w >= 120 && doc.h >= 90, "small document");
    let title = &w.title;
    let candidates: Vec<_> = tree
        .items
        .iter()
        .enumerate()
        .filter(|(_, i)| doc.has(i.rect.center()))
        .collect();
    let points: Vec<_> = candidates
        .iter()
        .map(|(_, i)| {
            let (x, y) = i.rect.center();
            [x - doc.x, y - doc.y]
        })
        .collect();
    let req = json!({"op":"scan","title":title_key(title),"width":doc.w,"height":doc.h,"scale":w.scale,"points":points,"hover":hover});
    let mut match_page = None;
    for socket in sockets {
        let left = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(35));
        if left < Duration::from_millis(2) {
            break;
        }
        if let Ok(v) = exchange(&socket, req.clone(), left)
            && let Ok(p) = serde_json::from_value::<Page>(v)
            && p.tab >= 0
            && p.hits.len() <= 1100
            && p.width.abs_diff(doc.w) <= 4
            && p.height.abs_diff(doc.h) <= 4
        {
            ensure!(match_page.is_none(), "ambiguous browser profiles");
            match_page = Some((socket, p))
        }
    }
    let Some((socket, p)) = match_page else {
        return Ok(());
    };
    let mut remove = vec![false; tree.items.len()];
    for n in p.reject {
        if let Some((i, _)) = candidates.get(n) {
            remove[*i] = true
        }
    }
    let mut extra = vec![];
    for (node, role, [x, y, b, h]) in p.hits {
        if !matches!(
            role,
            7 | 11 | 35 | 40 | 43 | 44 | 61 | 62 | 79 | 88 | 85 | 37 | 130
        ) || x < 0
            || y < 0
            || b < 4
            || h < 4
            || x > doc.w - b
            || y > doc.h - h
        {
            continue;
        }
        let r = Rect::new(doc.x + x, doc.y + y, b, h);
        let point = r.center();
        if !w.visible.iter().any(|v| v.has(point)) {
            continue;
        }
        // Keep the tested centre, never slide a click under an occluding window.
        let Some(visible) = w.target(r) else { continue };
        let rect = if visible.has(point) && visible.center() == point {
            visible
        } else {
            Rect::new(point.0 - 2, point.1 - 2, 4, 4)
        };
        for &(i, a) in &candidates {
            if (r.has(a.rect.center()) || a.rect.has(point))
                && a.rect
                    .clip(r)
                    .is_some_and(|j| j.area() * 2 >= r.area().min(a.rect.area()))
            {
                remove[i] = true;
            }
        }
        extra.push(Item {
            rect,
            role,
            access: Access {
                object: None,
                web: Some(Handle {
                    id: (u64::from(p.page) << 32) | u64::from(node),
                    site: p.site,
                    tab: p.tab,
                    page: p.page,
                    socket: socket.clone(),
                    pos: [point.0 - doc.x, point.1 - doc.y],
                }),
            },
        });
    }
    let mut index = 0;
    tree.items.retain(|_| {
        index += 1;
        !remove[index - 1]
    });
    tree.items.extend(extra);
    tree.covered.push(doc);
    // Keep distinct unexposed subregions such as a drawing canvas.
    tree.holes
        .retain(|h| !doc.has(h.center()) || h.area() * 10 < doc.area() * 9);
    tree.via = "brave-dom";
    Ok(())
}

impl Handle {
    pub fn request(&self, copy: bool) -> Result<Option<String>> {
        let reply = exchange(
            &self.socket,
            json!({"op":if copy{"copy"}else{"check"},
            "tab":self.tab,"page":self.page,"id":self.id as u32,"point":self.pos}),
            Duration::from_millis(75),
        )?;
        ensure!(reply["ok"] == true, "target changed");
        Ok(reply["text"].as_str().map(str::to_owned))
    }
}
impl Adapter for Brave {
    fn name(&self) -> &'static str {
        "brave"
    }
    fn supports(&self, w: &Window, opt: &Settings) -> bool {
        opt.browser && opt.strategy == "auto" && w.class.eq_ignore_ascii_case("brave-browser")
    }
    fn fallback(&self, w: &Window, ax: &Snapshot) -> Option<Vec<Rect>> {
        if ax.via == "brave-dom" {
            return Some(
                ax.holes
                    .iter()
                    .flat_map(|h| w.visible.iter().filter_map(|v| h.clip(*v)))
                    .collect(),
            );
        }

        None
    }
    fn capabilities(&self) -> &'static [&'static str] {
        &["atspi", "dom", "links", "copy", "vision"]
    }
    fn enrich(&self, w: &Window, opt: &Settings, tree: &mut Snapshot, deadline: Instant) {
        let _ = enrich(w, tree, deadline, opt.hover_mode);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn localised_window_title_matches_only_the_original_document() {
        let title = "Północ – Aktualności";
        for suffix in [" - Brave", " – Brave", " — Brave"] {
            assert_eq!(title_key(&format!("{title}{suffix}")), title_key(title));
        }
        assert_ne!(title_key(title), title_key("Aktualności"));
    }
    #[test]
    fn invalid_native_calls_and_frames_are_rejected() {
        assert!(host("chrome-extension://other/").is_err());
        assert!(read_message(&[0u8; 4][..]).is_err());
        assert!(read_message(&u32::MAX.to_ne_bytes()[..]).is_err());
        let mut buf = vec![];
        write_message(&mut buf, &json!({"serial":78})).unwrap();
        assert_eq!(read_message(&buf[..]).unwrap()["serial"], 78);
    }
}
