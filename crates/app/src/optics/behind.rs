//! Light as waves, on a grid: behind slits, and behind a lens.

use super::colour::{name, pure, shown};
use super::{CHALK, FAINT, Paper, Slide, boxed, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Color32, Mesh, Painter, Rect, Sense, Shape, Stroke, Ui, Vec2};
use fs_core::{V3, v3};
use fs_fields::flat::{Filling, Flat, Glow};
use fs_laws::{Verdict, check_flat, check_focus, check_slits, far_behind, spot};
use fs_optics::{AIR, Bench, Colour, Fans, GLASSES, Kind, Polar, Slits, Thing, Trace};
use std::rc::Rc;

const UM: f64 = 1e-6;
const CELL: f64 = 0.05 * UM;
const CELLS: [usize; 2] = [360, 240];
const LAYER: usize = 30;
const LAMP: f64 = 1.9 * UM;
const WALL: f64 = 4.0 * UM;
const LENS: f64 = 4.2 * UM;
/// The screen is drawn here. Its pattern is that of one very far away, so each
/// bright place is in the direction in which the light goes.
const SCREEN: f64 = 17.4 * UM;
const TALL: f64 = 5.6 * UM;
/// The scene opens this many steps after the lamp was lit, when the first waves
/// are behind the wall.
const LEAD: u64 = 300;
/// Light has crossed the grid and died out after this many metres of its way.
const SETTLES: f64 = 26.0 * UM;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Behind {
    Slits(Slits),
    /// Half of its height.
    Lens(f64),
}

#[derive(Clone)]
pub struct Behold {
    flat: Rc<Flat>,
    behind: Behind,
    text: &'static str,
    /// Rays through the lens, and where they meet, from the lens.
    rays: Rc<Trace>,
    meet: f64,
    show_rays: bool,
    picture: Slide,
    held: Option<Held>,
    fresh: bool,
}

/// What of the wall can be dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The edge of a slit or of the lens. It moves with its mirror image.
    Edge(usize),
    /// The middle of a slit.
    Middle(usize),
}

pub fn one_slit() -> Box<dyn Lab> {
    let slits = Slits { count: 1, width: 2.4 * UM, apart: 2.4 * UM };
    boxed(Behold::new(
        "A gap a few waves wide. Drag its edges: the narrower the gap, the wider the light spreads behind it.",
        Behind::Slits(slits),
    ))
}

pub fn two_slits() -> Box<dyn Lab> {
    let slits = Slits { count: 2, width: 0.8 * UM, apart: 2.4 * UM };
    boxed(Behold::new(
        "Light goes through two narrow slits. Behind them the waves cross: in some directions they add up, \
         in others they cancel. The strip on the right shows what a screen far away would. Drag the slits.",
        Behind::Slits(slits),
    ))
}

pub fn lens_waves() -> Box<dyn Lab> {
    boxed(Behold::new(
        "Rays meet in a point, but light is a wave, and makes a spot. The spot shrinks when the waves are \
         shorter, or the lens is larger.",
        Behind::Lens(3.0 * UM),
    ))
}

impl Behold {
    fn new(text: &'static str, behind: Behind) -> Self {
        let glow = Glow { at: LAMP, wave: 0.6 * UM, peak: 1.0 };
        let mut lab = Self {
            flat: Rc::new(Flat::new(CELLS, CELL, LAYER, glow)),
            behind,
            text,
            rays: Rc::default(),
            meet: 0.0,
            show_rays: true,
            picture: Slide::default(),
            held: None,
            fresh: false,
        };
        lab.build();
        Rc::make_mut(&mut lab.flat).run(LEAD);
        lab
    }

    fn wave(&self) -> f64 {
        self.flat.glow.wave
    }

