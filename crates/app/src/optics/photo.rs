//! A camera: a lens, and a sensor that must be where the light meets.

use super::{CHALK, FAINT, Paper, Slide, boxed, handle, light, square, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_bench};
use fs_optics::{Bench, Colour, Fans, GLASSES, Kind, Polar, Thing, Trace};

const ROOM: [f64; 2] = [0.8, 0.33];
const LENS: f64 = 0.05;
const BEND: f64 = 8.0;
/// Half of the sensor's height.
const SENSOR: f64 = 0.042;
const TICK: f64 = 1e-11;
/// Dots along each side of the photo.
const DOTS: usize = 84;
/// Where the photo is shown: its middle, and half its side.
const PHOTO: [f64; 3] = [0.6, 0.0, 0.17];

/// What is in front of the camera: the flower, then the tree.
#[derive(Clone, Copy, Debug)]
struct Model {
    colour: f64,
    /// From its middle to its top, in metres.
    half: f64,
    /// How far it stands to the side, away from you.
    aside: f64,
    paint: fn(f64, f64) -> Option<[f64; 3]>,
}

const MODELS: [Model; 2] = [
    Model { colour: 620e-9, half: 0.038, aside: -0.028, paint: flower },
    Model { colour: 540e-9, half: 0.13, aside: 0.12, paint: tree },
];

/// Colour of the flower at a place, in units of half its height.
fn flower(x: f64, y: f64) -> Option<[f64; 3]> {
    let (dx, dy) = (x, y - 0.45);
    let r = (dx * dx + dy * dy).sqrt();
    let petals = 0.38 + 0.16 * cos(6.0 * atan2(dy, dx));
    if r < 0.17 {
        Some([1.0, 0.78, 0.1])
    } else if r < petals {
        Some([0.92, 0.16, 0.2])
    } else {
        let leaf = square(x.abs() - 0.22) / 0.045 + square(y + 0.55 - 0.4 * x.abs()) / 0.012 < 1.0;
        (leaf || x.abs() < 0.08 && (-1.0..0.45).contains(&y)).then_some([0.2, 0.62, 0.25])
    }
}

fn tree(x: f64, y: f64) -> Option<[f64; 3]> {
    let balls = [(0.0, 0.55, 0.42), (-0.32, 0.22, 0.38), (0.34, 0.2, 0.37), (0.0, 0.1, 0.4)];
    if balls.iter().any(|b| square(x - b.0) + square(y - b.1) < b.2 * b.2) {
        let light = if x + y > 0.5 { 1.2 } else { 1.0 };
        Some([0.16, 0.5, 0.24].map(|c| c * light))
    } else {
        (x.abs() < 0.1 && (-1.0..0.2).contains(&y)).then_some([0.42, 0.28, 0.17])
    }
}

/// What reaches the sensor from the top of one model.
#[derive(Clone, Copy, Debug, Default)]
struct Spot {
    middle: f64,
    wide: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    Model(usize),
    Sensor,
}

#[derive(Clone)]
pub struct Photo {
    /// Where the models stand.
    at: [f64; 2],
    /// From the lens to the sensor.
    back: f64,
    /// Half of the opening.
    open: f64,
    bench: Bench,
    trace: Trace,
    spots: [Spot; 2],
    dots: Vec<Color32>,
    picture: Slide,
    step: u64,
    held: Option<Held>,
    fresh: bool,
}

pub fn photo() -> Box<dyn Lab> {
    boxed(Photo::new())
}

impl Photo {
    fn new() -> Self {
        let mut lab = Self {
            at: [-0.22, -0.7],
            back: 0.143,
            open: 0.018,
            bench: Bench::new(1.0, vec![]),
            trace: Trace::default(),
            spots: Default::default(),
            dots: vec![],
            picture: Slide::default(),
            step: 0,
            held: None,
            fresh: false,
        };
        lab.shoot();
        lab
    }

    /// Follow the light, and take the photo.
    fn shoot(&mut self) {
        let lens = Kind::Lens { bends: [BEND; 2], high: self.open, glass: GLASSES[0] };
        let mut things = vec![
            Thing::new(lens, LENS, 0.0),
            Thing::new(Kind::Stop { high: 2.0 * SENSOR }, LENS + self.back, 0.0),
        ];
        for (m, x) in MODELS.iter().zip(self.at) {
            let far = LENS - x;
            let fan = Fans::Spread { half: 0.93 * self.open / far, count: 7 };
            let lamp = Kind::Lamp { colour: Colour::One(m.colour), polar: Polar::Mixed, fan };
            things.push(Thing::new(lamp, x, m.half).turned(-atan2(m.half, far)));
        }
        self.bench = Bench::new(1.0, things);
        self.trace = self.bench.trace();
        self.spots = [2, 3].map(|lamp| {
            let straight = |h: &&fs_optics::Hit| {
                let r = self.trace.rays[h.came];
                h.thing == 1 && r.lamp == lamp && r.depth == 2
            };
            let all: Vec<f64> = self.trace.hits.iter().filter(straight).map(|h| h.at.y).collect();
            let low = all.iter().copied().fold(f64::MAX, f64::min);
            let high = all.iter().copied().fold(f64::MIN, f64::max);
            let middle = all.iter().sum::<f64>() / all.len().max(1) as f64;
            Spot { middle, wide: (high - low).max(0.0) }
        });
        self.develop();
    }

