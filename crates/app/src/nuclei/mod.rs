//! Nuclei and particles as labs. All of them look into the same chamber, and what
//! is in it looks the same everywhere. See docs/engine/nuclei.md.

mod builder;
mod chain;
mod fusion;
mod map;
mod quarks;
mod reactions;
mod shields;
mod wood;

use crate::icons::Icon;
use crate::modern::{BLUE, SUN};
use crate::optics::{CHALK, FAINT, Paper};
use crate::theme;
use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2, epaint::Hsva,
};
use fs_core::{V3, v3};
use fs_nuclei::chamber::{Chamber, Slab, Source};
use fs_nuclei::matter::{self, Stuff};
use fs_nuclei::{Particle, find};

pub use builder::{nucleus, uranium};
pub use chain::chain;
pub use fusion::fusion;
pub use quarks::quarks;
pub use reactions::reactions;
pub use shields::shields;
pub use wood::wood;

const PROTON: Color32 = Color32::from_rgb(0xE2, 0x57, 0x4C);
const NEUTRON: Color32 = Color32::from_rgb(0x9A, 0xA6, 0xA0);

/// The colour of a kind of particle, in every scene.
fn tint(p: &Particle) -> Color32 {
    match p {
        _ if p.id == "photon" => SUN,
        _ if p.lepton != [0, 0] && p.charge == 0 => Color32::from_rgb(0x7C, 0x8B, 0x86),
        _ if p.lepton != [0, 0] => BLUE,
        _ if p.baryon < 0 => Color32::from_rgb(0xB0, 0x6A, 0xD9),
        _ if p.baryon > 1 => Color32::from_rgb(0xE8, 0x8B, 0x45),
        _ if p.baryon == 1 && p.charge == 0 && p.strange == 0 => NEUTRON,
        _ if p.baryon == 1 => PROTON,
        _ => Color32::from_rgb(0x3F, 0xB0, 0x8A),
    }
}

/// A particle with its symbol, set smaller where it is long. `size` is on the
/// screen.
fn ball(painter: &Painter, what: &Particle, at: Pos2, r: f32) {
    painter.circle(at, r, tint(what), Stroke::new((0.09 * r).clamp(0.6, 1.4), CHALK));
    if r < 5.5 {
        return;
    }
    let long = what.symbol.chars().count() as f32;
    // Two lines for what would be too small in one.
    if let Some(rest) = what.symbol.strip_prefix("anti-") {
        for (text, up, size) in [("anti", 0.36, 0.55), (rest, -0.24, 0.9)] {
            let at = at - Vec2::new(0.0, up * r);
            painter.text(at, Align2::CENTER_CENTER, text, FontId::proportional(size * r), Color32::BLACK);
        }
        return;
    }
    let letters = (1.15 * r).min(3.0 * r / long).clamp(6.0, 22.0);
    painter.text(at, Align2::CENTER_CENTER, what.symbol, FontId::proportional(letters), Color32::BLACK);
}

/// The place in the drawing where the chamber is seen.
#[derive(Clone, Copy)]
struct Window {
    /// Its middle, and half its size, in units of the drawing.
    middle: V3,
    half: [f64; 2],
    /// Units of the drawing for a metre of the chamber.
    zoom: f64,
}

impl Window {
    /// From the chamber to the drawing.
    fn out(&self, r: V3) -> V3 {
        self.middle + v3(r.x, r.y, 0.0) * self.zoom
    }

    /// From the drawing to the chamber.
    fn inside(&self, r: V3) -> V3 {
        (r - self.middle) / self.zoom
    }

    fn holds(&self, r: V3) -> bool {
        let d = r - self.middle;
        d.x.abs() < self.half[0] && d.y.abs() < self.half[1]
    }

    /// Half the size of a chamber that just fills it, in metres.
    fn chamber(&self) -> [f64; 2] {
        self.half.map(|h| h / self.zoom)
    }

    fn rect(&self, p: &Paper) -> Rect {
        let half = v3(self.half[0], self.half[1], 0.0);
        Rect::from_two_pos(p.at(self.middle - half), p.at(self.middle + half))
    }
}

