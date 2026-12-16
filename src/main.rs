mod adapters;
mod app;
mod ax;
mod badges;
mod browser;
mod bus;
mod capture;
mod config;
mod desktop;
mod doctor;
mod engine;
mod herdr;
mod i18n;
mod labels;
mod platform;
mod render;
mod vision;
use anyhow::{Context, Result, bail};
use config::{Palette, Settings};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::Duration,
};
const HELP: &str = "Takt · keyboard hints for Hyprland

Usage: takt [command] [options]

  toggle, show   toggle or open the overlay, wait for the first selectable frame
  run            toggle and stay connected for the desktop settings shortcut
  preview        show the overlay with clicks disabled
  cancel         close the overlay
  actions        show the actions menu (Space)
  scroll         enter scroll mode
  serve          run the Wayland daemon in the foreground
  status         inspect the active overlay
  doctor         check the local setup (--json for scripts)
  query          list hint labels, sources and timings as JSON, without showing them
  --scope        window | screen | all      --strategy auto | atspi | vision
  --targets      compact | controls | words --mode hints | recursive_grid
  --layout       classic | corner | mixed     --filter all | fields | buttons | links | windows
  memory         show anonymous pin and usage counts
  adapters       list local providers and capabilities
  profiles       show active and saved settings, presets and layout options
  settings       open the integrated editor or the user configuration file
  set KEY=VALUE  merge one or more options into saved settings (or --session)
  forget         usage | pins (explicitly clear only that part)
  --options      settings JSON              --no-bar
  session, save  JSON settings for this session or future sessions
  bench FILE SCALE [compact|words|controls]   standalone PNG detector benchmark

Try: takt preview --scope window
     takt set --session layout=mixed size=14
     takt query --strategy atspi --filter fields
     takt reset

https://panbartosz.github.io/takt/";

#[derive(Serialize, Deserialize)]
struct Request {
    cmd: String,
    opt: Settings,
    palette: Palette,
    direction: Option<char>,
    #[serde(default)]
    replay: bool,
    #[serde(default)]
    filter: engine::Filter,
    #[serde(default)]
    clear: String,
}
fn socket() -> Result<PathBuf> {
    Ok(desktop::runtime()?.join("takt/control"))
}
fn settings_panel() -> Result<()> {
    desktop::wait_unmapped("rofi");
    let path = config::cfg().join("quickshell/ctl");
    let status = if path.is_file() && config::cfg().join("quickshell/TaktPanel.qml").is_file() {
        std::process::Command::new(path)
            .args(["toggle", "takt", "center"])
            .status()?
    } else {
        let file = config::editor_file()?;
        println!("{}", file.display());
        std::process::Command::new("xdg-open")
            .arg(file)
            .status()
            .context("open the printed file in your editor, or use takt set")?
    };
    if !status.success() {
        bail!("settings editor unavailable, use takt set")
    }
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let command = args.first().map_or("toggle", String::as_str);
    match command {
        "doctor" => return doctor::check(args.get(1).is_some_and(|o| o == "--json")),
        "set" => return config::update(&args[1..]),
        "browser-host" => return browser::host(args.get(1).context("origin required")?),
        "adapters" => {
            println!("{}", adapters::catalog());
            return Ok(());
        }
        "--help" | "-h" | "help" => {
            println!("{HELP}");
            return Ok(());
        }
        "--version" => {
            println!("takt {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        "serve" => return app::serve(),
        "herdr-relay" => return herdr::relay(),
        "bench" => {
            return vision::bench(
                args.get(1).context("PNG path required")?,
                args.get(2).context("scale required")?.parse()?,
                args.get(3).map_or("compact", String::as_str),
            );
        }
        "profiles" => {
            println!("{}", config::profiles()?);
            return Ok(());
        }
        "settings" => return settings_panel(),
        "session" | "save" | "reset" => {
            return config::apply(
                command,
                args.get(1).map(|s| serde_json::from_str(s)).transpose()?,
            );
        }
        "run" | "toggle" | "show" | "preview" | "query" | "cancel" | "actions" | "scroll"
        | "memory" | "forget" | "status" => {}
        _ => bail!("{HELP}"),
    }
    let mut opt = if matches!(command, "cancel" | "status") {
        Settings::default()
    } else {
        config::active()?
    };
    let mut direction = None;
    let mut replay = false;
    let mut filter = engine::Filter::All;
    let mut clear = String::new();
    let mut iter = args.iter().skip(1);
    while let Some(k) = iter.next() {
        let mut val = || iter.next().cloned().context("missing argument");
        match k.as_str() {
            "usage" | "pins" if command == "forget" => clear = k.to_owned(),
            "--filter" => filter = serde_json::from_value(val()?.into())?,
            "--scope" => opt.scope = val()?,
            "--strategy" => opt.strategy = val()?,
            "--mode" => opt.mode = val()?,
            "--layout" => opt.layout = serde_json::from_value(val()?.into())?,
            "--targets" => opt.targets = val()?,
            "--options" => opt = serde_json::from_str(&val()?)?,
            "--replay" if matches!(command, "actions" | "scroll") => replay = true,
            "--launcher" => desktop::wait_unmapped("rofi"),
            "--no-bar" => opt.bar = false,
            "--json" => {}
            s if command == "preview" && s.starts_with('{') => opt = serde_json::from_str(s)?,
            s if command == "scroll" && s.len() == 1 && "hjklud".contains(s) => {
                direction = s.chars().next()
            }
            _ => bail!("invalid argument {k}"),
        }
    }
    opt.validate()?;
    if command == "forget" && clear.is_empty() {
        bail!("choose usage or pins")
    }
    if command == "preview" {
        desktop::wait_unmapped("desk-panel")
    }
    let palette = Palette::load(&opt);
    let mut conn =
        UnixStream::connect(socket()?).context("start takt.service or run 'takt serve'")?;
    conn.set_read_timeout(Some(Duration::from_secs(
        if matches!(command, "run" | "preview") {
            180
        } else {
            4
        },
    )))?;
    serde_json::to_writer(
        &mut conn,
        &Request {
            cmd: command.into(),
            opt,
            palette,
            direction,
            filter,
            clear,
            replay,
        },
    )?;
    conn.flush()?;
    conn.shutdown(std::net::Shutdown::Write)?;
    let mut reply = String::new();
    conn.read_to_string(&mut reply)?;
    if reply.starts_with("error ") {
        bail!("{}", reply.trim())
    }
    if reply == "settings" && command == "run" {
        return settings_panel();
    }
    if !reply.is_empty() {
        println!("{}", reply.trim())
    }
    Ok(())
}
