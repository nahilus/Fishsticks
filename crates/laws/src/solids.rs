//! Laws of solids in three dimensions, read from their books and from what
//! touched. See docs/laws/rotation.md and docs/laws/contact.md.

use crate::{Scope, UNSTEADY, Verdict, law};
use fs_core::math::{TAU, atan2};
use fs_core::{Id, V3};
use fs_solids::World;

struct Bench(Vec<Verdict>);

impl Bench {
    fn enter(
        &mut self,
        id: &str,
        why: Option<&str>,
        measured: &[f64],
        expected: &[f64],
        tolerance: f64,
        unit: &'static str,
    ) {
        self.0.push(Verdict {
            law: law(id).unwrap(),
            scope: match why {
                None => Scope::Applies,
                Some(reason) => Scope::DoesNotApply { reason: reason.into() },
            },
            measured: measured.to_vec(),
            expected: expected.to_vec(),
            tolerance,
            unit,
        });
    }

    fn vector(&mut self, id: &str, why: Option<&str>, got: V3, want: V3, near: f64, unit: &'static str) {
        self.enter(id, why, &got.to_array(), &want.to_array(), near, unit);
    }

    fn number(&mut self, id: &str, why: Option<&str>, got: f64, want: f64, near: f64, unit: &'static str) {
        self.enter(id, why, &[got], &[want], near, unit);
    }
}

/// Every law about a body, or about everything together, as one observer finds
/// it. `accuracy` is the scene's limit for laws that hold only as closely as the
/// time step allows.
pub fn check_solids(world: &World, by: Id, of: Option<Id>, accuracy: f64) -> Vec<Verdict> {
    let mut out = Bench(vec![]);
    let b = world.balance(by, of);
    let small = 4.0 * f64::EPSILON * (b.steps as f64 + 8.0);

    let near = small * b.momentum_size;
    let given = b.impulse + b.apparent_impulse;
    let pushed = b.single && b.impulse.length() > near;
    // Both can be true. The larger one is named.
    let why = if !b.inertial && b.apparent_impulse.length() > b.impulse.length() {
        Some(UNSTEADY)
    } else if pushed || !b.inertial {
        Some(
            "Momentum stays the same only when nothing outside pushes. Here something outside does, such \
             as gravity or the floor.",
        )
    } else {
        None
    };
    out.vector("MOM-1", None, b.momentum - given, V3::ZERO, near, "kg·m/s");
    out.vector("MOM-2", why, b.momentum, if why.is_some() { given } else { V3::ZERO }, near, "kg·m/s");
    if b.single {
        let why = why.map(|w| {
            if w == UNSTEADY {
                return w;
            }
            "An object keeps its speed and direction only when no net force acts on it. Here one does, such as \
             gravity or the push of the floor."
        });
        out.vector("MOT-1", why, b.momentum, if why.is_some() { given } else { V3::ZERO }, near, "kg·m/s");
    }

    let near = accuracy * b.energy_size + small * b.energy_size;
    let made = b.internal - b.heat_in;
    let crossed = b.work + b.heat_in + b.apparent_work;
    let mechanical = b.kinetic + b.potential;
    out.number("ENE-1", None, mechanical + b.internal - crossed, 0.0, near, "J");
    let why = (crossed.abs() > near).then_some(
        "Energy stays the same only when none enters or leaves. Here work or heat from outside adds or \
         takes away energy.",
    );
    out.number("ENE-2", why, mechanical + b.internal, if why.is_some() { crossed } else { 0.0 }, near, "J");
    let left = b.work + b.apparent_work - made;
    let why = if made.abs() > near {
        Some(
            "Motion and stored energy only trade places when nothing turns them into heat. Here friction \
             or a hit does.",
        )
    } else if left.abs() > near {
        Some(
            "Motion and stored energy add up to the same total only when nothing outside does work. Here \
             something outside does.",
        )
    } else {
        None
    };
    out.number("ENE-3", why, mechanical, if why.is_some() { left } else { 0.0 }, near, "J");
    if b.single {
        out.number("ENE-4", None, b.kinetic - b.all_work - b.apparent_work, 0.0, near, "J");
    }

    let near = small * b.angular_size;
    let given = b.twist + b.apparent_twist;
    out.vector("ROT-1", None, b.angular - given, V3::ZERO, near, "kg·m²/s");
    let outside = b.single || !b.inertial;
    let why = (outside && given.length() > near).then_some(if b.apparent_twist.length() > b.twist.length() {
        UNSTEADY
    } else {
        "Angular momentum stays the same only when nothing outside twists the object about the \
             observer's place. Here a push from outside does."
    });
    out.vector("ROT-2", why, b.angular, if why.is_some() { given } else { V3::ZERO }, near, "kg·m²/s");

    for id in world.bodies().filter(|&i| !world.is_held(i) && of.is_none_or(|o| o == i)) {
        let spin = world.own_spin(id);
        if spin.size == 0.0 {
            continue;
        }
        let near = small * spin.size;
        let why = (spin.twist.length() > near).then_some(
            "An object keeps its spin only when nothing twists it about its own centre. Here something \
             pushes on it off-centre, and that changes its spin.",
        );
        out.vector(
            "ROT-3",
            why,
            spin.change,
            if why.is_some() { spin.twist } else { V3::ZERO },
            near,
            "kg·m²/s",
        );
        if why.is_none() {
            // Which way it turns wanders, and this is what must not.
            let near = (accuracy + small) * spin.energy.1 + 1e-20;
            out.number("ROT-3", None, spin.energy.0, 0.0, near, "J");
        }
        gyroscope(&mut out, world, id);
    }
    check_into(&mut out, world);
    out.0
}