fn ink_of(stuff: &Stuff) -> Color32 {
    match stuff.id {
        "paper" => Color32::from_rgb(0xF3, 0xEC, 0xD8),
        "aluminium" => Color32::from_rgb(0xA9, 0xBC, 0xC6),
        "lead" => Color32::from_rgb(0x5D, 0x66, 0x72),
        "boron" => Color32::from_rgb(0x4A, 0x52, 0x50),
        "water" => Color32::from_rgb(0x1E, 0x4B, 0x66),
        _ => Color32::from_rgb(0x1C, 0x25, 0x27),
    }
}

/// Everything in the chamber but its atoms, which each scene shows in its own size.
fn draw_chamber(p: &Paper, painter: &Painter, w: &Window, c: &Chamber, glow: u8) -> Painter {
    let rect = w.rect(p);
    let back = if c.fill.id == "water" {
        Color32::from_rgb(0x12, 0x30 + glow / 2, 0x44 + glow)
    } else {
        Color32::from_rgb(0x0E, 0x14, 0x17)
    };
    painter.rect(rect, 6.0, back, Stroke::new(1.4, FAINT), StrokeKind::Outside);
    let inside = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let unit = p.camera.scale as f32;
    if c.field != 0.0 {
        // Points of arrows that come out of the picture.
        let ink = FAINT.gamma_multiply(0.6);
        let (nx, ny) = ((2.0 * w.half[0]) as i32, (2.0 * w.half[1]) as i32);
        for i in 0..=nx {
            for k in 0..=ny {
                let r = v3(f64::from(i) - 0.5 * f64::from(nx), f64::from(k) - 0.5 * f64::from(ny), 0.0);
                inside.circle_filled(p.at(w.middle + r), 1.6, ink);
            }
        }
    }
    for s in &c.slabs {
        draw_slab(p, &inside, w, s, false);
    }
    for t in c.tracks() {
        let age = t.ended.map_or(0.0, |e| (c.step_number() - e) as f32 / c.fade as f32);
        let ink = tint(t.what).gamma_multiply(1.0 - age);
        let points: Vec<Pos2> = t.points.iter().map(|&r| p.at(w.out(r))).collect();
        match t.what.id {
            // Light shows no track of its own.
            "photon" => inside.extend(Shape::dashed_line(&points, Stroke::new(1.3, ink), 7.0, 4.0)),
            _ if t.what.lepton != [0, 0] && t.what.charge == 0 => {
                inside.extend(Shape::dotted_line(&points, ink.gamma_multiply(0.6), 9.0, 0.8));
            }
            _ => {
                let wide = if t.what.baryon > 1 { 3.2 } else { 1.6 };
                inside.line(points, Stroke::new(wide, ink));
            }
        };
    }
    for f in c.flyers() {
        let size = 0.05 + 0.025 * f64::from(f.what.baryon.min(8));
        inside.circle_filled(p.at(w.out(f.r)), (size as f32 * unit).max(2.0), tint(f.what));
    }
    if let Some(k) = &c.counter {
        let half = v3(k.half[0], k.half[1], 0.0);
        let rect = Rect::from_two_pos(p.at(w.out(k.at - half)), p.at(w.out(k.at + half)));
        let lit = k.latest.is_some_and(|l| c.step_number() - l < 6);
        let ink = if lit { SUN } else { Color32::from_rgb(0x2E, 0x3B, 0x3E) };
        inside.rect(rect, 5.0, ink, Stroke::new(1.6, CHALK), StrokeKind::Inside);
    }
    for s in &c.sources {
        draw_source(p, &inside, p.at(w.out(s.r)));
    }
    inside
}

/// Rings that spread from where something happened.
fn draw_flashes(p: &Paper, painter: &Painter, w: &Window, c: &Chamber, size: f64, steps: f64) {
    for e in c.events() {
        let age = ((c.step_number() - e.step) as f64 / steps) as f32;
        if age < 1.0 {
            let r = (size * p.camera.scale) as f32 * (0.35 + age);
            painter.circle_stroke(p.at(w.out(e.r)), r, Stroke::new(2.6 * (1.0 - age), Color32::WHITE));
        }
    }
}