    /// Put the wall and what is in it on the grid. The light goes on.
    fn build(&mut self) {
        let wave = self.wave();
        let flat = Rc::make_mut(&mut self.flat);
        let middle = flat.size().y / 2.0;
        flat.forget();
        match self.behind {
            Behind::Slits(slits) => {
                flat.fill(|r| {
                    let solid = (r.x - WALL).abs() < 0.1 * UM && !slits.open(r.y - middle);
                    if solid { Filling::Metal } else { Filling::Clear(1.0) }
                });
                flat.watch(WALL + 0.3 * UM);
            }
            Behind::Lens(high) => {
                let kind = Kind::Lens { bends: [0.19 / UM, 0.0], high, glass: GLASSES[0] };
                let lens = Thing::new(kind, LENS, middle);
                let fan = Fans::Level { width: 1.9 * high, count: 11 };
                let lamp = Kind::Lamp { colour: Colour::One(wave), polar: Polar::Across, fan };
                let bench = Bench::new(1e-5, vec![Thing::new(lamp, LAMP, middle), lens]);
                flat.fill(|r| {
                    let solid = (r.x - LENS).abs() < 0.1 * UM && (r.y - middle).abs() > high;
                    // Only the lens has faces here, so look no further.
                    let far = (r.x - LENS).abs() > 1.6 * UM;
                    match (solid, far) {
                        (true, _) => Filling::Metal,
                        (_, true) => Filling::Clear(1.0),
                        _ => Filling::Clear(bench.index_at(r, wave) / AIR),
                    }
                });
                self.rays = Rc::new(bench.trace());
                self.meet = self.narrowest(middle);
                Rc::make_mut(&mut self.flat).watch(LENS + self.meet);
            }
        }
    }

    /// Rays that have gone through the lens.
    fn through(&self) -> impl Iterator<Item = &fs_optics::Ray> {
        self.rays.rays.iter().filter(|r| r.leaves && r.depth == 2 && r.way.x > 0.0 && r.from.x > LENS)
    }

    /// Where the rays are closest together, from the lens.
    fn narrowest(&self, middle: f64) -> f64 {
        // The least sum of squares of y = a + bx over the rays.
        let (mut ab, mut bb) = (0.0, 0.0);
        for r in self.through() {
            let b = r.way.y / r.way.x;
            let a = r.from.y - middle - b * (r.from.x - LENS);
            (ab, bb) = (ab + a * b, bb + b * b);
        }
        let last = CELLS[0] as f64 * CELL - LAYER as f64 * CELL - LENS;
        (-ab / bb).clamp(2.0 * UM, last)
    }

    fn settled(&self) -> bool {
        self.flat.undisturbed() * self.flat.nature().c > SETTLES
    }

    /// Without the layer that soaks up light.
    fn corners(&self) -> [V3; 2] {
        let (size, m) = (self.flat.size(), self.flat.margin());
        let middle = v3(size.x / 2.0, size.y / 2.0, 0.0);
        let half = v3(size.x / 2.0 - m, size.y / 2.0 - m, 0.0);
        [middle - half, middle + half]
    }

    // ---- drawing

    fn draw_waves(&mut self, p: &Paper, painter: &Painter) {
        let [nx, ny] = CELLS;
        let light = pure(self.wave());
        // Crests in the light's own colour, and troughs dim.
        let table: Vec<Color32> = (0..=128)
            .map(|i| {
                let x = f64::from(i) / 64.0 - 1.0;
                let mix = light.map(|c| if x > 0.0 { c * x } else { (0.10 + 0.22 * c) * -x });
                let dark = [0.007, 0.010, 0.012];
                shown([0, 1, 2].map(|k| mix[k] + dark[k]), 1.0)
            })
            .collect();
        let e = self.flat.electric();
        let peak = self.flat.glow.peak * if matches!(self.behind, Behind::Lens(_)) { 2.0 } else { 1.0 };
        let dot = |c: usize| {
            let x = e[c] / peak;
            let level = x * 1.3 / (1.0 + x * x).sqrt();
            table[(64.0 + 64.0 * level).clamp(0.0, 128.0) as usize]
        };
        let dots = (0..ny).rev().flat_map(|j| (0..nx).map(move |i| j * nx + i)).map(dot).collect();
        let half = v3(0.5, 0.5, 0.0) * CELL;
        let all = Rect::from_two_pos(p.at(-half), p.at(self.flat.size() + half));
        self.picture.show(painter, all, [nx, ny], dots);
    }

