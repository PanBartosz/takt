//! Noninteractive smoke checks. Never take a screenshot or print a title.
use crate::{config, desktop, socket};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

#[derive(Serialize)]
struct Check {
    name: &'static str,
    required: bool,
    ok: bool,
    help: &'static str,
}
fn ping() -> Result<()> {
    let mut stream = UnixStream::connect(socket()?)?;
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    let opt = config::Settings::default();
    let req = crate::Request {
        cmd: "status".into(),
        palette: config::Palette::load(&opt),
        opt,
        direction: None,
        filter: Default::default(),
        clear: String::new(),
        replay: false,
    };
    stream.write_all(&serde_json::to_vec(&req)?)?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut buf = Vec::new();
    stream.take(16384).read_to_end(&mut buf)?;
    ensure!(
        serde_json::from_slice::<serde_json::Value>(&buf)?["mode"].is_string(),
        "invalid status"
    );
    Ok(())
}
pub fn check(json: bool) -> Result<()> {
    let mut rows = Vec::new();
    let mut check = |name, required, ok, help| {
        rows.push(Check {
            name,
            required,
            ok,
            help,
        })
    };
    check(
        "Configuration",
        true,
        config::active().is_ok(),
        "Check config.json and XDG_RUNTIME_DIR. Try takt profiles for details.",
    );
    check(
        "Wayland",
        true,
        wayland_client::Connection::connect_to_env().is_ok(),
        "Run this inside the graphical session.",
    );
    check(
        "Hyprland IPC",
        true,
        desktop::monitors().is_ok(),
        "Check HYPRLAND_INSTANCE_SIGNATURE and active displays.",
    );
    check(
        "Daemon",
        true,
        ping().is_ok(),
        "Start takt.service or run takt serve in another terminal.",
    );
    check(
        "AT-SPI",
        false,
        crate::ax::Registry::find(Instant::now() + Duration::from_millis(450)).is_ok(),
        "Check the accessibility bus and toolkit settings. Auto can use visual detection.",
    );
    check(
        "Clipboard",
        false,
        std::path::Path::new("/usr/bin/wl-copy").is_file(),
        "Install wl-clipboard for Space Y.",
    );
    check(
        "Bubblewrap",
        false,
        std::path::Path::new("/usr/bin/bwrap").is_file(),
        "Needed for the bundled user service.",
    );
    let ok = rows.iter().all(|r| !r.required || r.ok);
    if json {
        println!(
            "{}",
            serde_json::json!({"version":env!("CARGO_PKG_VERSION"),"ok":ok,"checks":rows})
        );
    } else {
        println!("Takt {} · local checks", env!("CARGO_PKG_VERSION"));
        for r in rows {
            let state = if r.ok {
                "ok"
            } else if r.required {
                "error"
            } else {
                "optional"
            };
            println!("  {state:<10} {}", r.name);
            if !r.ok {
                println!("             {}", r.help)
            }
        }
        if ok {
            println!("Try takt preview --scope window. Press Esc to exit.");
        }
    }
    ensure!(ok, "one or more required checks failed");
    Ok(())
}