    /// Every dot of the photo gathers light from a disc as wide as the spot.
    fn develop(&mut self) {
        const SPOTS: usize = 48;
        let disc: Vec<[f64; 2]> = (0..SPOTS)
            .map(|i| {
                let r = ((i as f64 + 0.5) / SPOTS as f64).sqrt();
                let turn = TAU * 0.381_966 * i as f64;
                [0.5 * r * cos(turn), 0.5 * r * sin(turn)]
            })
            .collect();
        let sky = |y: f64| [0.62 + 0.1 * y, 0.78 + 0.04 * y, 0.92];
        let dot = |i: usize| {
            let side = |k: usize| SENSOR * (2.0 * (k as f64 + 0.5) / DOTS as f64 - 1.0);
            let (x, y) = (side(i % DOTS), -side(i / DOTS));
            let mut light = sky(y / SENSOR);
            // The nearer model hides the other.
            let order = if self.at[0] > self.at[1] { [1, 0] } else { [0, 1] };
            for k in order {
                let (m, spot) = (&MODELS[k], self.spots[k]);
                // The photo is turned upright, as cameras do.
                let times = (spot.middle / m.half).abs();
                let (mut sum, mut share) = ([0.0; 3], 0.0);
                for d in &disc {
                    let u = (x + d[0] * spot.wide) / times - m.aside;
                    let v = (y + d[1] * spot.wide) / times;
                    if let Some(c) = (m.paint)(u / m.half, v / m.half) {
                        (0..3).for_each(|j| sum[j] += c[j] / SPOTS as f64);
                        share += 1.0 / SPOTS as f64;
                    }
                }
                light = [0, 1, 2].map(|j| light[j] * (1.0 - share) + sum[j]);
            }
            let [r, g, b] = light.map(|c| (255.0 * c.clamp(0.0, 1.0)) as u8);
            Color32::from_rgb(r, g, b)
        };
        self.dots = (0..DOTS * DOTS).map(dot).collect();
    }

    fn draw_model(p: &Paper, painter: &Painter, m: &Model, at: f64) {
        // Dots of the same pattern, seen from the front.
        let n = if m.half < 0.1 { 20 } else { 40 };
        let side = 2.0 * m.half / n as f64;
        let mut mesh = Mesh::default();
        for i in 0..n * n {
            let place = |k: usize| 2.0 * (k as f64 + 0.5) / n as f64 - 1.0;
            let (x, y) = (place(i % n), place(i / n));
            if let Some(c) = (m.paint)(x, y) {
                let middle = v3(at + x * m.half, y * m.half, 0.0);
                let half = v3(side, side, 0.0) * 0.5;
                let [r, g, b] = c.map(|c| (220.0 * c.min(1.0)) as u8);
                let r = Color32::from_rgb(r, g, b);
                mesh.add_colored_rect(Rect::from_two_pos(p.at(middle - half), p.at(middle + half)), r);
            }
        }
        painter.add(Shape::mesh(mesh));
    }

    fn row(&mut self, ui: &mut Ui) -> Edit {
        let mut mm = 2000.0 * self.open;
        let slid = slide(ui, Icon::Lens, "Width of the opening", &mut mm, 6.0..=50.0, "mm");
        if slid != Edit::None {
            self.open = mm / 2000.0;
            self.shoot();
        }
        slid
    }
}

