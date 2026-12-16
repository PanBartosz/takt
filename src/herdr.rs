//! Private redraw request. The sandbox has neither Herdr's control socket
//! nor the ability to run arbitrary commands on the host. Only display
//! scale and a caption-mode bit cross this socket.
use crate::desktop::{self, Rect};
use anyhow::{Result, ensure};
use std::{
    env, fs,
    io::{Read, Write},
    os::unix::{
        fs::{FileTypeExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

pub const CLASS: &str = "herdr-app";
pub const LOG: u32 = 111;
pub const DOCUMENT: u32 = 82;
pub const DIALOG: u32 = 16;
pub const LIST: u32 = 31;
pub const TOOLBAR: u32 = 63;

fn endpoint() -> Result<PathBuf> {
    Ok(desktop::runtime()?.join("takt/herdr"))
}

#[derive(Debug, PartialEq, Eq)]
pub enum View {
    Normal,
    Overlay,
    NewMenu,
    Unavailable,
}

pub fn redraw(scale: f64, words: bool) -> View {
    fn request(scale: f64, words: bool) -> Result<View> {
        let mut s = UnixStream::connect(endpoint()?)?;
        s.set_read_timeout(Some(Duration::from_millis(44)))?;
        s.write_all(&((scale * 120.).round() as u16).to_be_bytes())?;
        s.write_all(&[u8::from(words)])?;
        let mut ok = [0];
        s.read_exact(&mut ok)?;
        Ok(match ok[0] {
            1 => View::Normal,
            2 => View::Overlay,
            3 => View::NewMenu,
            _ => View::Unavailable,
        })
    }
    request(scale, words).unwrap_or(View::Unavailable)
}

fn cli(bin: &Path) -> Command {
    let mut cmd = Command::new("/usr/bin/timeout");
    cmd.args(["-k", "0.1", "0.2"])
        .arg(bin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

fn overlay_active(status: &[u8]) -> Option<View> {
    let v: serde_json::Value = serde_json::from_slice(status).ok()?;
    // The small desktop pet is a floating window, not a blocking popup.
    let layers = v["overlays"].as_array()?;
    Some(if layers.last().is_some_and(|s| s == "new-menu") {
        View::NewMenu
    } else if layers.len() > 1 || layers.iter().any(|name| name != "personal-pets") {
        View::Overlay
    } else {
        View::Normal
    })
}

// Shipped new-menu has no semantic rows. A single action can be detected
// as icon, caption, several individual words and a keyboard shortcut.
// Only collapse them when we can actually see the column of captions.
pub fn menu_rows(mut hits: Vec<Rect>, width: i32) -> Vec<Rect> {
    if width < 180 {
        return hits;
    }
    hits.sort_by_key(|r| (r.center().1, r.x));
    let mut captions = Vec::<Rect>::new();
    for &r in &hits {
        // The text column follows the leading icon. The plain section
        // heading and the icons themselves start at the outer padding.
        if !(width * 12 / 100..=width * 19 / 100).contains(&r.x) || r.w < 9 {
            continue;
        }
        if let Some(last) = captions.last() {
            let delta = r.center().1 - last.center().1;
            if delta < 12 {
                continue;
            }
            if delta > 3 * width / 10 {
                break;
            }
        } else if r.center().1 > width / 6 {
            return hits;
        }
        captions.push(r);
    }
    if captions.len() < 4 {
        return hits;
    }
    // Agents between Terminal and the three fixed actions have a single
    // digit as their shortcut. A full status caption here means disabled.
    let mut enabled = Vec::new();
    for (index, &caption) in captions.iter().enumerate() {
        if index != 0
            && index + 3 < captions.len()
            && hits.iter().any(|r| {
                (r.center().1 - caption.center().1).abs() <= 6
                    && r.x > width * 3 / 5
                    && r.w > width / 6
            })
        {
            continue;
        }
        enabled.push(caption);
    }
    enabled
}

// Files and Changes use one click handler per row, including its icon,
// filename and Git marks. Recognise the repeated row pitch in the native
// side panel before grouping. Preserve unrecognised layouts and previews.
pub fn file_rows(mut hits: Vec<Rect>, width: i32) -> Vec<Rect> {
    hits.sort_by_key(|r| r.center().1);
    let mut rows = Vec::<Vec<Rect>>::new();
    for &r in &hits {
        if let Some(row) = rows.last_mut()
            && r.center().1 - row[0].center().1 <= 6
        {
            row.push(r);
        } else {
            rows.push(vec![r]);
        }
    }
    let [title, first, second, third, ..] = rows.as_slice() else {
        return hits;
    };
    let y = |row: &[Rect]| row[0].center().1;
    let pitch = y(third) - y(second);
    if !(16..=56).contains(&pitch)
        || (y(second) - y(first) - pitch).abs() > 4
        || y(title) > pitch + 4
        || (y(first) - 2 * pitch).abs() > pitch / 2
        || ![first, second, third]
            .iter()
            .all(|row| row.iter().any(|r| r.x < width / 3))
    {
        return hits;
    }
    let mut result = Vec::new();
    let mut last = y(first) - pitch;
    let mut in_list = true;
    for row in rows.into_iter().skip(1) {
        let current = y(&row);
        in_list &= (current - last - pitch).abs() <= 5;
        if in_list {
            result.push(row.into_iter().max_by_key(|r| r.w).unwrap());
        } else {
            result.extend(row);
        }
        last = current;
    }
    result
}

fn refresh(bin: &Path, scale: u16, words: bool) -> Option<u8> {
    static REQUEST: AtomicU64 = AtomicU64::new(0);
    let status = cli(bin)
        .arg("status")
        .stdout(Stdio::piped())
        .output()
        .ok()?;
    let overlay = overlay_active(&status.stdout)?;
    if overlay == View::NewMenu {
        return Some(3);
    }
    let name = if overlay == View::Overlay {
        "personal-pane.takt-dialog".into()
    } else {
        format!(
            "personal-pane.takt-{scale}{}-{}",
            if words { "-words" } else { "" },
            REQUEST.fetch_add(1, Ordering::Relaxed)
        )
    };
    cli(bin)
        .arg("do")
        .arg(name)
        .status()
        .ok()?
        .success()
        .then_some(if overlay == View::Overlay { 2 } else { 1 })
}

// Launched alongside bwrap by the service, in the same systemd control
// group. No shell, user-supplied executable, URL, terminal ID or arguments.
pub fn relay() -> Result<()> {
    let path = endpoint()?;
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    if let Ok(meta) = path.symlink_metadata() {
        ensure!(
            meta.file_type().is_socket() && UnixStream::connect(&path).is_err(),
            "occupied Herdr endpoint"
        );
        fs::remove_file(&path)?;
    }
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let profile = env::var_os("HERDR_APP_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config/herdr-app"));
    let bin = home.join(".local/bin/herdr-app");
    let listener = UnixListener::bind(path)?;
    for incoming in listener.incoming() {
        let mut stream = incoming?;
        let mut request = [0; 3];
        stream.set_read_timeout(Some(Duration::from_millis(25)))?;
        if stream.read_exact(&mut request).is_err() {
            continue;
        }
        let scale = u16::from_be_bytes([request[0], request[1]]);
        let installed = (60..=600).contains(&scale)
            && profile.join("mods/personal-pane/takt.js").is_file()
            && profile
                .join("herdr-app.sock")
                .metadata()
                .is_ok_and(|m| m.file_type().is_socket());
        let reply = if installed {
            refresh(&bin, scale, request[2] == 1).unwrap_or(0)
        } else {
            0
        };
        let _ = stream.write_all(&[reply]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_icons_names_and_git_marks_share_one_click() {
        let mut hits = vec![Rect::new(12, 14, 32, 13), Rect::new(288, 14, 26, 13)];
        for row in 0..5 {
            hits.push(Rect::new(40, 52 + row * 28, 84, 13));
            hits.push(Rect::new(349, 54 + row * 28, 8, 8));
        }
        hits.push(Rect::new(320, 580, 40, 23));
        let rows = file_rows(hits, 368);
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].w, 84);
        assert_eq!(rows[5].y, 580);
    }
    #[test]
    fn new_menu_one_hint_per_enabled_row() {
        let hits = vec![
            Rect::new(16, 16, 7, 10),
            Rect::new(38, 16, 51, 11),
            Rect::new(194, 18, 41, 10),
            Rect::new(15, 50, 72, 11),
            Rect::new(38, 77, 64, 13),
            Rect::new(38, 108, 77, 12),
            Rect::new(172, 110, 63, 10),
            Rect::new(38, 139, 39, 12),
            Rect::new(172, 141, 63, 10),
            Rect::new(39, 172, 28, 12),
            Rect::new(69, 175, 36, 11),
            Rect::new(39, 203, 90, 12),
            Rect::new(38, 235, 96, 13),
            Rect::new(38, 384, 120, 11),
        ];
        let rows = menu_rows(hits, 250);
        assert_eq!(
            rows.iter().map(|r| r.y).collect::<Vec<_>>(),
            [16, 77, 172, 203, 235]
        );
    }

    #[test]
    fn only_a_single_passive_pet_is_nonblocking() {
        for (json, expected) in [
            ("[]", View::Normal),
            (r#"["personal-pets"]"#, View::Normal),
            (r#"["personal-pets","personal-pets"]"#, View::Overlay),
            (r#"["personal-library"]"#, View::Overlay),
            (r#"["personal-pets","new-menu"]"#, View::NewMenu),
        ] {
            let status = format!(r#"{{"overlays":{json}}}"#);
            assert_eq!(overlay_active(status.as_bytes()), Some(expected));
        }
        assert_eq!(overlay_active(b"{}"), None);
    }
}
