//! Colours and spacing. The light grid, the green and yellow round buttons and
//! the dark timeline come from the first Fishsticks.

use eframe::egui::{
    Color32, Context, CornerRadius, FontDefinitions, FontFamily, FontId, Shadow, Stroke, TextStyle, Theme,
    Visuals,
};
use fs_render::Colour;

pub const PAPER: Colour = Colour::rgb(0xF6F7F3);
pub const GRID: Colour = Colour::rgb(0xB9C2BC);
pub const EARTH: Colour = Colour::rgb(0xCFDCC3);
pub const EARTH_EDGE: Colour = Colour::rgb(0x8FA67F);
pub const OUTLINE: Colour = Colour::rgb(0x2B3531);
pub const VELOCITY: Colour = Colour::rgb(0x1F7A5C);
pub const MOMENTUM: Colour = Colour::rgb(0x7A4FB5);
pub const ACCELERATION: Colour = Colour::rgb(0xC2571A);
pub const FORCE: Colour = Colour::rgb(0xC42B45);
pub const DECOR: Colour = Colour::rgb(0xA9B5AC);

/// Colours for bodies, in the order they are added.
const BODIES: [u32; 7] = [0xE2574C, 0x3C7DD9, 0xF0B429, 0x2F9E78, 0x9B5DE5, 0xE8833A, 0x4BB3C4];

pub fn body(name: &str, index: usize) -> Colour {
    match name {
        "Truck" => Colour::rgb(0x6F8C84),
        "Truck cab" => Colour::rgb(0x8FB3A8),
        _ if name.starts_with("Truck") => Colour::rgb(0x4A5954),
        "Platform" => Colour::rgb(0xDDE3DA),
        "Sun" => Colour::rgb(0xF5B921),
        "Mercury" => Colour::rgb(0x8E8780),
        "Venus" => Colour::rgb(0xD98F3E),
        "Earth" => Colour::rgb(0x3C7DD9),
        "Moon" => Colour::rgb(0xA9AEB2),
        "Mars" => Colour::rgb(0xCF4B32),
        "Jupiter" => Colour::rgb(0xB07A52),
        "Saturn" => Colour::rgb(0xC7A84F),
        "Uranus" => Colour::rgb(0x4BB3C4),
        "Neptune" => Colour::rgb(0x4257C9),
        "Gold" => Colour::rgb(0xF0B429),
        "Red" => Colour::rgb(0xE2574C),
        "Blue" | "Planet" => Colour::rgb(0x3C7DD9),
        _ => Colour::rgb(BODIES[index % BODIES.len()]),
    }
}

pub const INK: Color32 = Color32::from_rgb(0x1E, 0x27, 0x23);
pub const SOFT_INK: Color32 = Color32::from_rgb(0x5C, 0x69, 0x63);
pub const GREEN: Color32 = Color32::from_rgb(0x2F, 0x9E, 0x5B);
pub const YELLOW: Color32 = Color32::from_rgb(0xF2, 0xC2, 0x3A);
pub const RED: Color32 = Color32::from_rgb(0xC4, 0x2B, 0x45);
pub const DARK: Color32 = Color32::from_rgb(0x22, 0x2B, 0x28);
pub const EDGE: Color32 = Color32::from_rgb(0xDD, 0xE2, 0xDC);
pub const PICKED: Color32 = Color32::from_rgb(0xDF, 0xF1, 0xE5);
pub const CARD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFD);

pub fn ink(c: Colour) -> Color32 {
    let [r, g, b, a] = c.0.map(|x| (x * 255.0).round() as u8);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

pub fn apply(ctx: &Context) {
    // The usual font has no raised minus sign. The one for code does.
    let mut fonts = FontDefinitions::default();
    let code = fonts.families[&FontFamily::Monospace].clone();
    let usual = fonts.families.get_mut(&FontFamily::Proportional).expect("egui has this family");
    let more: Vec<_> = code.into_iter().filter(|f| !usual.contains(f)).collect();
    usual.extend(more);
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(|s| {
        s.visuals = Visuals::light();
        s.visuals.panel_fill = CARD;
        s.visuals.window_fill = CARD;
        s.visuals.override_text_color = Some(INK);
        s.visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(0xDD, 0xE2, 0xDC));
        s.visuals.window_corner_radius = CornerRadius::same(12);
        s.visuals.window_shadow =
            Shadow { offset: [0, 3], blur: 14, spread: 0, color: Color32::from_black_alpha(28) };
        s.visuals.popup_shadow = s.visuals.window_shadow;
        s.visuals.selection.bg_fill = Color32::from_rgb(0xCB, 0xE8, 0xD6);
        s.visuals.selection.stroke = Stroke::new(1.0, INK);
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
            &mut s.visuals.widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(7);
        }
        s.spacing.item_spacing = [8.0, 6.0].into();
        s.spacing.button_padding = [9.0, 5.0].into();
        s.spacing.interact_size.y = 26.0;
        let size = |s| FontId::new(s, FontFamily::Proportional);
        s.text_styles.insert(TextStyle::Body, size(14.0));
        s.text_styles.insert(TextStyle::Button, size(14.0));
        s.text_styles.insert(TextStyle::Small, size(11.5));
        s.text_styles.insert(TextStyle::Heading, size(18.0));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{FontId, RawInput};

    #[test]
    fn no_text_shows_empty_boxes() {
        let ctx = Context::default();
        apply(&ctx);
        let mut text = "0123456789⁻⁰¹²³⁴⁵⁶⁷⁸⁹₀₁₂−·×½°′…√≤≥±∂∇∫ΔΣΦΩαγεζθμπρτφψω".to_owned();
        for l in fs_laws::CATALOGUE {
            text += &[l.name, l.equation, l.holds_when].concat();
        }
        for l in crate::lab::LABS {
            text += l.title;
            text += (l.build)().about();
        }
        for l in fs_session::lessons() {
            text += &[&l.title, &l.idea].map(String::as_str).concat();
            text.extend(l.remember.iter().chain(&l.example).chain(&l.challenge).map(String::as_str));
            for s in &l.steps {
                let all = s.say.iter().chain(&s.ask).chain(&s.because).chain(&s.options);
                text.extend(all.map(String::as_str));
            }
        }
        for u in fs_session::course() {
            text += &[&u.name, &u.about].map(String::as_str).concat();
        }
        for n in fs_session::notes() {
            text += &[&n.name, &n.about].map(String::as_str).concat();
            text += n.holds.as_deref().unwrap_or_default();
            n.symbols.iter().for_each(|s| text += s.split_once(": ").expect("letter: meaning").1);
        }
        let mut missing = String::new();
        let mut out = ctx.run_ui(RawInput::default(), |ui| {
            let font = FontId::proportional(14.0);
            missing =
                ui.fonts_mut(|f| text.chars().filter(|&c| c != '\n' && !f.has_glyph(&font, c)).collect());
        });
        out.textures_delta.clear();
        assert_eq!(missing, "");
    }
}
