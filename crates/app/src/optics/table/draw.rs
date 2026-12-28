//! How the table looks: its light, what stands on it, and the pattern far away.

use super::hands::{WIND_SCALE, endless};
use super::{About, Shown, TableLab, UM, ring};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::optics::colour::{Quick, part_of_white, pure, shown};
use crate::optics::rays::draw_glass;
use crate::optics::{CHALK, FAINT, Paper, handle, letters, words};
use crate::theme;
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use fs_core::{V3, v3};
use fs_laws::spot;
use fs_optics::table::{CELL, PLATE, Piece, THIN, WHITE, What};
use fs_optics::{Kind, Slits, Thing};

const SILVER: Color32 = Color32::from_rgb(0xB9, 0xC7, 0xCE);

/// The upper half of the brightness makes room for what is brighter still, so
/// that crowded light keeps its pattern.
fn eased(x: f64) -> f64 {
    if x < 0.5 { x } else { 1.0 - 0.25 / x }
}

/// Bright light keeps its colour as it is eased.
fn toned(light: [f64; 3], gain: f64) -> [f64; 3] {
    let most = light.iter().copied().fold(1e-12, f64::max) * gain;
    let scale = gain * eased(most) / most;
    light.map(|x| (x * scale).max(0.0))
}

/// Each dot becomes the mean of those around it, as far as an eye can't tell
/// them apart.
fn soften(values: &mut [f64], [nx, ny]: [usize; 2]) {
    const REACH: usize = 18;
    let mut line = vec![];
    let mut along = |from: usize, step: usize, count: usize| {
        line.clear();
        line.push(0.0);
        for i in 0..count {
            line.push(line[i] + values[from + i * step]);
        }
        for i in 0..count {
            let (a, b) = (i.saturating_sub(REACH), (i + REACH + 1).min(count));
            values[from + i * step] = (line[b] - line[a]) / (b - a) as f64;
        }
    };
    for _ in 0..2 {
        (0..ny).for_each(|j| along(j * nx, 1, nx));
        (0..nx).for_each(|i| along(i, nx, ny));
    }
}

/// A colour in a ring, and words beside it. They stand on a plate, since the
/// light behind may be as white as they are.
fn gauge(painter: &Painter, at: Pos2, light: Color32, ink: Color32, text: &str) {
    let size = letters(painter);
    let plate = Vec2::new(18.0 + 7.0 * text.chars().count() as f32, 16.0) * size;
    let corner = at - Vec2::new(0.0, plate.y / 2.0);
    painter.rect_filled(Rect::from_min_size(corner, plate), 6.0, Color32::from_black_alpha(170));
    painter.circle(at, 11.0 * size, light, Stroke::new(2.0, ink));
    words(painter, at + Vec2::new(16.0, 0.0) * size, Align2::LEFT_CENTER, text, ink);
}

/// Where the colour at a meter is shown: beside a level one, under an upright one.
fn swatch(p: &Paper, piece: &Piece) -> Option<Pos2> {
    let What::Meter { half } = piece.what else { return None };
    let [a, b] = [-half, half].map(|y| piece.outwards(v3(0.0, y, 0.0)));
    let level = (a.y - b.y).abs() < (a.x - b.x).abs();
    let right = if a.x > b.x { a } else { b };
    let low = if a.y < b.y { a } else { b };
    Some(if level { p.at(right) + Vec2::new(16.0, 0.0) } else { p.at(low) + Vec2::new(-14.0, 16.0) })
}

impl TableLab {
    /// Colour of each strand, for brightness 1 of all of its lamp.
    fn tints(&self) -> Vec<[f64; 3]> {
        let strands = self.table.strands();
        let white = |wave: f64| WHITE.contains(&wave) && strands.len() >= WHITE.len();
        let one = |wave: f64| if white(wave) { part_of_white(wave, &WHITE) } else { pure(wave) };
        strands.iter().map(|s| one(s.wave())).collect()
    }

