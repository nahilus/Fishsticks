//! What a hand can do on the table: put things there, move, turn and change
//! them, and throw them away.

use super::{Shown, TableLab, UM, WHOLE};
use crate::icons::{Icon, button_in};
use crate::lab::{Edit, Phase, Touch, slide_by};
use crate::optics::colour::name;
use crate::theme;
use crate::waves::{slide, toggle};
use eframe::egui::{ComboBox, Sense, Ui, Vec2};
use fs_core::math::{TAU, atan2, turn};
use fs_core::{V3, v3};
use fs_optics::bench::wrapped;
use fs_optics::table::{CARD, CELL, GASES, Piece, Shine, What};
use fs_optics::{GLASSES, Kind, Slits};
use std::rc::Rc;

/// What a hand holds, or what a hint points at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Held {
    Thing(usize),
    /// The knob that turns it.
    Knob(usize),
    /// Of a wall, an edge of one of its slits, which moves with its mirror image.
    Edge(usize, usize),
    /// The middle of one of its slits.
    Slit(usize, usize),
    /// The rim of a lens.
    Rim(usize),
    /// The dot on a ring that stands still, or on one that is being drawn.
    Dot(usize),
    /// The tip of the arrow for the ether.
    Wind,
}

pub(super) const MOST: usize = 14;

pub(super) const SLOTS: [(Icon, &str); 13] = [
    (Icon::Beams, "Laser, a beam of light"),
    (Icon::Lamp, "Lamp, which shines from one point"),
    (Icon::Slits, "Wall with slits"),
    (Icon::Glass, "Plate of glass, or a film"),
    (Icon::Lens, "Lens"),
    (Icon::Prism, "Prism"),
    (Icon::Bubble, "Ball of glass"),
    (Icon::Rough, "Rough glass"),
    (Icon::Dust, "Dust"),
    (Icon::Mirror, "Mirror"),
    (Icon::HalfMirror, "Half mirror, which lets half of the light through"),
    (Icon::Card, "Black card, which stops light"),
    (Icon::Eye, "Eye, which tells how bright it is"),
];

/// Middle of the ether's arrow, and how long it is at the speed of light.
const WIND_AT: [f64; 2] = [0.72, 0.76];
pub(super) const WIND_SCALE: f64 = 7.0 * UM;
/// Faster than this, an arrow would leave the table.
const STRONGEST: f64 = 0.3;

fn whole(x: f64, from: f64, to: f64) -> f64 {
    (x.clamp(from, to) / CELL).round() * CELL
}

/// Most slits that fit on a table this high.
fn most_slits(tall: f64) -> usize {
    ((tall - 1.0 * UM) / UM) as usize
}

/// Keep slits apart from each other, and on the table.
fn fit(slits: &mut Slits, tall: f64) {
    if slits.count > 1 {
        slits.apart = whole(slits.apart, UM, (tall / slits.count as f64).clamp(UM, 4.0 * UM));
    }
    let widest = if slits.count > 1 { (0.8 * slits.apart).min(4.0 * UM) } else { 6.0 * UM };
    slits.width = (slits.width.clamp(0.4 * UM, widest) / CELL + 1e-6).floor() * CELL;
}

/// Whether a thing goes on past the top and the bottom of the table.
pub(super) fn endless(piece: &Piece) -> bool {
    match piece.what {
        What::Beam { half, .. } | What::Wall { half, .. } | What::Rough { half, .. } => half >= WHOLE,
        What::Glass { frame, .. } => frame >= WHOLE,
        What::Moving(_) => true,
        _ => false,
    }
}

/// From the middle of a thing to its knob, in its own axes. What looks the same
/// from all sides, or goes on past the table, has none.
fn knob(piece: &Piece) -> Option<V3> {
    let above = |half: f64| Some(v3(0.0, half + 0.6 * UM, 0.0));
    if endless(piece) {
        return None;
    }
    match piece.what {
        What::Beam { .. } => Some(v3(1.3 * UM, 0.0, 0.0)),
        What::Glass { kind: Kind::Drop { .. }, .. } => None,
        What::Wall { half, .. }
        | What::Mirror { half }
        | What::Coat { half }
        | What::Card { half }
        | What::Rough { half, .. }
        | What::Meter { half } => above(half),
        What::Glass { .. } => above(piece.half_box()[1]),
        _ => None,
    }
}

