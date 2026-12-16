use crate::{
    config::{Palette, Settings},
    desktop::Rect,
    engine::Target,
};
use anyhow::Result;
use cairo::{Context, FontSlant, FontWeight};
use std::f64::consts::{FRAC_PI_2, PI};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    #[default]
    Hints,
    Menu,
    Scroll,
    Grid,
}
pub struct View<'a> {
    pub fade: f64,
    pub palette: &'a Palette,
    pub opt: &'a Settings,
    pub targets: &'a [Target],
    pub rotation: usize,
    pub prefix: &'a str,
    pub page: Page,
    pub grid: Rect,
    pub prompt: &'a str,
    pub waiting: bool,
    pub ring: Option<(i32, i32)>,
}
/// Fontconfig and FreeType initialize lazily. Pay the one-off cost on startup.
pub fn warm_fonts() -> Result<()> {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 32, 32)?;
    let c = Context::new(&surface)?;
    let defaults = Settings::default();
    for family in [&*defaults.font, "sans-serif"] {
        c.select_font_face(family, FontSlant::Normal, FontWeight::Bold);
        c.set_font_size(f64::from(defaults.size));
        c.show_text("ABCDEFGHIJKLMNOPQRSTUVWXYZąęść")?;
    }
    Ok(())
}
fn color(c: &Context, rgb: u32, alpha: f64) {
    c.set_source_rgba(
        ((rgb >> 16) & 255) as f64 / 255.,
        ((rgb >> 8) & 255) as f64 / 255.,
        (rgb & 255) as f64 / 255.,
        alpha,
    )
}
fn rounded(c: &Context, r: Rect, radius: u32) {
    let (x, y, w, h) = (r.x as f64, r.y as f64, r.w as f64, r.h as f64);
    let d = (radius as f64).min(w / 2.).min(h / 2.);
    if d <= 0. {
        c.rectangle(x, y, w, h);
        return;
    }
    c.new_sub_path();
    c.arc(x + w - d, y + d, d, -FRAC_PI_2, 0.);
    c.arc(x + w - d, y + h - d, d, 0., FRAC_PI_2);
    c.arc(x + d, y + h - d, d, FRAC_PI_2, PI);
    c.arc(x + d, y + d, d, PI, PI + FRAC_PI_2);
    c.close_path();
}
fn text(c: &Context, t: &str, p: (i32, i32)) -> Result<()> {
    let e = c.text_extents(t)?;
    c.move_to(
        p.0 as f64 - e.x_bearing() - e.width() / 2.,
        p.1 as f64 - e.y_bearing() - e.height() / 2.,
    );
    c.show_text(t)?;
    Ok(())
}
fn banner(c: &Context, screen: Rect, p: &Palette, lines: &[&str]) -> Result<()> {
    c.select_font_face("sans-serif", FontSlant::Normal, FontWeight::Bold);
    c.set_font_size(14.);
    let h = lines.len() as i32 * 28 + 24;
    let mut width = lines
        .iter()
        .map(|l| c.text_extents(l).map_or(0, |t| t.width().ceil() as i32))
        .max()
        .unwrap_or(0)
        + 54;
    if width > screen.w - 24 {
        c.set_font_size((14. * f64::from(screen.w - 78) / f64::from(width - 54)).max(6.));
        width = (screen.w - 24).max(1);
    }
    let r = Rect::new(
        screen.center().0 - width / 2,
        screen.bottom() - h - 38,
        width,
        h,
    );
    rounded(c, r, p.radius + 2);
    color(c, p.surface, 0.99);
    c.fill_preserve()?;
    color(c, p.accent, 0.76);
    c.set_line_width(1.);
    c.stroke()?;
    for (i, line) in lines.iter().enumerate() {
        color(c, if i == 0 { p.accent } else { p.text }, 1.);
        text(c, line, (r.center().0, r.y + 25 + 28 * i as i32))?;
    }
    Ok(())
}