    /// Light at every cell, as amounts of red, green and blue.
    fn dots(&self) -> Vec<Color32> {
        let (strands, tints, quick) = (self.table.strands(), self.tints(), Quick::new());
        let [nx, ny] = self.table.cells();
        // Strands of one colour show as one.
        let mut groups: Vec<([f64; 3], f64, Vec<f64>)> = vec![];
        let mut add = |tint: [f64; 3], share: f64, values: &mut dyn Iterator<Item = f64>| match groups
            .iter_mut()
            .find(|g| g.0 == tint)
        {
            Some((_, all, sum)) => {
                *all += share;
                sum.iter_mut().zip(values).for_each(|(s, x)| *s += x);
            }
            None => groups.push((tint, share, values.collect())),
        };
        let waves = self.shown == Shown::Waves;
        for (s, &tint) in strands.iter().zip(&tints) {
            if waves {
                let size = s.share.sqrt();
                add(tint, s.share, &mut s.flat.electric().iter().map(|e| e * size));
            } else if matches!(self.shown, Shown::Bright | Shown::Strobe) {
                add(tint, s.share, &mut s.flat.brightness().into_iter().map(|b| b * s.share));
            }
        }
        let one = tints[0];
        // Row by row from the top.
        let paint = |dot: &dyn Fn(usize) -> Color32| -> Vec<Color32> {
            (0..ny).rev().flat_map(|j| (0..nx).map(move |i| j * nx + i)).map(dot).collect()
        };
        match self.shown {
            Shown::Waves => {
                // A lens and half a mirror crowd light together, and a ring more so.
                let crowded = self.find(|w| matches!(w, What::Glass { .. }).then_some(())).is_some();
                let bright = strands[0].flat.bright();
                let peak = self.expose(&bright).map_or(if crowded { 2.0 } else { 1.0 }, |x| 1.6 * x.sqrt());
                // Crests in the light's own colour, and troughs dim.
                let dark = [0.007, 0.010, 0.012];
                let level = |x: f64| 1.3 * x / (1.0 + x * x).sqrt();
                let single = groups.len() == 1;
                paint(&|c| {
                    let mut sum = dark;
                    for (tint, share, values) in &groups {
                        // Seen on its own, a colour with a small share is as clear.
                        let x = level(values[c] / share.sqrt() / peak);
                        for k in 0..3 {
                            let t = tint[k];
                            sum[k] += share
                                * if x > 0.0 {
                                    t * x
                                } else if single {
                                    (0.10 + 0.22 * t) * -x
                                } else {
                                    0.0
                                };
                        }
                    }
                    quick.shown(sum)
                })
            }
            Shown::Eye => {
                let (sum, count) = &*self.seen;
                if sum.is_empty() {
                    return paint(&|_| quick.shown([0.0; 3]));
                }
                let count = f64::from(*count);
                let gain = self.expose(&|c| sum[c] / count).map_or(0.75, |x| 0.5 / x);
                paint(&|c| quick.shown(toned(one.map(|t| t * sum[c] / count), gain)))
            }
            Shown::Strobe => {
                let left = self.strobe.left();
                let (flash, now) = (&self.strobe.flash.0, &groups[0].2);
                paint(&|c| {
                    let then = flash.get(c).copied().unwrap_or(0.0);
                    let both = (1.0 - left) * ring::DIM * now[c] + left * then;
                    quick.shown(one.map(|t| t * 0.75 * both))
                })
            }
            Shown::Bright => {
                // Seen from afar, spots of colour between the bits melt together.
                if self.about == About::Sky {
                    groups.iter_mut().for_each(|g| soften(&mut g.2, [nx, ny]));
                }
                let gain = 0.75 * self.gain;
                let gain = self.expose(&|c| groups[0].2[c]).map_or(gain, |x| 0.5 / x);
                paint(&|c| {
                    let mut sum = [0.0; 3];
                    for (tint, _, values) in &groups {
                        (0..3).for_each(|k| sum[k] += tint[k] * values[c]);
                    }
                    quick.shown(toned(sum.map(|x| x.max(0.0)), gain))
                })
            }
        }
    }

    // ---- far away

    /// Where the strip stands that shows the pattern far away. Each bright place
    /// on it is in the direction in which the light goes.
    fn strip(&self) -> (f64, f64) {
        (self.table.size().x - 0.55 * UM, self.table.size().y / 2.0 - 0.37 * UM)
    }

