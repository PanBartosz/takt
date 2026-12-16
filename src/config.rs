use crate::desktop::runtime;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelLayout {
    #[default]
    Classic,
    Corner,
    Mixed,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Ephemeral Space-L selection. Never persisted in profiles.
    #[serde(skip)]
    pub link_mode: bool,
    #[serde(skip)]
    pub hover_mode: bool,
    #[serde(skip)]
    pub filter: crate::engine::Filter,
    pub stable: bool,
    pub adaptive: bool,
    pub browser: bool,
    pub highlight: bool,
    pub transitions: bool,
    pub preset: String,
    pub strategy: String,
    pub targets: String,
    pub scope: String,
    pub mode: String,
    pub alphabet: String,
    pub alternate: bool,
    pub reverse: bool,
    pub mixed_reverse: bool,
    pub layout: LabelLayout,
    pub placement: String,
    pub size: i32,
    pub padding: i32,
    pub quiet: bool,
    pub outline: bool,
    pub ring: bool,
    pub smooth: bool,
    pub modifiers: bool,
    pub font: String,
    pub bar: bool,
    pub color: String,
    pub visual_apps: Vec<String>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            link_mode: false,
            hover_mode: false,
            filter: crate::engine::Filter::All,
            stable: true,
            adaptive: true,
            browser: true,
            highlight: true,
            transitions: true,
            preset: "Ferris".into(),
            strategy: "auto".into(),
            targets: "compact".into(),
            scope: "screen".into(),
            mode: "hints".into(),
            alphabet: "asdfgqwerthjklyuiopn".into(),
            alternate: true,
            reverse: false,
            mixed_reverse: true,
            layout: LabelLayout::Classic,
            placement: "top".into(),
            size: 12,
            padding: 3,
            quiet: true,
            outline: true,
            ring: true,
            smooth: true,
            modifiers: false,
            font: "JetBrainsMono Nerd Font Mono".into(),
            bar: true,
            color: String::new(),
            visual_apps: vec![],
        }
    }
}
impl Settings {
    pub fn spread_initials(&self) -> bool {
        if self.layout == LabelLayout::Mixed {
            self.mixed_reverse
        } else {
            self.reverse
        }
    }