    fn draw_screen(&self, p: &Paper, painter: &Painter, slits: &Slits, middle: f64) {
        const DOTS: u32 = 220;
        let far = far_behind(&self.flat, 0);
        let away = SCREEN - WALL;
        let sin_at = |y: f64| y / (y * y + away * away).sqrt();
        let height = |i: u32| TALL * (2.0 * f64::from(i) / f64::from(DOTS) - 1.0);
        let bright: Vec<f64> = (0..=DOTS).map(|i| far(sin_at(height(i)))).collect();
        let most = bright.iter().copied().fold(f64::MIN_POSITIVE, f64::max);
        let light = pure(self.wave());
        let mut mesh = Mesh::default();
        let mut line = vec![];
        for i in 0..=DOTS {
            let part = bright[i as usize] / most;
            for x in [SCREEN, SCREEN + 0.6 * UM] {
                mesh.colored_vertex(p.at(v3(x, middle + height(i), 0.0)), shown(light, part));
            }
            line.push(p.at(v3(SCREEN + (0.8 + 1.7 * part) * UM, middle + height(i), 0.0)));
            if i > 0 {
                let k = 2 * i;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.line(line, Stroke::new(1.8, shown(light, 0.8)));
        let corner = |x: f64, y: f64| p.at(v3(SCREEN + x * UM, middle + y, 0.0));
        let frame = Rect::from_two_pos(corner(0.0, TALL), corner(2.5, -TALL));
        crate::plots::reading(painter, "far away", frame, shown(light, 0.9), |q| {
            let y = TALL * (1.0 - 2.0 * f64::from((q.y - frame.top()) / frame.height()));
            let (part, angle) = (far(sin_at(y)) / most, fs_core::math::atan2(y, away).to_degrees());
            let words =
                [format!("{:.0} % of the brightest", 100.0 * part), format!("at {:.1}°", angle.abs())];
            Some((corner(0.8 + 1.7 * part, y), words))
        });
        let top = p.at(v3(SCREEN + 0.3 * UM, middle + TALL, 0.0));
        words(painter, top - Vec2::new(0.0, 4.0), Align2::CENTER_BOTTOM, "Far away", CHALK);
        // Where the formula puts the bright places of many slits, or the dark
        // ones of a single slit.
        let one = slits.count == 1;
        let unit = self.wave() / if one { slits.width } else { slits.apart };
        for m in -9..=9 {
            let sin = f64::from(m) * unit;
            if sin.abs() >= 0.99 || one && m == 0 {
                continue;
            }
            let y = away * sin / (1.0 - sin * sin).sqrt();
            if y.abs() > TALL {
                continue;
            }
            let at = p.at(v3(SCREEN - 0.1 * UM, middle + y, 0.0));
            let ink = if one { FAINT } else { theme::YELLOW };
            painter.line_segment([at - Vec2::new(8.0, 0.0), at], Stroke::new(2.0, ink));
            let text = format!("{m}").replace('-', "−");
            words(painter, at - Vec2::new(11.0, 0.0), Align2::RIGHT_CENTER, text, ink);
        }
    }

    fn draw_lens(&self, p: &Paper, painter: &Painter, high: f64, middle: f64) {
        let kind = Kind::Lens { bends: [0.19 / UM, 0.0], high, glass: GLASSES[0] };
        let lens = Thing::new(kind, LENS, middle);
        for e in kind.edges() {
            let points = e.points(24).into_iter().map(|r| p.at(lens.outwards(r))).collect();
            painter.line(points, Stroke::new(1.5, CHALK));
        }
        if self.show_rays {
            let stroke = Stroke::new(1.2, theme::YELLOW.gamma_multiply(0.75));
            for r in self.rays.rays.iter().filter(|r| r.way.x > 0.0 && r.depth <= 2) {
                painter.line_segment([p.at(r.from), p.at(r.to)], stroke);
            }
        }
        if self.settled()
            && let Some(wide) = spot(&self.flat, 0)
        {
            let (x, half) = (LENS + self.meet, wide / 2.0);
            let ink = Stroke::new(2.0, Color32::WHITE);
            for side in [-1.0, 1.0] {
                let at = p.at(v3(x, middle + side * half, 0.0));
                painter.line_segment([at - Vec2::new(6.0, 0.0), at + Vec2::new(6.0, 0.0)], ink);
            }
            let text = format!("{:.2} µm", wide / UM);
            let at = p.at(v3(x, middle - half, 0.0)) + Vec2::new(0.0, 8.0);
            words(painter, at, Align2::CENTER_TOP, text, Color32::WHITE);
        }
    }
}

impl Lab for Behold {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            let count = match s.as_str() {
                "one slit" => 1,
                "two slits" => 2,
                _ => continue,
            };
            if let Behind::Slits(slits) = &mut self.behind
                && slits.count != count
            {
                slits.count = count;
                self.build();
            }
        }
    }