    /// The last thing that light passes, from which directions are drawn.
    fn sender(&self) -> Option<V3> {
        let solid = |p: &&Piece| p.half_box()[1] > 0.0;
        let last = self.table.things().iter().filter(solid).max_by(|a, b| a.at.x.total_cmp(&b.at.x))?;
        Some(v3(last.at.x, self.table.size().y / 2.0, 0.0))
    }

    fn draw_far(&self, p: &Paper, painter: &Painter) {
        const DOTS: u32 = 220;
        let ((strip, tall), Some(from)) = (self.strip(), self.sender()) else { return };
        let (strands, tints) = (self.table.strands(), self.tints());
        let all: Vec<_> = strands.iter().map(|s| (s.share, s.far())).collect();
        let away = strip - from.x;
        let sin_at = |y: f64| y / (y * y + away * away).sqrt();
        let height = |i: u32| tall * (2.0 * f64::from(i) / f64::from(DOTS) - 1.0);
        let parts = |sin: f64| -> Vec<f64> { all.iter().map(|(share, far)| share * far(sin)).collect() };
        let rows: Vec<Vec<f64>> = (0..=DOTS).map(|i| parts(sin_at(height(i)))).collect();
        let total = |row: &Vec<f64>| row.iter().sum::<f64>();
        let most = rows.iter().map(total).fold(f64::MIN_POSITIVE, f64::max);
        let several = strands.iter().any(|s| s.wave() != strands[0].wave());
        // Colours to the side are fainter than the middle, where all of them meet.
        let gain = if several { 2.5 } else { 1.0 };
        let mut mesh = Mesh::default();
        let mut line = vec![];
        for (i, row) in (0..=DOTS).zip(&rows) {
            let mut light = [0.0; 3];
            for (part, tint) in row.iter().zip(&tints) {
                (0..3).for_each(|k| light[k] += part / most * tint[k]);
            }
            let light = light.map(|x| x.max(0.0));
            let ink = if several { shown(toned(light, gain), 1.0) } else { shown(light, 1.0) };
            for x in [0.0, 0.6] {
                mesh.colored_vertex(p.at(v3(strip + x * UM, from.y + height(i), 0.0)), ink);
            }
            let part = (gain * total(row) / most).min(1.0);
            line.push(p.at(v3(strip + (0.8 + 1.7 * part) * UM, from.y + height(i), 0.0)));
            if i > 0 {
                let k = 2 * i;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        let ink = if several { CHALK } else { shown(tints[0], 0.8) };
        painter.line(line, Stroke::new(1.8, ink));
        let corner = |x: f64, y: f64| p.at(v3(strip + x * UM, from.y + y, 0.0));
        let frame = Rect::from_two_pos(corner(0.0, tall), corner(2.5, -tall));
        crate::plots::reading(painter, "far away", frame, ink, |q| {
            let y = tall * (1.0 - 2.0 * f64::from((q.y - frame.top()) / frame.height()));
            let part = parts(sin_at(y)).iter().sum::<f64>() / most;
            let angle = fs_core::math::atan2(y, away).to_degrees();
            let words =
                [format!("{:.0} % of the brightest", 100.0 * part), format!("at {:.1}°", angle.abs())];
            Some((corner(0.8 + 1.7 * (gain * part).min(1.0), y), words))
        });
        let top = p.at(v3(strip + 0.3 * UM, from.y + tall, 0.0));
        words(painter, top - Vec2::new(0.0, 4.0), Align2::CENTER_BOTTOM, "Far away", CHALK);
        // The formula speaks of slits that nothing else stands behind.
        let last = |s: &(usize, Slits)| self.table.things()[s.0].at.x == from.x;
        let Some((_, slits)) = self.slits().filter(last) else { return };
        let mark = |sin: f64, text: String, ink: Color32| {
            let y = away * sin / (1.0 - sin * sin).sqrt();
            if sin.abs() < 0.99 && y.abs() < tall {
                let at = p.at(v3(strip - 0.1 * UM, from.y + y, 0.0));
                painter.line_segment([at - Vec2::new(8.0, 0.0), at], Stroke::new(2.0, ink));
                words(painter, at - Vec2::new(11.0, 0.0), Align2::RIGHT_CENTER, text, ink);
            }
        };
        if several {
            // The first bright place of each colour, by its wavelength.
            if slits.count > 1 {
                for (s, tint) in strands.iter().zip(&tints) {
                    let ink = shown(tint.map(|x| 0.25 + 0.75 * x.clamp(0.0, 1.0)), 1.0);
                    mark(s.wave() / slits.apart, format!("{:.0} nm", s.wave() * 1e9), ink);
                }
            }
            return;
        }
        // Where the formula puts the bright places of many slits, or the dark
        // ones of a single slit.
        let one = slits.count == 1;
        let unit = strands[0].wave() / if one { slits.width } else { slits.apart };
        for m in -9..=9 {
            if !(one && m == 0) {
                let ink = if one { FAINT } else { theme::YELLOW };
                mark(f64::from(m) * unit, format!("{m}").replace('-', "−"), ink);
            }
        }
    }

    // ---- things

    fn draw_piece(&self, p: &Paper, painter: &Painter, i: usize) {
        let (piece, picked) = (&self.table.things()[i], self.picked == Some(i));
        let place = |x: f64, y: f64| p.at(piece.outwards(v3(x, y, 0.0)));
        let ink = |usual: Color32| if picked { theme::YELLOW } else { usual };
        // An upright strip of it, as thick as it is on the grid.
        let strip = |x: f64, from: f64, to: f64, thick: f64, colour: Color32| {
            if to > from {
                let wide = (thick * p.camera.scale) as f32 + 2.0;
                painter.line_segment([place(x, from), place(x, to)], Stroke::new(wide, colour));
            }
        };
        match piece.what {
            What::Beam { half, .. } => {
                let ends = [place(0.0, -half), place(0.0, half)];
                if endless(piece) {
                    let colour = if picked { theme::YELLOW } else { CHALK.gamma_multiply(0.6) };
                    painter.line_segment(ends, Stroke::new(if picked { 3.0 } else { 2.0 }, colour));
                } else {
                    let mut tint = [0.0; 3];
                    for (s, t) in self.table.strands().iter().zip(self.tints()) {
                        (0..3).for_each(|k| tint[k] += s.share * t[k]);
                    }
                    painter.line_segment(ends, Stroke::new(9.0, ink(CHALK)));
                    let inner = [place(0.0, -0.97 * half), place(0.0, 0.97 * half)];
                    painter.line_segment(inner, Stroke::new(5.0, shown(tint, 1.0)));
                }
            }
            What::Point { wave } => {
                painter.circle(p.at(piece.at), 7.0, shown(pure(wave), 1.0), Stroke::new(2.0, ink(CHALK)));
            }
            What::Wall { slits, half } => {
                let mut from = -half;
                for k in 0..slits.count {
                    strip(0.0, from, slits.middle(k) - slits.width / 2.0, 2.0 * THIN, ink(CHALK));
                    from = slits.middle(k) + slits.width / 2.0;
                }
                strip(0.0, from, half, 2.0 * THIN, ink(CHALK));
            }
            What::Glass { kind, frame } => {
                let thing = Thing { kind, at: piece.at, angle: piece.angle };
                draw_glass(p, painter, &thing, picked);
                if let (Kind::Lens { high, .. }, true) = (kind, frame > 0.0) {
                    strip(0.0, -high - frame, -high, 2.0 * THIN, ink(CHALK));
                    strip(0.0, high, high + frame, 2.0 * THIN, ink(CHALK));
                }
            }
            What::Mirror { half } => {
                strip(THIN, -half, half, 2.0 * THIN, FAINT);
                painter.line_segment([place(0.0, -half), place(0.0, half)], Stroke::new(2.6, ink(SILVER)));
            }
            What::Coat { half } => {
                let line = [place(0.0, -half), place(0.0, half)];
                painter.line_segment(line, Stroke::new(5.0, ink(SILVER).gamma_multiply(0.45)));
                painter.line_segment(line, Stroke::new(1.4, ink(SILVER)));
            }
            What::Card { half } => {
                strip(0.0, -half, half, 0.5 * UM, ink(FAINT));
                strip(0.0, -half, half, 0.4 * UM, Color32::BLACK);
            }
            What::Rough { .. } => {
                let fill = Color32::from_rgba_unmultiplied(0x9C, 0xC8, 0xC4, 70);
                let face = piece.face();
                let mut mesh = Mesh::default();
                for (k, r) in (0u32..).zip(&face) {
                    mesh.colored_vertex(place(-PLATE / 2.0, r.y), fill);
                    mesh.colored_vertex(place(r.x, r.y), fill);
                    if k > 0 {
                        mesh.add_triangle(2 * k - 2, 2 * k - 1, 2 * k);
                        mesh.add_triangle(2 * k - 1, 2 * k, 2 * k + 1);
                    }
                }
                painter.add(Shape::mesh(mesh));
                let line = Stroke::new(if picked { 2.4 } else { 1.4 }, ink(CHALK));
                painter.line(face.iter().map(|r| place(r.x, r.y)).collect(), line);
                let [low, high] = [face[0].y, face[face.len() - 1].y];
                painter.line_segment([place(-PLATE / 2.0, low), place(-PLATE / 2.0, high)], line);
            }
            What::Dust { radius, .. } => {
                let size = ((radius * p.camera.scale) as f32).max(1.6);
                for b in piece.bits() {
                    painter.circle_filled(place(b.x, b.y), size, ink(CHALK).gamma_multiply(0.85));
                }
            }
            What::Meter { half } => {
                let line = [place(0.0, -half), place(0.0, half)];
                painter.line_segment(line, Stroke::new(2.4, ink(Color32::WHITE)));
            }
            What::Ring { .. } | What::Moving(_) => {}
        }
        if let Some(knob) = self.knob_at(i).filter(|_| picked) {
            let knob = p.at(knob);
            painter.circle(knob, 11.0, theme::CARD, Stroke::new(1.4, theme::INK));
            let icon = Rect::from_center_size(knob, Vec2::splat(15.0));
            Icon::Turn.paint(painter, icon, theme::INK, theme::INK);
        }
    }

    /// The colour that an eye sees at a meter, and how bright it is.
    fn draw_meter(&self, p: &Paper, painter: &Painter, piece: &Piece) {
        if !matches!(piece.what, What::Meter { .. }) {
            return;
        }
        let (mut light, mut all) = ([0.0; 3], 0.0);
        let parts = self.table.meter(piece);
        for ((b, s), tint) in parts.iter().zip(self.table.strands()).zip(self.tints()) {
            all += s.share * b;
            (0..3).for_each(|k| light[k] += s.share * b * tint[k]);
        }
        // An eye gets used to faint light, but not altogether.
        let gain = if self.about == About::Sky { 0.95 / all.max(0.01) } else { 1.0 };
        let light = light.map(|x| (x * gain).max(0.0));
        let text = if all < 0.1 { format!("{:.1} %", 100.0 * all) } else { format!("{:.0} %", 100.0 * all) };
        let Some(at) = swatch(p, piece) else { return };
        gauge(painter, at, shown(light, 1.0), Color32::WHITE, &text);
    }

    fn draw_focus(&self, p: &Paper, painter: &Painter) {
        if !self.table.settled() {
            return;
        }
        let Some(at) = self.table.focus() else { return };
        let Some(wide) = spot(&self.table.strands()[0].flat, 1) else { return };
        for side in [-0.5, 0.5] {
            let at = p.at(at + v3(0.0, side * wide, 0.0));
            let ends = [at - Vec2::new(6.0, 0.0), at + Vec2::new(6.0, 0.0)];
            painter.line_segment(ends, Stroke::new(2.0, Color32::WHITE));
        }
        let below = p.at(at - v3(0.0, wide / 2.0, 0.0)) + Vec2::new(0.0, 8.0);
        words(painter, below, Align2::CENTER_TOP, format!("{:.2} µm", wide / UM), Color32::WHITE);
    }

    /// An arrow for the wind of an ether, and what it would do.
    fn draw_wind(&self, p: &Paper, painter: &Painter) {
        let (Some(wind), Some(says)) = (self.wind, self.with_wind()) else { return };
        let from = self.wind_at();
        let [a, b] = [p.at(from), p.at(from + wind * WIND_SCALE)];
        let ink = Color32::from_rgb(0x8F, 0xC7, 0xF2);
        painter.circle_stroke(a, (0.3 * WIND_SCALE * p.camera.scale) as f32, Stroke::new(1.0, FAINT));
        painter.arrow(a, b - a, Stroke::new(4.0, ink));
        handle(painter, b);
        let text = format!("Ether wind: {:.0} % of light's speed", 100.0 * wind.length());
        let below = p.at(from - v3(0.0, 0.3 * WIND_SCALE, 0.0)) + Vec2::new(0.0, 4.0);
        words(painter, below, Align2::CENTER_TOP, text, ink);
        // Beside what the meter shows, what it would show in an ether.
        let Some(at) = self.table.things().iter().find_map(|m| swatch(p, m)) else { return };
        let at = at - Vec2::new(0.0, 27.0) * letters(painter);
        gauge(painter, at, shown(self.tints()[0], says), ink, &format!("ether: {:.0} %", 100.0 * says));
    }

    pub(super) fn draw_all(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        self.strobe.watch(painter.ctx().input(|i| i.time));
        let [low, high] = self.corners();
        let size = self.table.size();
        let edge = v3(0.4, 0.0, 0.0) * UM;
        let room = if self.far {
            let (strip, tall) = self.strip();
            let half = tall + 0.6 * UM;
            p.night(
                v3(low.x, size.y / 2.0 - half, 0.0) - edge,
                v3(strip + 2.8 * UM, size.y / 2.0 + half, 0.0),
            )
        } else {
            p.night(low - v3(0.0, 0.7, 0.0) * UM, high + v3(0.0, 0.7, 0.0) * UM)
        };
        let inside = p.within(Rect::from_two_pos(p.at(low), p.at(high)));
        let whole = p.within(room);
        let dots = self.dots();
        let half = v3(0.5, 0.5, 0.0) * CELL;
        let all = Rect::from_two_pos(p.at(-half), p.at(size + half));
        self.picture.show(&inside, all, self.table.cells(), dots);
        if let Some(rays) = &self.rays {
            let stroke = Stroke::new(1.2, theme::YELLOW.gamma_multiply(0.75));
            for r in rays.rays.iter().filter(|r| r.depth <= 2 && r.total() > 0.02) {
                inside.line_segment([p.at(r.from), p.at(r.to)], stroke);
            }
        }
        for i in 0..self.table.things().len() {
            self.draw_piece(&p, &inside, i);
        }
        self.draw_ring_wall(&p, &inside, &whole);
        self.draw_round(&p, &inside, &whole);
        for piece in self.table.things() {
            self.draw_meter(&p, &inside, piece);
        }
        if self.about == About::Spot {
            self.draw_focus(&p, &inside);
        }
        self.draw_wind(&p, &inside);
        if self.far {
            self.draw_far(&p, &whole);
        }
        if self.about == About::Ring {
            let title = self.round_title().map_or_else(|| self.ring_title(), Into::into);
            let at = p.at(v3(high.x - 0.2 * UM, high.y + 0.35 * UM, 0.0));
            words(&whole, at, Align2::RIGHT_CENTER, title, CHALK);
            // How long this wall is open is written where the scale would be.
            return;
        }
        // A thousandth of a millimetre, to compare with.
        let foot = if self.far { size.y / 2.0 - self.strip().1 - 0.25 * UM } else { low.y - 0.35 * UM };
        let from = v3(low.x + 0.2 * UM, foot, 0.0);
        let ends = [p.at(from), p.at(from + v3(UM, 0.0, 0.0))];
        whole.line_segment(ends, Stroke::new(2.0, FAINT));
        let beside = ends[1] + Vec2::new(6.0, 0.0);
        words(&whole, beside, Align2::LEFT_CENTER, "1 µm, a thousandth of a millimetre", FAINT);
    }
}