    pub fn validate(&self) -> Result<()> {
        let a = &self.alphabet;
        ensure!(
            (if self.alternate { 4 } else { 2 }..=26).contains(&a.len())
                && a.bytes()
                    .enumerate()
                    .all(|(i, c)| c.is_ascii_lowercase() && !a.as_bytes()[..i].contains(&c)),
            "invalid alphabet"
        );
        ensure!(
            matches!(self.placement.as_str(), "top" | "bottom" | "center")
                && (9..=19).contains(&self.size)
                && (-2..=3).contains(&self.padding),
            "invalid label geometry"
        );
        ensure!(
            matches!(self.strategy.as_str(), "auto" | "atspi" | "vision")
                && matches!(self.targets.as_str(), "compact" | "words" | "controls")
                && matches!(self.mode.as_str(), "hints" | "recursive_grid")
                && matches!(self.scope.as_str(), "window" | "screen" | "all"),
            "invalid mode"
        );
        ensure!(
            self.color.is_empty() || hex(&self.color).is_some(),
            "use #RRGGBB for color"
        );
        ensure!(
            !self.font.is_empty() && self.font.len() <= 100 && !self.font.contains('\0'),
            "invalid font"
        );
        Ok(())
    }
}
fn hex(s: &str) -> Option<u32> {
    let raw = s.strip_prefix('#')?;
    (raw.len() == 6 && raw.bytes().all(|x| x.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(raw, 16).ok())
        .flatten()
}
fn luma(rgb: u32) -> f64 {
    let f = |i: u32| {
        let v = ((rgb >> i) & 255) as f64 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * f(16) + 0.7152 * f(8) + 0.0722 * f(0)
}
fn contrast(a: u32, b: u32) -> f64 {
    let (a, b) = (luma(a), luma(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
pub fn readable(fill: u32, fg: u32, bg: u32) -> u32 {
    let c = if contrast(fg, fill) > contrast(bg, fill) {
        fg
    } else {
        bg
    };
    if contrast(c, fill) >= 4.5 {
        c
    } else if luma(fill) > 0.179 {
        0
    } else {
        0xffffff
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Palette {
    #[serde(default)]
    pub language: crate::i18n::Language,
    pub theme: String,
    pub style: String,
    pub fill: u32,
    pub ink: u32,
    pub accent: u32,
    pub surface: u32,
    pub text: u32,
    pub edge: u32,
    pub radius: u32,
    pub animate: bool,
}
pub fn cfg() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env::var_os("HOME").unwrap_or_default()).join(".config"))
}
fn read(p: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
impl Palette {
    pub fn load(s: &Settings) -> Self {
        let root = cfg();
        let palette = read(&root.join("desktop-theme/current/palette.json")).unwrap_or_default();
        let style = read(&root.join("desktop-style/current/style.json")).unwrap_or_default();
        let get = |key: &str, fallback| {
            palette["colors"][key]
                .as_str()
                .and_then(hex)
                .unwrap_or(fallback)
        };
        let surface = get("surface", 0x212329);
        let accent = get("accent", 0xf5bd68);
        let fg = get("text", 0xf3f4f6);
        let bg = get("background", 0x111217);
        let fill = hex(&s.color).unwrap_or(if s.quiet { surface } else { accent });
        let ink = readable(fill, fg, bg);
        let edge = if s.quiet && contrast(accent, fill) >= 2. {
            accent
        } else {
            ink
        };
        Self {
            language: crate::i18n::Language::current(),
            theme: palette["id"].as_str().unwrap_or("builtin").into(),
            style: style["id"].as_str().unwrap_or("builtin").into(),
            fill,
            ink,
            accent,
            surface,
            text: readable(surface, fg, bg),
            edge,
            radius: style["panels"]["control"].as_u64().unwrap_or(4).min(10) as u32,
            animate: style["windows"]["animations"].as_bool().unwrap_or(true),
        }
    }
}
fn saved() -> PathBuf {
    cfg().join("takt/config.json")
}
fn session() -> Result<PathBuf> {
    let instance = env::var("HYPRLAND_INSTANCE_SIGNATURE").unwrap_or_default();
    ensure!(
        instance
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'),
        "bad session"
    );
    Ok(runtime()?.join(format!("takt-trial-{instance}.json")))
}
fn load(path: &Path) -> Result<Option<Settings>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    let s: Settings =
        serde_json::from_value(read(path)?).with_context(|| path.display().to_string())?;
    s.validate()?;
    Ok(Some(s))
}
pub fn editor_file() -> Result<PathBuf> {
    let path = saved();
    if !path.try_exists()? {
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        serde_json::to_writer_pretty(&mut file, &Settings::default())?;
        writeln!(file)?;
    }
    Ok(path)
}

pub fn update(args: &[String]) -> Result<()> {
    let temporary = args.iter().any(|a| a == "--session");
    let current = if temporary {
        active()?
    } else {
        load(&saved())?.unwrap_or_default()
    };
    let mut value = serde_json::to_value(current)?;
    let mut changed = false;
    for pair in args.iter().filter(|s| *s != "--session") {
        let (key, raw) = pair.split_once('=').context("expected KEY=VALUE")?;
        let slot = value
            .get_mut(key)
            .with_context(|| format!("unknown option {key}"))?;
        *slot = if slot.is_string() {
            Value::String(raw.into())
        } else {
            serde_json::from_str(raw).with_context(|| format!("invalid value for {key}"))?
        };
        changed = true;
    }
    ensure!(changed, "specify at least one KEY=VALUE");
    apply(
        if temporary { "session" } else { "save" },
        Some(serde_json::from_value(value)?),
    )
}

pub fn active() -> Result<Settings> {
    if let Some(s) = load(&session()?)? {
        Ok(s)
    } else {
        Ok(load(&saved())?.unwrap_or_default())
    }
}
pub fn apply(cmd: &str, opt: Option<Settings>) -> Result<()> {
    if cmd != "reset" {
        let s = opt.context("missing options")?;
        s.validate()?;
        let path = if cmd == "session" {
            session()?
        } else {
            saved()
        };
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        serde_json::to_writer_pretty(&mut f, &s)?;
        writeln!(f)?;
        f.sync_all()?;
        fs::rename(tmp, path)?;
    }
    if cmd != "session" && session()?.try_exists()? {
        fs::remove_file(session()?)?
    }
    Ok(())
}
pub fn profiles() -> Result<Value> {
    let saved = load(&saved())?.unwrap_or_default();
    let trial = load(&session()?)?;
    let current = trial.as_ref().unwrap_or(&saved);
    let mut presets = vec![];
    let lang = crate::i18n::Language::current();
    let tr = |a, b| lang.pick(a, b);
    for (n, d) in [
        (
            "Ferris",
            tr(
                "Alternate hands, leaving modifier keys free.",
                "Dwie dłonie na zmianę, bez liter z funkcją modyfikatorów.",
            ),
        ),
        (
            "Dyskretny",
            tr(
                "Smaller labels without outlines.",
                "Małe plakietki bez obrysu celu.",
            ),
        ),
        (
            "Kontrast",
            tr(
                "Bolder backgrounds and larger letters.",
                "Wyraźne tło i większe litery.",
            ),
        ),
        (
            "Kontrolki",
            tr(
                "Skip ordinary lines of text during visual detection.",
                "W analizie obrazu pomija zwykłe wiersze tekstu.",
            ),
        ),
        (
            "Klasyczny",
            tr(
                "Use the entire alphabet and center the labels.",
                "Cały alfabet i etykiety pośrodku.",
            ),
        ),
    ] {
        let mut opt = Settings {
            preset: n.into(),
            ..Settings::default()
        };
        match n {
            "Dyskretny" => {
                opt.size = 10;
                opt.padding = -1;
                opt.outline = false;
                opt.ring = false
            }
            "Kontrast" => {
                opt.size = 15;
                opt.quiet = false;
                opt.placement = "center".into()
            }
            "Kontrolki" => {
                opt.targets = "controls".into();
                opt.outline = false;
                opt.padding = 0
            }
            "Klasyczny" => {
                opt.alphabet = "abcdefghijklmnopqrstuvwxyz".to_string();
                opt.alternate = false;
                opt.placement = "center".into();
                opt.quiet = false;
                opt.outline = false;
                opt.padding = 0
            }
            _ => {}
        }
        let n = match n {
            "Dyskretny" => tr("Quiet", n),
            "Kontrast" => tr("Contrast", n),
            "Kontrolki" => tr("Controls", n),
            "Klasyczny" => tr("Classic", n),
            _ => n,
        };
        opt.preset = n.into();
        presets.push(json!({"name":n,"description":d,"options":opt}))
    }
    let filters = json!([
        [
            "compact",
            tr("Phrases", "Frazy"),
            tr("Group words on a line.", "Łączy słowa w wierszach.")
        ],
        [
            "controls",
            tr("Controls", "Kontrolki"),
            tr("Limit ordinary text.", "Ogranicza zwykły tekst.")
        ],
        [
            "words",
            tr("Words", "Słowa"),
            tr("Separate individual words.", "Rozdziela słowa.")
        ]
    ]);
    Ok(
        json!({"presets":presets,"active":current,"temporary":trial.is_some(),"saved":saved,
        "layouts":[
            [LabelLayout::Classic, "Takt", tr("Center labels and adjust placement as you type.","Etykiety są wyśrodkowane i mogą się przesuwać po wpisaniu litery.")],
            [LabelLayout::Corner, tr("Corner · Vimium","Róg · Vimium"), tr("Anchor labels in the top left. Press period to cycle an overlapping stack.","Etykiety zostają w lewym górnym rogu celu. Gdy na siebie zachodzą, kropka (.) odsłania kolejną.")],
            [LabelLayout::Mixed, tr("Mixed","Mieszane"), tr("Left align on wide targets and center on icons. Keep positions while typing.","Na szerokich elementach z lewej, na ikonach pośrodku. Etykiety pozostają na miejscu podczas pisania.")]
        ],"strategies":[
        {"id":"auto","name":"Auto","field":"targets","options":filters,"description":tr("Use AT-SPI first and detect shapes in windows or regions that need it.","AT-SPI wskazuje kontrolki. Gdy ich brakuje, Takt analizuje obraz danego okna lub jego części.")},
        {"id":"atspi","name":"AT-SPI","options":[],"description":tr("Use accessible controls only. Disable screen capture.","Wyłącznie elementy udostępniane przez aplikacje. Bez przechwytywania ekranu.")},
        {"id":"vision","name":tr("Visual","Obraz"),"field":"targets","options":filters,"description":tr("Find targets by shape and lettering. Useful for comparing with Auto.","Wykrywanie kształtów i napisów. Przydatne do porównania z trybem Auto.")}
        ]}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_settings_keep_their_order_and_layout() {
        let mut old: Settings =
            serde_json::from_str(r#"{"reverse":false,"placement":"bottom"}"#).unwrap();
        assert_eq!(old.layout, LabelLayout::Classic);
        assert!(!old.spread_initials());
        old.layout = LabelLayout::Mixed;
        assert!(old.spread_initials());
        old.mixed_reverse = false;
        old.reverse = true;
        let mut opt: Settings = serde_json::from_value(json!(old)).unwrap();
        assert!(!opt.spread_initials());
        opt.layout = LabelLayout::Corner;
        assert!(opt.spread_initials());
        assert_eq!(opt.placement, "bottom");
        assert!(serde_json::from_str::<Settings>(r#"{"layout":"other"}"#).is_err());
    }
    #[test]
    fn alphabet() {
        for a in ["", "a", "A", "👍", "abcabc", "ab"] {
            assert!(
                Settings {
                    alphabet: a.into(),
                    ..Default::default()
                }
                .validate()
                .is_err()
            )
        }
    }
    #[test]
    fn light_and_dark() {
        for i in 0..256 {
            let fill = i * 0x010101;
            assert!(contrast(fill, readable(fill, 0x353535, 0x787878)) >= 4.5)
        }
    }
}