fn draw_slab(p: &Paper, painter: &Painter, w: &Window, s: &Slab, picked: bool) {
    let half = v3(s.half[0], s.half[1], 0.0);
    let rect = Rect::from_two_pos(p.at(w.out(s.at - half)), p.at(w.out(s.at + half)));
    let edge = if picked { Stroke::new(2.4, SUN) } else { Stroke::new(1.0, CHALK.gamma_multiply(0.6)) };
    painter.rect(rect, 2.0, ink_of(s.stuff), edge, StrokeKind::Inside);
}

/// A lump in its holder, with the sign for danger from rays.
fn draw_source(p: &Paper, painter: &Painter, at: Pos2) {
    let r = (0.34 * p.camera.scale) as f32;
    painter.circle(at, r, theme::YELLOW, Stroke::new(1.6, theme::INK));
    for k in 0..3u8 {
        let turn = f32::from(k) * 120.0 - 120.0;
        let edge = |a: f32, far: f32| at + Vec2::angled((turn + a).to_radians()) * r * far;
        let blade =
            vec![edge(0.0, 0.25), edge(0.0, 0.85), edge(30.0, 0.88), edge(60.0, 0.85), edge(60.0, 0.25)];
        painter.add(Shape::convex_polygon(blade, theme::INK, Stroke::NONE));
    }
    painter.circle_filled(at, 0.16 * r, theme::INK);
}

/// Things to drag from the bar. The same in every scene that offers them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Neutron,
    Lump(&'static str),
    Plate(&'static str),
    Counter,
}

/// Lumps: what they are of, the icon, the name, and what they send out.
const LUMPS: [(&str, Icon, &str, &str); 4] = [
    ("americium-241", Icon::AlphaRays, "Americium, from a smoke alarm. Sends out alpha rays", "Alpha"),
    ("yttrium-90", Icon::BetaRays, "Strontium with its yttrium. Sends out beta rays", "Beta"),
    ("barium-137m", Icon::GammaRays, "Caesium in a steel case, which lets only gamma rays out", "Gamma"),
    ("sodium-22", Icon::Positive, "Sodium-22. Sends out antimatter: positrons", "Positrons"),
];
/// Plates: of what, the icon, the name, how thick in metres.
const PLATES: [(&str, Icon, &str, f64); 5] = [
    ("paper", Icon::Sheet, "Sheet of paper", 1e-4),
    ("aluminium", Icon::Metal, "Plate of aluminium", 5e-3),
    ("lead", Icon::Block, "Plate of lead", 1e-2),
    ("water", Icon::Bubble, "Water", 1e-2),
    ("boron", Icon::Beam, "Boron, which swallows neutrons", 1e-2),
];

fn stuff(id: &str) -> &'static Stuff {
    let all = [&matter::PAPER, &matter::ALUMINIUM, &matter::LEAD, &matter::WATER, &matter::BORON];
    all.into_iter().find(|s| s.id == id).expect("listed")
}

impl Thing {
    fn slot(self) -> (Icon, &'static str) {
        match self {
            Self::Neutron => (Icon::Neutron, "A neutron"),
            Self::Lump(id) => LUMPS.iter().find(|l| l.0 == id).map(|l| (l.1, l.2)).expect("listed"),
            Self::Plate(id) => PLATES.iter().find(|l| l.0 == id).map(|l| (l.1, l.2)).expect("listed"),
            Self::Counter => (Icon::Speaker, "A counter, which clicks for each ray"),
        }
    }
}

/// What a hand can hold in the chamber.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Lump(usize),
    Plate(usize),
    Counter,
}

/// What is at this place of the chamber, or this near.
fn part_at(c: &Chamber, r: V3, reach: f64) -> Option<Part> {
    let on = |at: V3, half: [f64; 2]| {
        (r.x - at.x).abs() < half[0] + reach && (r.y - at.y).abs() < half[1] + 0.3 * reach
    };
    let lump = c.sources.iter().rposition(|s| (s.r - r).length() < reach);
    let plate = || c.slabs.iter().rposition(|s| on(s.at, s.half));
    let counter = || c.counter.filter(|k| on(k.at, k.half));
    lump.map(Part::Lump).or_else(|| plate().map(Part::Plate)).or_else(|| counter().map(|_| Part::Counter))
}