impl Lab for Photo {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            // The tree is sharp at the first distance, and the flower at the second.
            self.back = match s.as_str() {
                "far" => 0.143,
                "near" => 0.216,
                _ => continue,
            };
            self.shoot();
        }
    }

    fn about(&self) -> &str {
        "Light from each point of the flower and the tree spreads out, and the lens brings it together \
         again. Drag the sensor until the flower is sharp. What happens to the tree?"
    }

    fn step(&mut self) {
        self.step += 1;
    }

    fn step_size(&self) -> f64 {
        TICK
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_bench(&self.bench, &self.trace)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let focuses = self.bench.focuses(&self.trace);
        let meets = |lamp| focuses.iter().find(|f| f.lamp == lamp).map_or(f64::NAN, |f| 100.0 / f.thin());
        vec![
            ("Lens to sensor", 100.0 * self.back, "cm"),
            ("Flower: light meets at q", meets(2), "cm"),
            ("Tree: light meets at q", meets(3), "cm"),
            ("Blur of the flower", 1000.0 * self.spots[0].wide, "mm"),
            ("Blur of the tree", 1000.0 * self.spots[1].wide, "mm"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.0, 0.0, 0.0), 1.06)
    }

    fn speed(&self) -> f64 {
        1e-9
    }

    fn observer(&self) -> &str {
        "Camera"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let top = v3(LENS + self.back, 2.0 * SENSOR, 0.0);
        Some((camera.to_screen(top), "Slide the sensor. Can you make the flower sharp?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let corner = v3(ROOM[0], ROOM[1], 0.0);
        let inside = p.within(p.night(-corner, corner));
        let ends = [p.at(v3(-ROOM[0], 0.0, 0.0)), p.at(v3(LENS + self.back, 0.0, 0.0))];
        super::dashes(&inside, ends[0], ends[1], Stroke::new(1.0, FAINT.gamma_multiply(0.7)));
        for k in [1, 0] {
            Self::draw_model(&p, &inside, &MODELS[k], self.at[k]);
        }
        // The body of the camera.
        let line = Stroke::new(3.0, FAINT);
        let (front, end, high) = (LENS, LENS + 0.31, 0.12);
        for s in [-1.0, 1.0] {
            let points = [(front, s * self.open), (front, s * high), (end, s * high), (end, 0.0)];
            inside.line(points.map(|(x, y)| p.at(v3(x, y, 0.0))).to_vec(), line);
        }
        let lens = &self.bench.things[0];
        let round: Vec<Pos2> = {
            let edges = lens.kind.edges();
            let right = edges[1].points(24);
            edges[0].points(24).into_iter().rev().chain(right).map(|r| p.at(lens.outwards(r))).collect()
        };
        let glass = Color32::from_rgba_unmultiplied(0x9C, 0xC8, 0xC4, 90);
        inside.add(Shape::convex_polygon(round, glass, Stroke::new(1.4, CHALK)));
        let now = self.step as f64 * TICK;
        light(&p, &inside, &self.trace.rays, now, |r| (r.way.x > 0.0 && r.depth <= 2).then_some(0.8));
        // The sensor.
        let x = LENS + self.back;
        let ends = [p.at(v3(x, -2.0 * SENSOR, 0.0)), p.at(v3(x, 2.0 * SENSOR, 0.0))];
        inside.line_segment(ends, Stroke::new(6.0, theme::YELLOW));
        handle(&inside, ends[1]);
        words(&inside, ends[0] + Vec2::new(0.0, 6.0), Align2::CENTER_TOP, "Sensor", CHALK);
        // The photo.
        let [x, y, half] = PHOTO;
        let half = v3(half, half, 0.0);
        let frame = Rect::from_two_pos(p.at(v3(x, y, 0.0) - half), p.at(v3(x, y, 0.0) + half));
        self.picture.show(&inside, frame, [DOTS, DOTS], self.dots.clone());
        inside.rect_stroke(frame, 2.0, Stroke::new(5.0, Color32::WHITE), eframe::egui::StrokeKind::Outside);
        let under = frame.center_bottom() + Vec2::new(0.0, 10.0);
        words(&inside, under, Align2::CENTER_TOP, "Your photo", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| self.row(ui)).inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |x: f64, wide: f64, high: f64| {
                    (touch.at.x - x).abs() < wide + touch.reach && touch.at.y.abs() < high + touch.reach
                };
                self.held = if near(LENS + self.back, 0.01, 2.0 * SENSOR) {
                    Some(Held::Sensor)
                } else {
                    let half = |k: usize| MODELS[k].half;
                    [0, 1].into_iter().find(|&k| near(self.at[k], half(k), half(k))).map(Held::Model)
                };
                self.fresh = true;
                self.held.map(|_| Edit::None)
            }
            Phase::Move => {
                match self.held? {
                    Held::Sensor => self.back = (touch.at.x - LENS).clamp(0.11, 0.29),
                    Held::Model(k) => self.at[k] = touch.at.x.clamp(-0.73, -0.2),
                }
                self.shoot();
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => self.held.take().map(|_| Edit::None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_thing_is_sharp_at_a_time() {
        let mut lab = Photo::new();
        // The scene starts with the tree in focus.
        assert!(lab.spots[1].wide < 0.0035 && lab.spots[0].wide > 0.008, "{:?}", lab.spots);
        let sharp = |lab: &mut Photo, back| {
            lab.back = back;
            lab.shoot();
            lab.spots[0].wide
        };
        let best = (110..290).map(|mm| f64::from(mm) / 1000.0).min_by(|&a, &b| {
            let mut l = lab.clone();
            sharp(&mut l, a).total_cmp(&sharp(&mut l, b))
        });
        assert!(sharp(&mut lab, best.unwrap()) < 0.0035 && lab.spots[1].wide > 0.008, "{:?}", lab.spots);
        // A lesson can put the flower in focus too.
        let mut near = lab.clone();
        near.stage(&fs_session::Step { show: vec!["near".into()], ..Default::default() });
        assert!(near.spots[0].wide < 0.0035 && near.spots[1].wide > 0.008, "{:?}", near.spots);
        // A small opening makes both sharp enough.
        lab.open = 0.003;
        lab.shoot();
        assert!(lab.spots.iter().all(|s| s.wide < 0.003), "{:?}", lab.spots);
    }
}