/// A round body held at a point of its axis, turning under its own weight.
#[derive(Clone, Copy, Debug)]
pub struct Top {
    /// Moment of inertia about its axis, and across it through the point.
    pub along: f64,
    pub across: f64,
    /// Mass × gravity × distance from the point to the centre.
    pub weight: f64,
    /// Steady angular momentum about its axis, and about the vertical.
    pub own: f64,
    pub upright: f64,
    /// Angle from the vertical, and how fast it changes, at the start.
    pub tilt: [f64; 2],
}

impl Top {
    /// The rate at which it circles, by the simple rule for a fast spin.
    pub fn simple(&self) -> f64 {
        self.weight / self.own
    }

    /// How far that rule is off, as a fraction. It leaves out what the circling
    /// itself adds to the angular momentum.
    pub fn doubt(&self) -> f64 {
        2.0 * self.across * self.weight / (self.own * self.own)
    }

    /// How far it has gone round after a time `t`, by the full equations for the
    /// two angles, in steps of about `h` (Runge and Kutta).
    pub fn turned(&self, t: f64, h: f64) -> f64 {
        use fs_core::math::{cos, sin};
        let circling = |tilt: f64| {
            let s = sin(tilt);
            (self.upright - self.own * cos(tilt)) / (self.across * s * s)
        };
        let slope = |[tilt, rate, _]: [f64; 3]| {
            let (s, c, w) = (sin(tilt), cos(tilt), circling(tilt));
            let push = self.across * w * w * s * c - self.own * w * s + self.weight * s;
            [rate, push / self.across, w]
        };
        let steps = (t / h).ceil().max(1.0);
        let h = t / steps;
        let add = |a: [f64; 3], b: [f64; 3], k: f64| [0, 1, 2].map(|i| a[i] + b[i] * k);
        let mut x = [self.tilt[0], self.tilt[1], 0.0];
        for _ in 0..steps as u64 {
            let a = slope(x);
            let b = slope(add(x, a, h / 2.0));
            let c = slope(add(x, b, h / 2.0));
            let d = slope(add(x, c, h));
            x = add(add(add(add(x, a, h / 6.0), b, h / 3.0), c, h / 3.0), d, h / 6.0);
        }
        x[2]
    }
}

/// What a body is as a gyroscope, if it is one: round, and held at one point of
/// its axis, with nothing else touching it.
pub fn top(world: &World, id: Id) -> Option<Top> {
    let mut pins = world.pins().iter().filter(|p| p.body == id || p.to == id);
    let pin = pins.next().filter(|p| p.to == World::START && p.body == id)?;
    let across = pin.at.x.abs().max(pin.at.z.abs());
    if pins.next().is_some() || world.shape(id).circles().is_none() || across > 1e-12 || pin.at.y == 0.0 {
        return None;
    }
    if world.contacts().iter().any(|c| c.b == id || c.a == Some(id)) || !world.impacts().is_empty() {
        return None;
    }
    let start = world.at_start(id);
    let (m, i) = (world.mass(id), world.inertia(id));
    let r = -pin.at.y;
    // From the point to the centre, whichever end it is held at.
    let axis = start.attitude * V3::Y * r.signum();
    let r = r.abs();
    let arm = axis * r;
    let whole = arm.cross(start.velocity * m) + start.spin;
    let level = (axis.x * axis.x + axis.z * axis.z).sqrt();
    if level < 0.05 {
        return None;
    }
    let up = start.velocity.y / r;
    Some(Top {
        along: i.y,
        across: i.x + m * r * r,
        weight: m * world.gravity() * r,
        own: start.spin.dot(axis),
        upright: whole.y,
        tilt: [atan2(level, axis.y), -up / level],
    })
}