fn part_place(c: &mut Chamber, part: Part) -> Option<&mut V3> {
    match part {
        Part::Lump(i) => c.sources.get_mut(i).map(|s| &mut s.r),
        Part::Plate(i) => c.slabs.get_mut(i).map(|s| &mut s.at),
        Part::Counter => c.counter.as_mut().map(|k| &mut k.at),
    }
}

fn throw_away(c: &mut Chamber, part: Part) {
    match part {
        Part::Lump(i) => drop(c.sources.remove(i)),
        Part::Plate(i) => drop(c.slabs.remove(i)),
        Part::Counter => c.counter = None,
    }
}

fn lump(id: &str, r: V3, often: f64, spread: f64) -> Source {
    Source { what: find(id).expect("listed"), r, often, spread }
}

/// A plate that is drawn so wide and high, in metres, whatever its thickness is.
fn plate(id: &str, at: V3, thick: f64, half: [f64; 2]) -> Slab {
    // One that is thicker than it is drawn gets wider.
    let half = [half[0].max(0.5 * thick), half[1]];
    Slab { stuff: stuff(id), at, half, thinner: 2.0 * half[0] / thick }
}

/// A length as people say it.
fn length(metres: f64) -> String {
    match metres {
        m if m < 0.0995e-2 => format!("{} mm", crate::format::number((m * 1e5).round() / 100.0)),
        m if m < 1e-2 => format!("{:.1} mm", m * 1e3),
        m => format!("{:.1} cm", m * 1e2),
    }
}

/// A time as people say it, from less than a wink to the age of the world.
fn spell(seconds: f64) -> String {
    const DAY: f64 = 86_400.0;
    const YEAR: f64 = 365.25 * DAY;
    let round = |x: f64| {
        let digits = usize::from(x < 9.95);
        format!("{x:.digits$}")
    };
    match seconds {
        s if s < 1e-12 => format!("{} s", crate::format::number(s)),
        s if s < 1e-9 => "less than a billionth of a second".into(),
        s if s < 1e-6 => format!("{} billionths of a second", round(s * 1e9)),
        s if s < 1e-3 => format!("{} millionths of a second", round(s * 1e6)),
        s if s < 1.0 => format!("{} thousandths of a second", round(s * 1e3)),
        s if s < 120.0 => format!("{} seconds", round(s)),
        s if s < 7200.0 => format!("{} minutes", round(s / 60.0)),
        s if s < 2.0 * DAY => format!("{} hours", round(s / 3600.0)),
        s if s < 2.0 * YEAR => format!("{} days", round(s / DAY)),
        s if s < 1e4 * YEAR => format!("{} years", round(s / YEAR)),
        s if s < 1e6 * YEAR => format!("{} thousand years", round(s / YEAR / 1e3)),
        s if s < 1e9 * YEAR => format!("{} million years", round(s / YEAR / 1e6)),
        s if s < 1e15 * YEAR => format!("{} billion years", round(s / YEAR / 1e9)),
        s => format!("{} years", crate::format::number(s / YEAR)),
    }
}

/// Words on a dark patch, so that they can be read over tracks.
fn label(painter: &Painter, at: Pos2, anchor: Align2, text: &str, ink: Color32) {
    let size = 13.0 * crate::optics::letters(painter);
    let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(size), ink);
    let rect = anchor.anchor_size(at, galley.size());
    painter.rect_filled(rect.expand2(Vec2::new(5.0, 2.0)), 4.0, Color32::from_black_alpha(150));
    painter.galley(rect.min, galley, ink);
}

/// From green for what lasts to red for what is gone at once.
fn lasting(half_life: f64) -> Color32 {
    if half_life.is_infinite() {
        return Color32::from_rgb(0xF4, 0xF6, 0xF0);
    }
    // From 10⁻⁹ s to 10¹⁷ s, the age of the world.
    let part = ((fs_core::math::ln(half_life) / std::f64::consts::LN_10 + 9.0) / 26.0).clamp(0.0, 1.0) as f32;
    Hsva::new(0.01 + 0.38 * part, 0.75, 0.55 + 0.3 * part, 1.0).into()
}