impl TableLab {
    /// How high the part of the table is that shows light.
    fn tall(&self) -> f64 {
        self.table.size().y - 2.0 * self.table.margin()
    }

    pub(super) fn wind_at(&self) -> V3 {
        let size = self.table.size();
        v3(size.x * WIND_AT[0], size.y * WIND_AT[1], 0.0)
    }

    pub(super) fn knob_at(&self, i: usize) -> Option<V3> {
        let piece = self.table.things().get(i)?;
        let turned = turn(knob(piece)?, piece.angle);
        // Kept in view, where it can be reached.
        let [low, high] = self.corners();
        let r = piece.at + turned;
        let out = r.x < low.x || r.y < low.y || r.x > high.x || r.y > high.y;
        Some(if out { piece.at - turned } else { r })
    }

    pub(super) fn place_of(&self, held: Held) -> Option<V3> {
        let things = self.table.things();
        let slits = |i: usize| match things.get(i)?.what {
            What::Wall { slits, .. } => Some(slits),
            _ => None,
        };
        match held {
            Held::Thing(i) => things.get(i).map(|p| p.at),
            Held::Knob(i) => self.knob_at(i),
            Held::Edge(i, k) => {
                let s = slits(i).filter(|s| k < s.count)?;
                Some(things[i].outwards(v3(0.0, s.middle(k) + s.width / 2.0, 0.0)))
            }
            Held::Slit(i, k) => {
                let s = slits(i)?;
                Some(things[i].outwards(v3(0.0, s.middle(k.min(s.count - 1)), 0.0)))
            }
            Held::Rim(i) => match things.get(i)?.what {
                What::Glass { kind: Kind::Lens { high, .. }, .. } => {
                    Some(things[i].outwards(v3(0.0, high, 0.0)))
                }
                _ => None,
            },
            Held::Dot(i) => self.dot(i),
            Held::Wind => Some(self.wind_at() + self.wind? * WIND_SCALE),
        }
    }

    /// What is at a place. Small parts count before what they are part of.
    fn under(&self, r: V3, reach: f64) -> Option<Held> {
        let near = |held: Held, far: f64| {
            let at = self.place_of(held)?;
            let off = (r - at).length();
            (off < far).then_some((off, held))
        };
        let mut parts = vec![near(Held::Wind, 2.0 * reach)];
        if let Some(i) = self.picked {
            parts.push(near(Held::Knob(i), 1.5 * reach));
        }
        for (i, p) in self.table.things().iter().enumerate() {
            match p.what {
                What::Wall { slits, .. } => {
                    let own = p.inwards(r);
                    if own.x.abs() > 2.0 * reach {
                        continue;
                    }
                    for k in 0..slits.count {
                        let (off, half) = ((own.y - slits.middle(k)).abs(), slits.width / 2.0);
                        // A slit so narrow that both edges are close is moved by
                        // its middle third.
                        parts.push(
                            ((off - half).abs() < 1.5 * reach)
                                .then_some(((off - half).abs(), Held::Edge(i, k))),
                        );
                        if slits.count > 1 {
                            parts.push((off < half + reach).then_some((off, Held::Slit(i, k))));
                        }
                    }
                }
                What::Glass { kind: Kind::Lens { high, .. }, .. } => {
                    let own = p.inwards(r);
                    let off = (own.y.abs() - high).abs();
                    parts.push(
                        (own.x.abs() < 2.0 * reach && off < 1.5 * reach).then_some((off, Held::Rim(i))),
                    );
                }
                What::Ring { .. } | What::Moving(_) => parts.push(near(Held::Dot(i), 2.5 * reach)),
                _ => {}
            }
        }
        let part = parts.into_iter().flatten().min_by(|a, b| a.0.total_cmp(&b.0));
        part.map(|p| p.1).or_else(|| self.thing_under(r, reach).map(Held::Thing))
    }

