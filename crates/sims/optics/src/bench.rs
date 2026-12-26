//! An optical bench seen from the side: lamps, glass, mirrors and stops, and
//! every ray that leaves the lamps, followed from surface to surface.
//!
//! Everything is at rest relative to the bench. Places are in metres.

use crate::complex::Complex;
use crate::material::{AIR, Material, SILVER};
use crate::shape::{Edge, sag};
use crate::surface::{Split, split};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, turn};
use fs_core::{V3, v3};

/// Wavelengths that together stand for white light, in metres.
pub const WHITE: [f64; 9] = [660e-9, 630e-9, 600e-9, 580e-9, 555e-9, 520e-9, 490e-9, 460e-9, 430e-9];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Colour {
    White,
    /// Wavelength in vacuum.
    One(f64),
}

impl Colour {
    pub fn waves(&self) -> &[f64] {
        match self {
            Self::White => &WHITE,
            Self::One(w) => std::slice::from_ref(w),
        }
    }
}

/// Which way E swings, against the plane that the rays lie in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Polar {
    /// Every way in turn, half of the power each.
    #[default]
    Mixed,
    Across,
    Along,
}

impl Polar {
    fn shares(self) -> [f64; 2] {
        match self {
            Self::Mixed => [0.5, 0.5],
            Self::Across => [1.0, 0.0],
            Self::Along => [0.0, 1.0],
        }
    }
}

/// How the rays of a lamp set out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fans {
    One,
    /// Side by side, over this width.
    Level {
        width: f64,
        count: usize,
    },
    /// From one point, up to this angle on either side.
    Spread {
        half: f64,
        count: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Lamp {
        colour: Colour,
        polar: Polar,
        fan: Fans,
    },
    Block {
        size: [f64; 2],
        glass: Material,
    },
    /// Three equal sides.
    Prism {
        side: f64,
        glass: Material,
    },
    /// Half of a disc, flat on the left.
    Half {
        radius: f64,
        glass: Material,
    },
    /// Round, such as a drop of rain.
    Drop {
        radius: f64,
        glass: Material,
    },
    /// `bends` are 1/radius of the left and the right face, above zero where
    /// they bulge.
    Lens {
        bends: [f64; 2],
        high: f64,
        glass: Material,
    },
    /// Silver. With `bend` above zero it is hollow on the left. `high` is from
    /// its middle to its rim.
    Mirror {
        bend: f64,
        high: f64,
    },
    /// Black, and takes in all light.
    Stop {
        high: f64,
    },
}

impl Kind {
    pub fn glass(&self) -> Option<Material> {
        match *self {
            Self::Block { glass, .. }
            | Self::Prism { glass, .. }
            | Self::Half { glass, .. }
            | Self::Drop { glass, .. }
            | Self::Lens { glass, .. } => Some(glass),
            _ => None,
        }
    }

    /// Where the faces of a lens cross its axis. Its rim is never sharper than
    /// a tenth of its height.
    pub fn faces(bends: [f64; 2], high: f64) -> [f64; 2] {
        let face = |bend| 0.05 * high + sag(bend, high).max(0.0);
        [-face(bends[0]), face(bends[1])]
    }

    /// The outline, in the thing's own axes. Glass is closed.
    pub fn edges(&self) -> Vec<Edge> {
        let ring = |points: &[V3]| {
            let next = points.iter().cycle().skip(1);
            points.iter().zip(next).map(|(&a, &b)| Edge::Line { a, b }).collect()
        };
        match *self {
            Self::Lamp { .. } => vec![],
            Self::Block { size: [w, h], .. } => {
                let (x, y) = (w / 2.0, h / 2.0);
                ring(&[v3(-x, -y, 0.0), v3(x, -y, 0.0), v3(x, y, 0.0), v3(-x, y, 0.0)])
            }
            Self::Prism { side, .. } => ring(&Self::corners(side)),
            Self::Half { radius: r, .. } => vec![
                Edge::Line { a: v3(0.0, -r, 0.0), b: v3(0.0, r, 0.0) },
                Edge::Arc { centre: 0.0, radius: r, side: 1.0, high: r },
            ],
            Self::Drop { radius: r, .. } => {
                let side = |side| Edge::Arc { centre: 0.0, radius: r, side, high: r };
                vec![side(-1.0), side(1.0)]
            }
            Self::Lens { bends, high, .. } => {
                let [left, right] = Self::faces(bends, high);
                let rim = [left + sag(bends[0], high), right - sag(bends[1], high)];
                let mut all =
                    vec![Edge::face(left, -1.0, bends[0], high), Edge::face(right, 1.0, bends[1], high)];
                for y in [-high, high] {
                    all.push(Edge::Line { a: v3(rim[0], y, 0.0), b: v3(rim[1], y, 0.0) });
                }
                all
            }
            Self::Mirror { bend, high } => vec![Edge::face(0.0, 1.0, bend, high)],
            Self::Stop { high } => vec![Edge::Line { a: v3(0.0, -high, 0.0), b: v3(0.0, high, 0.0) }],
        }
    }