    fn about(&self) -> &str {
        self.text
    }

    fn step(&mut self) {
        Rc::make_mut(&mut self.flat).step();
    }

    fn step_size(&self) -> f64 {
        self.flat.step_size()
    }

    fn step_number(&self) -> u64 {
        self.flat.step_number() - LEAD
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        let mut all = vec![];
        // The laws are about light that has settled.
        if self.settled() {
            match self.behind {
                Behind::Slits(s) => all.extend(check_slits(&s, self.wave(), None, far_behind(&self.flat, 0))),
                Behind::Lens(high) => all.extend(check_focus(&self.flat, 0, 2.0 * high, self.meet)),
            }
        }
        all.extend(check_flat(&self.flat));
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let energy = ("Energy in the fields", self.flat.energy(), "J/m");
        match self.behind {
            Behind::Slits(s) => {
                let middle = self.flat.size().y / 2.0;
                let through = self.flat.swing(0);
                let light = |y: f64| {
                    let [a, b] = through[((middle + y) / CELL).round() as usize];
                    (a * a + b * b).sqrt() / self.flat.glow.peak
                };
                vec![("Size of the waves behind the first slit", light(s.middle(0)), "of 1"), energy]
            }
            Behind::Lens(_) => {
                let wide = if self.settled() { spot(&self.flat, 0) } else { None };
                vec![("Width of the spot", wide.unwrap_or(f64::NAN) / UM, "µm"), energy]
            }
        }
    }

    fn view(&self) -> (V3, f64) {
        let size = self.flat.size();
        (v3(size.x / 2.0 + 1.1 * UM, size.y / 2.0 - 0.2 * UM, 0.0), 13.6 * UM)
    }

    fn speed(&self) -> f64 {
        1.5e-14
    }