    fn thing_under(&self, r: V3, reach: f64) -> Option<usize> {
        let touches = |p: &Piece| {
            let own = p.inwards(r);
            let [w, h] = match p.what {
                What::Beam { half, .. } | What::Meter { half } => [0.2 * UM, half],
                What::Point { .. } => [0.2 * UM; 2],
                // Only its wall can be touched, not what is inside.
                What::Ring { .. } | What::Moving(_) => return false,
                What::Card { half } => [CARD, half],
                _ => p.half_box(),
            };
            own.x.abs() < w + reach && own.y.abs() < h + reach
        };
        // The smallest on top.
        let size = |p: &Piece| {
            let [w, h] = p.half_box();
            w * h
        };
        let all = self.table.things().iter().enumerate().filter(|(_, p)| touches(p));
        all.min_by(|a, b| size(a.1).total_cmp(&size(b.1))).map(|(i, _)| i)
    }

    pub(super) fn put(&mut self, slot: usize, at: V3) -> Edit {
        let [low, high] = self.corners();
        let inside = at.x > low.x && at.y > low.y && at.x < high.x && at.y < high.y;
        let (half, glass) = (1.5 * UM, GLASSES[0]);
        let clear = |kind| What::Glass { kind, frame: 0.0 };
        // In step with a laser that is there already.
        let laser = self.find(|w| match w {
            What::Beam { shine: Shine::One(wave), .. } | What::Ring { wave, .. } => Some(*wave),
            _ => None,
        });
        let wave = laser.map_or(0.6 * UM, |l| l.1);
        let what = match slot {
            0 => What::Beam { shine: Shine::One(wave), wide: 0.0, half },
            1 => What::Point { wave },
            2 => What::Wall { slits: Slits { count: 2, width: 0.6 * UM, apart: 1.6 * UM }, half: 2.5 * UM },
            3 => clear(Kind::Block { size: [1.0 * UM, 3.0 * UM], glass }),
            4 => What::Glass {
                kind: Kind::Lens { bends: [0.25 / UM, 0.25 / UM], high: 2.0 * UM, glass },
                frame: 0.5 * UM,
            },
            5 => clear(Kind::Prism { side: 3.0 * UM, glass }),
            6 => clear(Kind::Drop { radius: UM, glass }),
            7 => What::Rough { half: 2.0 * UM, deep: 1.6 * UM, seed: 1 },
            8 => What::Dust { half: [UM, UM], count: 20, radius: 0.05 * UM, seed: 1 },
            9 => What::Mirror { half },
            10 => What::Coat { half: 2.0 * UM },
            11 => What::Card { half },
            _ => What::Meter { half: 0.6 * UM },
        };
        let mut piece = Piece { what, at: self.snapped(at), angle: 0.0 };
        if slot == 10 {
            piece.angle = -TAU / 8.0;
        }
        if !inside || self.table.things().len() >= MOST || !self.table.takes(piece) {
            return Edit::None;
        }
        self.change(|things| things.push(piece));
        self.picked = Some(self.table.things().len() - 1);
        Edit::New
    }

    fn snapped(&self, r: V3) -> V3 {
        v3((r.x / CELL).round(), (r.y / CELL).round(), 0.0) * CELL
    }

    fn throw_away(&mut self, i: usize) {
        self.change(|things| things.remove(i));
        self.main.retain(|&m| m != i);
        self.main.iter_mut().filter(|m| **m > i).for_each(|m| *m -= 1);
        self.picked = None;
    }