    pub fn corners(side: f64) -> [V3; 3] {
        let up = side * 3f64.sqrt() / 6.0;
        [v3(-side / 2.0, -up, 0.0), v3(side / 2.0, -up, 0.0), v3(0.0, 2.0 * up, 0.0)]
    }

    /// Whether a place is inside, in the thing's own axes.
    fn holds(&self, r: V3) -> bool {
        match *self {
            Self::Block { size: [w, h], .. } => r.x.abs() <= w / 2.0 && r.y.abs() <= h / 2.0,
            Self::Prism { side, .. } => {
                let c = Self::corners(side);
                (0..3).all(|i| fs_core::math::cross_z(c[(i + 1) % 3] - c[i], r - c[i]) >= 0.0)
            }
            Self::Half { radius, .. } => r.x >= 0.0 && r.length_squared() <= radius * radius,
            Self::Drop { radius, .. } => r.length_squared() <= radius * radius,
            Self::Lens { bends, high, .. } => {
                let [left, right] = Self::faces(bends, high);
                r.y.abs() <= high && r.x >= left + sag(bends[0], r.y) && r.x <= right - sag(bends[1], r.y)
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub kind: Kind,
    pub at: V3,
    /// Turned to the left by this much, in radians.
    pub angle: f64,
}

impl Thing {
    pub fn new(kind: Kind, x: f64, y: f64) -> Self {
        Self { kind, at: v3(x, y, 0.0), angle: 0.0 }
    }

    pub fn turned(self, angle: f64) -> Self {
        Self { angle, ..self }
    }

    pub fn inwards(&self, r: V3) -> V3 {
        turn(r - self.at, -self.angle)
    }

    pub fn outwards(&self, r: V3) -> V3 {
        self.at + turn(r, self.angle)
    }

    pub fn holds(&self, r: V3) -> bool {
        self.kind.holds(self.inwards(r))
    }

    fn cross(&self, from: V3, way: V3, near: f64) -> Option<(f64, V3)> {
        let (from, way) = (self.inwards(from), turn(way, -self.angle));
        let all = self.kind.edges().into_iter().filter_map(|e| e.cross(from, way, near));
        let (far, normal) = all.min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((far, turn(normal, self.angle)))
    }
}

/// A straight piece of light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    pub from: V3,
    /// Where it meets something, or leaves the view.
    pub to: V3,
    pub way: V3,
    /// Wavelength in vacuum. Its frequency stays the same everywhere.
    pub wave: f64,
    /// Index of what it goes through.
    pub index: f64,
    /// Watts, with E across the plane and along it.
    pub power: [f64; 2],
    /// When light that left the lamp at time zero sets out here.
    pub start: f64,
    /// Things in the list of the bench.
    pub lamp: usize,
    /// Which of the lamp's rays this comes from.
    pub line: usize,
    /// Surfaces met since the lamp.
    pub depth: usize,
    /// Nothing was in the way.
    pub leaves: bool,
}

impl Ray {
    /// Time that light takes along it.
    pub fn takes(&self) -> f64 {
        (self.to - self.from).length() * self.index / NATURE.c
    }

    pub fn total(&self) -> f64 {
        self.power[0] + self.power[1]
    }
}

/// Light meets a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub thing: usize,
    pub at: V3,
    /// Square to the surface, on the side the light comes from.
    pub normal: V3,
    /// Rays in the list of the trace: the one that arrives, the one thrown back
    /// and the one that goes on. Faint ones are not followed.
    pub came: usize,
    pub back: Option<usize>,
    pub on: Option<usize>,
    /// Index on this side and beyond.
    pub before: f64,
    pub beyond: Complex,
    pub reflected: [f64; 2],
    pub passed: [f64; 2],
    /// Power that became heat, found from what goes into the surface.
    pub heat: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    pub rays: Vec<Ray>,
    pub hits: Vec<Hit>,
    pub sent: f64,
    /// Left the view.
    pub gone: f64,
    pub heat: f64,
    /// Too faint to follow.
    pub faint: f64,
}

/// The next surface on a ray's way: how far, which side the light comes from,
/// and the index on this side and beyond.
struct Meeting {
    far: f64,
    normal: V3,
    thing: usize,
    before: f64,
    beyond: Complex,
}

/// Deliberate bugs.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// Snell's law with angles in place of sines.
    SmallAngles,
    /// Reflection off a surface that is not quite square.
    Tilted,
    /// Forgets that a wider beam carries more.
    NarrowBeam,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bench {
    pub things: Vec<Thing>,
    /// About how large everything is, in metres.
    pub size: f64,
    /// Rays with less than this part of their lamp's power are not followed.
    pub faintest: f64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// More surfaces than this, one after another, are not followed.
const DEEPEST: usize = 60;

impl Bench {
    pub fn new(size: f64, things: Vec<Thing>) -> Self {
        Self {
            things,
            size,
            faintest: 2e-3,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    /// What is at a place: the thing that was put there last, or air.
    pub fn index_at(&self, r: V3, wave: f64) -> f64 {
        let glass = self.things.iter().rev().find(|t| t.holds(r)).and_then(|t| t.kind.glass());
        glass.map_or(AIR, |g| g.index(wave))
    }

    /// Where the rays of a lamp set out, and which way.
    pub fn sets_out(&self, lamp: &Thing) -> Vec<(V3, V3)> {
        let Kind::Lamp { fan, .. } = lamp.kind else { return vec![] };
        let part = |i: usize, n: usize| if n > 1 { 2.0 * i as f64 / (n - 1) as f64 - 1.0 } else { 0.0 };
        let way = turn(V3::X, lamp.angle);
        match fan {
            Fans::One => vec![(lamp.at, way)],
            Fans::Level { width, count } => {
                let side = turn(V3::Y, lamp.angle) * (width / 2.0);
                (0..count).map(|i| (lamp.at + side * part(i, count), way)).collect()
            }
            Fans::Spread { half, count } => {
                (0..count).map(|i| (lamp.at, turn(way, half * part(i, count)))).collect()
            }
        }
    }

    /// Follow all light, one watt from each lamp.
    pub fn trace(&self) -> Trace {
        let mut out = Trace::default();
        let mut waiting = vec![];
        for (lamp, thing) in self.things.iter().enumerate().rev() {
            let Kind::Lamp { colour, polar, .. } = thing.kind else { continue };
            let (rays, waves) = (self.sets_out(thing), colour.waves());
            let each = 1.0 / (rays.len() * waves.len()) as f64;
            let power = polar.shares().map(|s| s * each);
            let mut line = 0;
            for (from, way) in rays {
                for &wave in waves {
                    let index = self.index_at(from, wave);
                    let (start, depth, leaves) = (0.0, 0, false);
                    let ray =
                        Ray { from, to: from, way, wave, index, power, start, lamp, line, depth, leaves };
                    waiting.push((ray, None));
                    out.sent += power[0] + power[1];
                    line += 1;
                }
            }
        }
        waiting.reverse();
        while let Some((ray, origin)) = waiting.pop() {
            self.follow(ray, origin, &mut out, &mut waiting);
        }
        out
    }

    /// `origin` is the hit that a ray comes from, and whether it was thrown back.
    fn follow(
        &self,
        mut ray: Ray,
        origin: Option<(usize, bool)>,
        out: &mut Trace,
        waiting: &mut Vec<(Ray, Option<(usize, bool)>)>,
    ) {
        let me = out.rays.len();
        if let Some((hit, back)) = origin {
            *(if back { &mut out.hits[hit].back } else { &mut out.hits[hit].on }) = Some(me);
        }
        let Some(Meeting { far, normal, thing, before, beyond }) = self.meet(ray.from, ray.way, ray.wave)
        else {
            (ray.to, ray.leaves) = (ray.from + ray.way * (6.0 * self.size), true);
            out.gone += ray.total();
            out.rays.push(ray);
            return;
        };
        ray.to = ray.from + ray.way * far;
        out.rays.push(ray);
        let cos = -normal.dot(ray.way);
        let kind = self.things[thing].kind;
        let parts = match kind {
            // What is black takes everything in.
            Kind::Stop { .. } => Split { reflected: [0.0; 2], passed: [1.0; 2] },
            _ if beyond == Complex::from(before) => Split { reflected: [0.0; 2], passed: [1.0; 2] },
            _ => split(before, beyond, cos),
        };
        let times = |part: [f64; 2]| [part[0] * ray.power[0], part[1] * ray.power[1]];
        #[allow(unused_mut)]
        let (reflected, mut passed) = (times(parts.reflected), times(parts.passed));
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::NarrowBeam) {
            passed = passed.map(|p| p * cos);
        }
        let ends = matches!(kind, Kind::Mirror { .. } | Kind::Stop { .. });
        let heat = if ends { passed[0] + passed[1] } else { 0.0 };
        out.heat += heat;
        let hit = out.hits.len();
        let (back, on) = (None, None);
        out.hits.push(Hit {
            thing,
            at: ray.to,
            normal,
            came: me,
            back,
            on,
            before,
            beyond,
            reflected,
            passed,
            heat,
        });
        let start = ray.start + ray.takes();
        let next = Ray { from: ray.to, start, depth: ray.depth + 1, ..ray };
        let lamp = self.faintest / self.lines(ray.lamp);
        let mut go = |ray: Ray, back: bool| {
            if ray.total() == 0.0 {
            } else if ray.total() < lamp || ray.depth > DEEPEST {
                out.faint += ray.total();
            } else {
                waiting.push((ray, Some((hit, back))));
            }
        };
        if !ends {
            let way = self.bent(ray.way, normal, before, beyond.re);
            go(Ray { way, index: beyond.re, power: passed, ..next }, false);
        }
        #[allow(unused_mut)]
        let mut square = normal;
        #[cfg(feature = "sabotage")]
        if self.sabotage == Some(Sabotage::Tilted) {
            square = turn(normal, 1e-3);
        }
        go(
            Ray {
                way: (ray.way - square * (2.0 * ray.way.dot(square))).normalize(),
                power: reflected,
                ..next
            },
            true,
        );
    }

    /// The first surface along a ray.
    fn meet(&self, from: V3, way: V3, wave: f64) -> Option<Meeting> {
        let near = 1e-9 * self.size;
        let crossed = |(i, t): (usize, &Thing)| t.cross(from, way, near).map(|(f, n)| (f, n, i));
        // Of two surfaces in one place, the thing that was put there last counts.
        let all = self.things.iter().enumerate().rev().filter_map(crossed);
        let (far, normal, thing) = all.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let normal = if normal.dot(way) > 0.0 { -normal } else { normal };
        let at = from + way * far;
        let beyond = match self.things[thing].kind {
            Kind::Mirror { .. } => SILVER,
            _ => self.index_at(at - normal * near, wave).into(),
        };
        Some(Meeting { far, normal, thing, before: self.index_at(at + normal * near, wave), beyond })
    }

    /// One ray over one surface, thrown back or passed on: where it is then, and
    /// which way it goes. `None` if it misses, or cannot pass.
    pub fn pass(&self, from: V3, way: V3, wave: f64, back: bool) -> Option<(V3, V3)> {
        let m = self.meet(from, way, wave)?;
        let at = from + way * m.far;
        if back {
            return Some((at, way - m.normal * (2.0 * way.dot(m.normal))));
        }
        let sin = way.cross(m.normal).length() * m.before / m.beyond.re;
        (sin < 1.0).then(|| (at, self.bent(way, m.normal, m.before, m.beyond.re)))
    }

    fn lines(&self, lamp: usize) -> f64 {
        let Kind::Lamp { colour, .. } = self.things[lamp].kind else { return 1.0 };
        (self.sets_out(&self.things[lamp]).len() * colour.waves().len()) as f64
    }

    /// The way on, by Snell's law: what is along the surface keeps n sin θ.
    fn bent(&self, way: V3, normal: V3, n1: f64, n2: f64) -> V3 {
        let along = (way - normal * way.dot(normal)) * (n1 / n2);
        #[cfg(feature = "sabotage")]
        let along = if self.sabotage == Some(Sabotage::SmallAngles) {
            let sin = along.length() * n2 / n1;
            let angle = fs_core::math::asin(sin.min(1.0)) * n1 / n2;
            along.normalize_or_zero() * fs_core::math::sin(angle)
        } else {
            along
        };
        let down = (1.0 - along.length_squared()).max(0.0).sqrt();
        (along - normal * down).normalize()
    }
}

/// Angle between a ray and the line square to the surface, from 0 to 90°.
pub fn angle_to(way: V3, normal: V3) -> f64 {
    fs_core::math::atan2(way.cross(normal).length(), way.dot(normal).abs())
}

/// An angle between −180° and 180°.
pub fn wrapped(angle: f64) -> f64 {
    let a = angle.rem_euclid(TAU);
    if a > TAU / 2.0 { a - TAU } else { a }
}