    fn observer(&self) -> &str {
        "Wall"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let middle = self.flat.size().y / 2.0;
        let (x, y, words) = match self.behind {
            Behind::Lens(high) => (LENS, high, "Drag the rim. A smaller lens makes a wider spot."),
            Behind::Slits(s) if s.count > 1 => {
                (WALL, s.middle(s.count - 1), "Drag this slit. What do the stripes do?")
            }
            Behind::Slits(s) => (WALL, s.width / 2.0, "Drag this edge to make the gap narrower."),
        };
        Some((camera.to_screen(v3(x, middle + y, 0.0)), words))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let middle = self.flat.size().y / 2.0;
        let [low, high] = self.corners();
        let edge = v3(0.4, 0.0, 0.0) * UM;
        let right = v3(SCREEN + 2.8 * UM, middle + TALL + 0.6 * UM, 0.0);
        let room = p.night(v3(low.x, middle - TALL - 0.6 * UM, 0.0) - edge, right);
        let inside = p.within(Rect::from_two_pos(p.at(low), p.at(high)));
        self.draw_waves(&p, &inside);
        let whole = p.within(room);
        // The lamp, a row of small antennas.
        let lamp = |y: f64| p.at(v3(LAMP, y, 0.0));
        inside.line_segment([lamp(low.y), lamp(high.y)], Stroke::new(2.0, CHALK.gamma_multiply(0.6)));
        let wall = |x: f64, a: f64, b: f64| {
            let r = Rect::from_two_pos(p.at(v3(x - 0.1 * UM, a, 0.0)), p.at(v3(x + 0.1 * UM, b, 0.0)));
            inside.rect_filled(r.expand2(Vec2::new(1.0, 0.0)), 0.0, CHALK);
        };
        match self.behind {
            Behind::Slits(s) => {
                let mut from = low.y;
                for i in 0..s.count {
                    let at = middle + s.middle(i);
                    wall(WALL, from, at - s.width / 2.0);
                    from = at + s.width / 2.0;
                }
                wall(WALL, from, high.y);
                self.draw_screen(&p, &whole, &s, middle);
            }
            Behind::Lens(half) => {
                wall(LENS, low.y, middle - half);
                wall(LENS, middle + half, high.y);
                self.draw_lens(&p, &inside, half, middle);
            }
        }
        let foot = v3(low.x + 0.2 * UM, middle - TALL - 0.25 * UM, 0.0);
        let ends = [p.at(foot), p.at(foot + v3(UM, 0.0, 0.0))];
        whole.line_segment(ends, Stroke::new(2.0, FAINT));
        let beside = ends[1] + Vec2::new(6.0, 0.0);
        words(&whole, beside, Align2::LEFT_CENTER, "1 µm, a thousandth of a millimetre", FAINT);
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let y = touch.at.y - self.flat.size().y / 2.0;
        match touch.phase {
            Phase::Down => {
                let off = |at: f64| (y - at).abs();
                let near = 2.5 * touch.reach;
                let (wall, mut all) = match self.behind {
                    Behind::Lens(high) => (LENS, vec![(off(high).min(off(-high)), Held::Edge(0))]),
                    Behind::Slits(s) => {
                        let one = |i: usize| {
                            let (at, half) = (s.middle(i), s.width / 2.0);
                            let middle = (s.count > 1).then_some((off(at), Held::Middle(i)));
                            [Some((off(at - half).min(off(at + half)), Held::Edge(i))), middle]
                        };
                        (WALL, (0..s.count).flat_map(one).flatten().collect::<Vec<_>>())
                    }
                };
                all.retain(|h| h.0 < near && (touch.at.x - wall).abs() < near);
                self.held = all.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1);
                self.fresh = true;
                self.held.map(|_| Edit::None)
            }
            Phase::Move => {
                let held = self.held?;
                let whole = |x: f64, from: f64, to: f64| (x.clamp(from, to) / CELL).round() * CELL;
                match (&mut self.behind, held) {
                    (Behind::Lens(high), _) => *high = whole(y.abs(), UM, 3.0 * UM),
                    (Behind::Slits(s), Held::Edge(i)) => {
                        let widest = if s.count > 1 { (0.8 * s.apart).min(4.0 * UM) } else { 6.0 * UM };
                        s.width = whole(2.0 * (y - s.middle(i)).abs(), 0.4 * UM, widest);
                    }
                    (Behind::Slits(s), Held::Middle(i)) => {
                        // How many spacings this slit is from the middle.
                        let part = s.middle(i) / s.apart;
                        if part.abs() > 0.1 {
                            s.apart = whole(y / part, UM, 8.0 * UM / s.count as f64);
                            s.width = s.width.min(whole(0.8 * s.apart, 0.4 * UM, 4.0 * UM));
                        }
                    }
                }
                self.build();
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => self.held.take().map(|_| Edit::None),
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            let mut nm = self.wave() * 1e9;
            let most = if matches!(self.behind, Behind::Lens(_)) { 1500.0 } else { 750.0 };
            let hint = format!("Wavelength: {}", name(self.wave()));
            let slid = slide(ui, Icon::Wavelength, &hint, &mut nm, 400.0..=most, "nm");
            if slid != Edit::None {
                let glow = Glow { wave: nm.round() * 1e-9, ..self.flat.glow };
                Rc::make_mut(&mut self.flat).shine(glow);
                edit = slid;
            }
            let mut um = |ui: &mut Ui, icon, hint: &str, x: &mut f64, from: f64, to: f64| {
                let mut value = *x / UM;
                let slid = slide(ui, icon, hint, &mut value, from..=to, "µm");
                if slid != Edit::None {
                    // Whole cells, so that the wall is where it is drawn.
                    *x = (value * UM / CELL).round() * CELL;
                    edit = slid;
                }
            };
            match &mut self.behind {
                Behind::Slits(s) => {
                    let widest = if s.count > 1 { (0.8 * s.apart / UM).min(4.0) } else { 6.0 };
                    um(ui, Icon::SlitWidth, "Width of each slit", &mut s.width, 0.4, widest);
                    if ui.ctx().content_rect().width() < 500.0 {
                        ui.end_row();
                    }
                    if s.count > 1 {
                        let most = 8.0 / s.count as f64;
                        um(ui, Icon::SlitGap, "From slit to slit", &mut s.apart, 1.0, most);
                        s.width = s.width.min(0.8 * s.apart);
                    }
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    Icon::Slits.paint(ui.painter(), rect.shrink(2.5), theme::INK, theme::YELLOW);
                    response.on_hover_text("Number of slits");
                    for n in 1..=5 {
                        if ui.selectable_label(s.count == n, format!("{n}")).clicked() && s.count != n {
                            s.count = n;
                            if n > 1 {
                                s.apart = s.apart.min(8.0 * UM / n as f64);
                                s.width = s.width.min(0.8 * s.apart);
                            }
                            edit = Edit::New;
                        }
                    }
                }
                Behind::Lens(high) => {
                    um(ui, Icon::Lens, "Half the height of the lens", high, 1.0, 3.0);
                    if toggle(ui, Icon::Lamp, "Rays", self.show_rays) {
                        self.show_rays = !self.show_rays;
                    }
                }
            }
        });
        if edit != Edit::None {
            self.build();
        }
        edit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::State;