    fn move_to(&mut self, held: Held, r: V3) {
        let tall = self.tall();
        match held {
            Held::Thing(i) => {
                let piece = self.table.things()[i];
                let mut to = self.snapped(r - self.grip);
                if endless(&piece) {
                    to.y = piece.at.y;
                }
                // The mirrors of two arms run on rails, square to their light.
                if matches!(piece.what, What::Mirror { .. }) && self.table.arms().is_some() {
                    if piece.angle == 0.0 { to.y = piece.at.y } else { to.x = piece.at.x }
                }
                if to != piece.at {
                    self.change(|things| things[i].at = to);
                }
            }
            Held::Knob(i) => {
                let piece = self.table.things()[i];
                let Some(own) = knob(&piece) else { return };
                let way = r - piece.at;
                // The knob may be on the other side, to stay in view.
                let turned = turn(own, piece.angle);
                let way = if way.dot(turned) < 0.0 && self.fresh { -way } else { way };
                let angle = atan2(way.y, way.x) - atan2(own.y, own.x);
                // It catches at every 15°.
                let step = TAU / 24.0;
                let near = (angle / step).round() * step;
                let angle = wrapped(if (angle - near).abs() < 0.05 { near } else { angle });
                self.change(|things| things[i].angle = angle);
            }
            Held::Edge(i, k) => {
                let y = self.table.things()[i].inwards(r).y;
                self.change(|things| {
                    if let What::Wall { slits, .. } = &mut things[i].what {
                        slits.width = 2.0 * (y - slits.middle(k)).abs();
                        fit(slits, tall);
                    }
                });
            }
            Held::Slit(i, k) => {
                let y = self.table.things()[i].inwards(r).y;
                self.change(|things| {
                    if let What::Wall { slits, .. } = &mut things[i].what {
                        // How many spacings this slit is from the middle.
                        let part = slits.middle(k) / slits.apart;
                        if part.abs() > 0.1 {
                            slits.apart = y / part;
                            fit(slits, tall);
                        }
                    }
                });
            }
            Held::Rim(i) => {
                let y = self.table.things()[i].inwards(r).y;
                self.change(|things| {
                    if let What::Glass { kind: Kind::Lens { high, .. }, .. } = &mut things[i].what {
                        *high = whole(y.abs(), UM, 3.0 * UM);
                    }
                });
            }
            Held::Dot(i) => self.move_dot(i, r),
            Held::Wind => {
                let wind = (r - self.wind_at()) / WIND_SCALE;
                let size = wind.length();
                let wind = if size > STRONGEST { wind * (STRONGEST / size) } else { wind };
                self.wind = Some(v3(wind.x, wind.y, 0.0));
            }
        }
    }