fn gyroscope(out: &mut Bench, world: &World, id: Id) {
    let Some(top) = top(world, id) else { return };
    let t = world.steps_kept() as f64 * world.step_size();
    if top.own == 0.0 || top.weight == 0.0 || t == 0.0 {
        return;
    }
    let pin = world.pins().iter().find(|p| p.body == id).unwrap();
    let flat = |q: fs_solids::DQuat| {
        let a = q * (pin.at * -1.0);
        atan2(-a.z, a.x)
    };
    let seen = flat(world.attitude(id)) - flat(world.at_start(id).attitude);
    // Whole turns cannot be seen, so the nearest to the full answer is taken.
    let full = top.turned(t, world.step_size().max(2e-4));
    let seen = seen + ((full - seen) / TAU).round() * TAU;
    let simple = top.simple() * t;
    let doubt = top.doubt();
    let near = 2e-3 * full.abs().max(0.05);
    if doubt < 0.02 {
        // It also nods, by about this much, however long it runs.
        let nods = 4.0 * doubt;
        out.number("ROT-7", None, seen - simple, 0.0, 2.0 * doubt * simple.abs() + nods + near, "rad");
    } else {
        let why = "This formula is for a top that spins very fast. Here it spins too slowly, so it also \
                   nods up and down as it circles.";
        out.number("ROT-7", Some(why), seen - simple, full - simple, near, "rad");
    }
}

/// Laws of what touched in the last step. They are about surfaces relative to
/// each other, so no observer is named.
pub fn check_touch(world: &World) -> Vec<Verdict> {
    let mut out = Bench(vec![]);
    check_into(&mut out, world);
    out.0
}

fn check_into(out: &mut Bench, world: &World) {
    let fastest = world.impacts().iter().map(|i| i.approach.abs() + i.slip[0].length()).fold(0.0, f64::max);
    for i in world.impacts().iter().filter(|i| i.impulse > 0.0) {
        let (e, near) = (i.bounce, 1e-7 * fastest + 1e-14);
        let why = (i.used != e).then_some(
            "Each bounce should keep a fixed share of the speed. Here the next bounce would be too tiny \
             for the app to follow, so it lets the object come to rest instead.",
        );
        // Where it did not approach, another point pushed it.
        if i.approach > near {
            let short = if why.is_some() { (i.used - e) * i.approach } else { 0.0 };
            out.number("CON-1", why, i.separation - e * i.approach, short, near, "m/s");
        }
        let rule = 0.5 * i.effective_mass * (1.0 - i.used * i.used) * i.approach * i.approach;
        let rubbed = -i.rub.dot(i.slip[0] + i.slip[1]) / 2.0;
        // What a push along the surface, or at another point, adds to the push
        // along the normal.
        let extra = i.impulse * (i.approach - i.separation) / 2.0 - rule;
        let rubs = i.rub.length() > 1e-12 * i.impulse;
        let why = if i.points > 1 {
            Some(
                "This formula is for a hit at a single point. Here several points hit at once and share \
                 the push.",
            )
        } else if rubs {
            Some(
                "This formula counts only the heat from squashing. Here the surfaces also rub as they \
                 hit, and friction makes more heat.",
            )
        } else {
            None
        };
        let near = 1e-7 * (i.impulse + i.rub.length()) * (fastest + 1e-4);
        out.number("CON-2", why, i.heat - rule, if why.is_some() { rubbed + extra } else { 0.0 }, near, "J");
        let why = if rubs {
            Some(
                "A hit loses no motion only if it is perfectly bouncy and without friction. Here the \
                 surfaces rub as they hit, so some motion turns into heat.",
            )
        } else if i.used < 1.0 {
            Some(
                "A hit loses no motion only if it is perfectly bouncy. Here the objects bounce back \
                 slower than they came, so some motion turns into heat.",
            )
        } else {
            None
        };
        out.number("CON-3", why, i.heat, if why.is_some() { rule + rubbed + extra } else { 0.0 }, near, "J");
    }
    for c in world.contacts() {
        let (n, f) = (c.press, c.rub.length());
        let s = c.surface;
        let near = 1e-7 * (n.abs() + f) + 1e-12;
        let slides = c.slip.length() > 1e-8;
        let off = if slides && n > near {
            // Against the slip, and as strong as it should be.
            (c.rub + c.slip.normalize() * (s.slide * n)).length()
        } else {
            (f - s.stick.max(s.slide) * n).max(0.0)
        };
        // The direction of a very slow slip is mostly rounding.
        let near = if slides { near + n.abs() * (1e-6 / c.slip.length()).min(1.0) } else { near };
        out.number("CON-4", None, off, 0.0, near, "N");
        out.number("CON-5", None, n.min(0.0), 0.0, 0.0, "N");
        let size = world.shape(c.b).reach();
        out.number("CON-5", None, c.gap.min(0.0), 0.0, 1e-5 * size, "m");
    }
}