pub fn subgrid(r: Rect, i: usize) -> Rect {
    let (x, y) = (i as i32 % 3, i as i32 / 3);
    Rect::new(
        r.x + x * r.w / 3,
        r.y + y * r.h / 3,
        ((x + 1) * r.w / 3 - x * r.w / 3).max(1),
        ((y + 1) * r.h / 3 - y * r.h / 3).max(1),
    )
}
pub const GRID: &str = "qweasdzxc";
pub fn paint(c: &Context, b: Rect, v: &View, layout: &mut crate::badges::Layout) -> Result<()> {
    let (p, opt) = (v.palette, v.opt);
    c.translate(-f64::from(b.x), -f64::from(b.y));
    if let Some((x, y)) = v.ring {
        color(c, p.accent, 0.98);
        c.set_line_width(2.);
        if p.radius <= 2 {
            c.rectangle((x - 11) as f64, (y - 11) as f64, 22., 22.)
        } else {
            c.arc(x as f64, y as f64, 12., 0., 2. * PI)
        }
        c.stroke()?;
        return Ok(());
    }
    c.select_font_face(&opt.font, FontSlant::Normal, FontWeight::Bold);
    c.set_font_size(f64::from(opt.size));
    match v.page {
        Page::Menu => {
            return banner(
                c,
                b,
                p,
                &[
                    p.language.pick("TAKT     ·     Choose an action                               P   Settings       Esc   Cancel","TAKT     ·     Wybierz akcję                                P   Ustawienia       Esc   Anuluj"),
                    p.language.pick("Space   Click     R   Right     M   Middle     D   Double     L   Ctrl + click     C   Repeat","Spacja   Kliknij     R   Prawy     M   Środkowy     D   Podwójny     L   Link     C   Seria"),
                    p.language.pick("H   Hover         V   Drag         S   Scroll         G   Grid         T   Next display","H   Najedź         V   Przeciągnij         S   Przewiń         G   Siatka         T   Zmień ekran"),
                    p.language.pick("F   Fields         B   Buttons         A   Links         W   Window         Y   Copy         K   Pin","F   Pola         B   Przyciski         A   Odsyłacze         W   Okno         Y   Kopiuj         K   Przypnij"),
                ],
            );
        }
        Page::Scroll => {
            return banner(
                c,
                b,
                p,
                &[
                    p.language.pick("H L   Horizontal       J K   Vertical       U D   Large step       Space   Actions       Esc   Finish","H L   Poziomo       J K   Pionowo       U D   Duży krok       Spacja   Akcje       Esc   Zakończ"),
                ],
            );
        }
        Page::Grid => {
            let area = v.grid;
            for (i, k) in GRID.chars().enumerate() {
                let r = subgrid(area, i);
                c.rectangle(r.x as f64, r.y as f64, r.w as f64, r.h as f64);
                color(c, p.accent, 0.045);
                c.fill_preserve()?;
                c.set_line_width(0.75);
                color(c, p.accent, 0.47);
                c.stroke()?;
                if r.w >= 16 && r.h >= 15 {
                    let (x, y) = r.center();
                    rounded(c, Rect::new(x - 10, y - 10, 20, 20), p.radius);
                    color(c, p.fill, 0.89);
                    c.fill()?;
                    color(c, p.ink, 1.);
                    text(c, &k.to_ascii_uppercase().to_string(), (x, y))?;
                }
            }
            if area.w < 50 || area.h < 50 {
                color(c, p.accent, 1.);
                let (x, y) = area.center();
                c.arc(x as f64, y as f64, 2., 0., 2. * PI);
                c.fill()?
            }
        }
        Page::Hints => {
            if v.waiting {
                return Ok(());
            }
            if v.targets.is_empty() {
                return banner(
                    c,
                    b,
                    p,
                    &[
                        p.language.pick("No targets     ·     Enter   Refresh       Space   Actions       Esc   Close","Brak celów     ·     Enter   Odśwież       Spacja   Akcje       Esc   Zamknij"),
                    ],
                );
            }
            let draw = layout.visible(c, b, opt, v.targets, v.prefix, v.rotation)?;
            let ghosts = layout.transition(v.prefix, &draw, v.targets, v.fade > 0.);
            if v.fade > 0. {
                for item in ghosts {
                    rounded(c, item.rect, p.radius);
                    color(c, p.fill, v.fade);
                    c.fill()?;
                }
            }
            for item in &draw {
                let badge = item.rect;
                let r = v.targets[item.index].rect;
                let (x, y) = r.center();
                let focus = opt.highlight && !v.prefix.is_empty();
                if focus {
                    rounded(c, r, p.radius);
                    color(c, p.accent, 0.10);
                    c.fill()?;
                }
                if opt.outline || focus {
                    rounded(c, r, p.radius);
                    color(c, p.accent, if v.prefix.is_empty() { 0.56 } else { 0.94 });
                    c.set_line_width(1.);
                    c.stroke()?;
                }
                if r.clip(badge).is_none() {
                    c.move_to(x as f64, y as f64);
                    c.line_to(badge.center().0 as f64, badge.center().1 as f64);
                    c.set_line_width(0.95);
                    color(c, p.accent, 0.85);
                    c.stroke()?;
                }
            }
            for item in draw {
                let r = item.rect;
                let label = v.targets[item.index].label.to_ascii_uppercase();
                rounded(c, r, p.radius);
                color(c, p.fill, 1.);
                c.fill_preserve()?;
                color(c, p.edge, 1.);
                c.set_line_width(0.96);
                c.stroke()?;
                if v.targets[item.index].pinned {
                    color(c, p.ink, 0.95);
                    c.rectangle(
                        f64::from(r.x + 3),
                        f64::from(r.y + 4),
                        2.,
                        f64::from(r.h - 8),
                    );
                    c.fill()?;
                }
                let e = c.text_extents(&label)?;
                let (x, y) = r.center();
                c.move_to(
                    x as f64 - e.x_advance() / 2.,
                    y as f64 + opt.size as f64 * 0.36,
                );
                if !v.prefix.is_empty() {
                    color(c, p.ink, 0.52);
                    c.show_text(&label[..v.prefix.len()])?
                }
                color(c, p.ink, 1.);
                c.show_text(&label[v.prefix.len()..])?;
            }
        }
    }
    if !v.prompt.is_empty() {
        banner(c, b, p, &[v.prompt])?
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_gap() {
        let b = Rect::new(-901, 30, 901, 803);
        assert_eq!((0..9).map(|i| subgrid(b, i).area()).sum::<i64>(), b.area())
    }
}