    pub(super) fn handle(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                self.held = self.under(touch.at, touch.reach);
                self.picked = match self.held {
                    Some(
                        Held::Thing(i) | Held::Knob(i) | Held::Edge(i, _) | Held::Slit(i, _) | Held::Rim(i),
                    ) => Some(i),
                    _ => None,
                };
                if let Some(Held::Thing(i)) = self.held {
                    self.grip = touch.at - self.table.things()[i].at;
                }
                self.fresh = true;
                self.held.map(|_| Edit::None)
            }
            Phase::Move => {
                self.move_to(self.held?, touch.at);
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => {
                let held = self.held.take()?;
                if let Held::Thing(i) = held {
                    let ([low, high], r) = (self.corners(), self.table.things()[i].at);
                    // Dragged off the table, it is gone.
                    let out = r.x < low.x || r.y < low.y || r.x > high.x || r.y > high.y;
                    if !self.fresh && out {
                        self.throw_away(i);
                        return Some(Edit::More);
                    }
                }
                Some(Edit::None)
            }
        }
    }

    // ---- the bar

    pub(super) fn all_controls(&mut self, ui: &mut Ui) -> Edit {
        self.view_controls(ui);
        if ui.ctx().content_rect().width() < 500.0 {
            ui.end_row();
        }
        let shown = self.picked.map_or_else(|| self.main.clone(), |i| vec![i]);
        let mut edit = Edit::None;
        for i in shown {
            let Some(&piece) = self.table.things().get(i) else { continue };
            let mut what = piece.what;
            let slid = self.piece_controls(ui, &mut what);
            if slid != Edit::None {
                self.change(|things| things[i].what = what);
                edit = slid;
            }
            if ui.ctx().content_rect().width() < 500.0 {
                ui.end_row();
            }
        }
        if let Some(i) = self.picked
            && button_in(ui, Icon::Bin, "Remove it", theme::INK, true).clicked()
        {
            self.throw_away(i);
            edit = Edit::New;
        }
        edit
    }

    /// How light is shown. This changes nothing on the table.
    fn view_controls(&mut self, ui: &mut Ui) {
        let mut ways = vec![
            (Icon::Frequency, "Crests and troughs", Shown::Waves),
            (Icon::Bulb, "How bright it is", Shown::Bright),
        ];
        if self.follows() {
            ways.push((Icon::Eye, "What an eye would see: the mean over time", Shown::Eye));
        }
        if self.table.printer().is_some() {
            let hint = "Strobe: dim light, and a flash each time a ring reaches the same place";
            ways.insert(0, (Icon::Strobe, hint, Shown::Strobe));
        }
        for (icon, hint, shown) in ways {
            if toggle(ui, icon, hint, self.shown == shown) {
                self.shown = shown;
            }
        }
        if self.find(|w| matches!(w, What::Glass { .. }).then_some(())).is_some()
            && toggle(ui, Icon::Along, "Rays through the same glass", self.rays.is_some())
        {
            self.rays = if self.rays.is_some() { None } else { Some(Rc::new(self.table.rays())) };
        }
        self.strobe_controls(ui);
    }

    fn piece_controls(&self, ui: &mut Ui, what: &mut What) -> Edit {
        let mut edit = Edit::None;
        let mut length = |ui: &mut Ui, icon, hint: &str, x: &mut f64, from: f64, to: f64| {
            let mut um = *x / UM;
            let slid = slide(ui, icon, hint, &mut um, from..=to, "µm");
            if slid != Edit::None {
                // Whole cells, so that it is where it is drawn.
                (*x, edit) = (whole(um * UM, from * UM, to * UM), slid);
            }
        };
        match what {
            What::Beam { shine, wide, .. } => {
                let lens =
                    self.find(|w| matches!(w, What::Glass { kind: Kind::Lens { .. }, .. }).then_some(()));
                edit = self.beam_controls(ui, shine, wide, if lens.is_some() { 1500.0 } else { 750.0 });
            }
            What::Point { wave } => edit = wave_control(ui, wave, 400.0, 750.0),
            What::Wall { slits, half } => {
                let tall = self.tall().min(2.0 * *half);
                let before = *slits;
                let widest = if slits.count > 1 { (0.8 * slits.apart / UM).min(4.0) } else { 6.0 };
                length(ui, Icon::SlitWidth, "Width of each slit", &mut slits.width, 0.4, widest);
                if ui.ctx().content_rect().width() < 500.0 {
                    ui.end_row();
                }
                if slits.count > 1 {
                    let most = (tall / UM / slits.count as f64).clamp(1.05, 4.0);
                    length(ui, Icon::SlitGap, "From slit to slit", &mut slits.apart, 1.0, most);
                }
                let slid =
                    count_control(ui, Icon::Slits, "Number of slits", &mut slits.count, 1, most_slits(tall));
                if slid != Edit::None {
                    edit = slid;
                }
                if *slits != before {
                    fit(slits, tall);
                }
            }
            What::Glass { kind, .. } => {
                match kind {
                    Kind::Lens { high, .. } => {
                        length(ui, Icon::Lens, "Half the height of the lens", high, 1.0, 3.0);
                    }
                    Kind::Block { size, .. } => {
                        length(ui, Icon::SlitGap, "How thick it is", &mut size[0], 0.1, 4.0);
                    }
                    Kind::Drop { radius, .. } => {
                        length(ui, Icon::Resize, "Its radius", radius, 0.2, 3.0);
                    }
                    Kind::Prism { side, .. } => length(ui, Icon::Resize, "Its side", side, 1.0, 5.0),
                    _ => {}
                }
                if let Kind::Lens { glass, .. }
                | Kind::Block { glass, .. }
                | Kind::Drop { glass, .. }
                | Kind::Prism { glass, .. } = kind
                {
                    ComboBox::from_id_salt("glass").selected_text(glass.name).show_ui(ui, |ui| {
                        for g in GLASSES {
                            let text = format!("{}, n = {:.2}", g.name, g.index(550e-9));
                            if ui.selectable_label(g == *glass, text).clicked() && g != *glass {
                                (*glass, edit) = (g, Edit::New);
                            }
                        }
                    });
                }
            }
            What::Mirror { half } | What::Coat { half } | What::Card { half } => {
                length(ui, Icon::Resize, "Half of its height", half, 0.5, 4.0);
            }
            What::Rough { deep, seed, .. } => {
                length(ui, Icon::Rough, "How rough it is", deep, 0.0, 2.2);
                if toggle(ui, Icon::Restart, "Another piece of glass", false) {
                    (*seed, edit) = (*seed + 1, Edit::New);
                }
            }
            What::Dust { count, radius, .. } => {
                let mut nm = 2.0 * *radius * 1e9;
                let slid = slide(ui, Icon::Resize, "Size of each bit", &mut nm, 60.0..=320.0, "nm");
                if slid != Edit::None {
                    (*radius, edit) = (nm / 2.0 * 1e-9, slid);
                }
                let slid = count_control(ui, Icon::Dust, "How many bits", count, 0, 100);
                if slid != Edit::None {
                    edit = slid;
                }
            }
            What::Meter { .. } => {}
            What::Ring { radius, count, width, wave } => {
                edit = super::round::controls(ui, *radius, count, width, wave);
            }
            What::Moving(printer) => {
                let hint = "How long the slits take, over what a round ring needs";
                edit = slide(ui, Icon::Slits, hint, &mut printer.slower, 0.5..=4.0, "× as long");
            }
        }
        edit
    }

    fn beam_controls(&self, ui: &mut Ui, shine: &mut Shine, wide: &mut f64, longest: f64) -> Edit {
        let mut edit = Edit::None;
        let wave = if let Shine::One(w) = *shine { w } else { 0.6 * UM };
        let mut kinds = vec![
            ("Laser", Shine::One(wave), 0.0),
            ("Wide lamp", Shine::One(wave), super::setups::LAMP),
            ("White light", Shine::White, 0.0),
        ];
        kinds.extend(GASES.iter().enumerate().map(|(i, g)| (g.name, Shine::Gas(i), 0.0)));
        let same = |k: &&(&str, Shine, f64)| k.1 == *shine && (k.2 > 0.0) == (*wide > 0.0);
        let now = kinds.iter().find(same).map_or("Laser", |k| k.0);
        // Swapping this lamp must leave room for the light of the others.
        let mine = if *wide > 0.0 { 7 } else { shine.tones().len() };
        let others = self.table.strands().len().saturating_sub(mine);
        ComboBox::from_id_salt("light").selected_text(now).show_ui(ui, |ui| {
            for (text, to, width) in kinds {
                let needs = if width > 0.0 { 7 } else { to.tones().len() };
                ui.add_enabled_ui(others + needs <= fs_optics::table::MOST_STRANDS, |ui| {
                    if ui.selectable_label(text == now, text).clicked() && text != now {
                        (*shine, *wide, edit) = (to, width, Edit::New);
                    }
                });
            }
        });
        if let Shine::One(wave) = shine {
            let slid = wave_control(ui, wave, 400.0, longest);
            if slid != Edit::None {
                edit = slid;
            }
            if *wide > 0.0 {
                let mut degrees = wide.to_degrees();
                let hint = "How wide the lamp looks from here";
                let slid = slide(ui, Icon::Angle, hint, &mut degrees, 1.0..=30.0, "°");
                if slid != Edit::None {
                    (*wide, edit) = (degrees.to_radians(), slid);
                }
            }
        }
        edit
    }
}

pub(super) fn wave_control(ui: &mut Ui, wave: &mut f64, from: f64, to: f64) -> Edit {
    let mut nm = *wave * 1e9;
    let hint = format!("Wavelength: {}", name(*wave));
    let slid = slide(ui, Icon::Wavelength, &hint, &mut nm, from..=to, "nm");
    if slid != Edit::None {
        *wave = nm.round() * 1e-9;
    }
    slid
}

pub(super) fn count_control(
    ui: &mut Ui,
    icon: Icon,
    hint: &str,
    count: &mut usize,
    from: usize,
    to: usize,
) -> Edit {
    crate::waves::room_for_slider(ui);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    icon.paint(ui.painter(), rect.shrink(2.5), theme::INK, theme::YELLOW);
    response.on_hover_text(hint);
    let mut value = *count as f64;
    let slid = slide_by(ui, &mut value, from as f64..=to.max(from + 1) as f64, "", 0);
    if slid == Edit::None || value.round() as usize == *count {
        return Edit::None;
    }
    *count = value.round() as usize;
    slid
}
