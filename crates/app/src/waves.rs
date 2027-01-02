//! Oscillations and waves as labs: towers on a table that shakes, a rope, a
//! trombone, and sound in a room. See docs/app/labs.md and docs/engine/waves.md.

mod fine;
mod hall;
mod row;
mod strung;

use crate::icons::{Icon, button_in};
use crate::lab::{Edit, Lab};
use crate::theme;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Ui, Vec2};
use fs_render::Colour;

pub fn resonance() -> Box<dyn Lab> {
    Box::new(row::Row::new())
}

pub fn pulse() -> Box<dyn Lab> {
    Box::new(strung::Strung::pulse())
}

pub fn joined() -> Box<dyn Lab> {
    Box::new(strung::Strung::joined())
}

pub fn harmonics() -> Box<dyn Lab> {
    Box::new(strung::Strung::harmonics())
}

pub fn pipe() -> Box<dyn Lab> {
    Box::new(strung::Strung::pipe())
}

pub fn siren() -> Box<dyn Lab> {
    Box::new(hall::Hall::siren())
}

pub fn speakers() -> Box<dyn Lab> {
    Box::new(hall::Hall::speakers())
}

/// An icon that is on or off.
pub fn toggle(ui: &mut Ui, icon: Icon, hint: &str, on: bool) -> bool {
    button_in(ui, icon, hint, if on { theme::GREEN } else { theme::INK }, true).clicked()
}

/// An icon with a slider. A drag along it is one edit.
pub fn slide(
    ui: &mut Ui,
    icon: Icon,
    hint: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
) -> Edit {
    sliding(ui, icon, hint, value, 0.005, |v| {
        egui::Slider::new(v, range).suffix(format!(" {unit}")).max_decimals(2)
    })
}

/// The same for what spans many powers of ten.
pub fn slide_far(
    ui: &mut Ui,
    icon: Icon,
    hint: &str,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &'static str,
) -> Edit {
    sliding(ui, icon, hint, value, 0.0, |v| {
        let shown = move |x: f64, _| format!("{} {unit}", crate::format::number(x));
        egui::Slider::new(v, range).logarithmic(true).custom_formatter(shown)
    })
}

/// Start a new row if an icon, a slider and its value would run over the end of
/// this one. A row wraps only between things that know their width beforehand.
pub fn room_for_slider(ui: &mut Ui) {
    let needs = 24.0 + ui.spacing().slider_width.min(90.0) + 74.0 + 2.0 * ui.spacing().item_spacing.x;
    let begun = ui.cursor().left() > ui.max_rect().left() + 1.0;
    if ui.layout().main_wrap() && begun && ui.available_size_before_wrap().x < needs {
        ui.end_row();
    }
}

fn sliding(
    ui: &mut Ui,
    icon: Icon,
    hint: &str,
    value: &mut f64,
    rounds: f64,
    slider: impl FnOnce(&mut f64) -> egui::Slider<'_>,
) -> Edit {
    room_for_slider(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
    icon.paint(ui.painter(), rect.shrink(2.5), theme::INK, theme::YELLOW);
    response.on_hover_text(hint);
    ui.spacing_mut().slider_width = ui.spacing().slider_width.min(90.0);
    let before = *value;
    let moved = ui.add(slider(value));
    // The first change of a drag may come after its first moment.
    let begun = moved.id.with("begun");
    if moved.drag_started() || !moved.dragged() {
        ui.data_mut(|d| d.insert_temp(begun, true));
    }
    // The slider also rounds what it shows, which is no change.
    if !moved.changed() || (*value - before).abs() < f64::max(rounds, 1e-9 * before.abs()) {
        *value = before;
        return Edit::None;
    }
    let first = ui.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<bool>(begun)));
    if first { Edit::New } else { Edit::More }
}

const LOW: Colour = Colour::rgb(0x3C7DD9);
const HIGH: Colour = Colour::rgb(0xE2574C);

/// Red where the pressure is higher, blue where it is lower. At 1 it has most of
/// its colour.
fn pressure(x: f64) -> Color32 {
    let strength = x / (1.0 + x * x).sqrt();
    let (from, to) = (theme::PAPER.0, if x > 0.0 { HIGH.0 } else { LOW.0 });
    let mix = |i: usize| {
        let (a, b) = (f64::from(from[i]), f64::from(to[i]));
        (255.0 * (a + (b - a) * strength.abs())).round() as u8
    };
    Color32::from_rgb(mix(0), mix(1), mix(2))
}

fn label(painter: &Painter, at: Pos2, text: &str, colour: Color32) {
    painter.text(at, Align2::CENTER_CENTER, text, FontId::proportional(13.0), colour);
}

/// Of several checks of the same law, the one that says most: a broken one, then
/// one out of scope by the most, then the one that is furthest off.
fn worst(all: impl Iterator<Item = fs_laws::Verdict>) -> Vec<fs_laws::Verdict> {
    use fs_laws::State;
    let rank = |v: &fs_laws::Verdict| {
        let size = v.expected.iter().fold(0.0, |m: f64, x| m.max(x.abs())) / v.tolerance;
        match v.state() {
            State::Broken => (2, v.residual() / v.tolerance),
            State::FailsAsPredicted => (1, size),
            State::Holds => (0, v.residual() / v.tolerance),
        }
    };
    let mut out: Vec<fs_laws::Verdict> = vec![];
    for v in all {
        match out.iter_mut().find(|w| w.law.id == v.law.id) {
            Some(w) if rank(&v) > rank(w) => *w = v,
            Some(_) => {}
            None => out.push(v),
        }
    }
    out
}