    #[test]
    fn laws_hold_for_all_that_the_sliders_allow() {
        std::thread::scope(|s| {
            for (behind, waves) in [
                (Behind::Slits(Slits { count: 1, width: 1.0 * UM, apart: UM }), [400.0, 550.0]),
                (Behind::Slits(Slits { count: 1, width: 6.0 * UM, apart: UM }), [400.0, 750.0]),
                (Behind::Slits(Slits { count: 2, width: 0.4 * UM, apart: 1.0 * UM }), [400.0, 750.0]),
                (Behind::Slits(Slits { count: 2, width: 3.2 * UM, apart: 4.0 * UM }), [400.0, 750.0]),
                (Behind::Slits(Slits { count: 5, width: 0.8 * UM, apart: 1.6 * UM }), [400.0, 750.0]),
                (Behind::Lens(1.0 * UM), [400.0, 1500.0]),
                (Behind::Lens(3.0 * UM), [400.0, 1500.0]),
            ] {
                for nm in waves {
                    s.spawn(move || {
                        let mut lab = Behold::new("", behind);
                        let glow = Glow { wave: nm * 1e-9, ..lab.flat.glow };
                        Rc::make_mut(&mut lab.flat).shine(glow);
                        lab.build();
                        while !lab.settled() {
                            lab.step();
                        }
                        for v in lab.laws(1e-3) {
                            assert_ne!(v.state(), State::Broken, "{behind:?} {nm}: {v:?}");
                        }
                    });
                }
            }
        });
    }
}
