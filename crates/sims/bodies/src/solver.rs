//! Finds the impulses of contacts that act together, and of joints with them.
//! See docs/engine/contact.md.
//!
//! Two methods take turns. Going over the contacts one by one finds which of
//! them press, stick and slide. Given that, the impulses follow from a set of
//! linear equations. A tall stack would need many thousands of rounds of the
//! first alone.

use crate::force::End;
use crate::joint::{Joint, Start};
use crate::touch::{FLAT, Feature, Pace, swing};
use crate::world::World;
use fs_core::V3;
use fs_core::math::{cross_z, spin_cross};

/// Solved until surfaces move by less than this fraction of the speeds at play.
const TIGHT: f64 = 1e-13;
/// Good enough when rounding allows no better.
const LOOSE: f64 = 1e-9;
/// Rounds before the equations are solved, and between solutions.
const ROUNDS: usize = 6;
const MOST_ROUNDS: usize = 3000;
/// After this many, an answer within the loose limit will do.
const ENOUGH: usize = 120;

/// A contact while it is being solved.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub f: Feature,
    /// Along the normal, towards a, and along the surface.
    pub n: V3,
    pub t: V3,
    pub arm_a: V3,
    pub arm_b: V3,
    /// Change in relative speed for a unit impulse along n and t.
    pub ease_n: f64,
    pub ease_t: f64,
    pub jn: f64,
    pub jt: f64,
    pub stuck: bool,
    /// Approach speed at which this counts as an impact.
    pub limit: f64,
    /// Speed of opening that the solver must reach.
    pub target: f64,
}

#[derive(Clone, Copy)]
pub(crate) enum Stage {
    /// No gap may close during a drift of this length.
    Place(f64),
    /// No surfaces may approach now.
    Pace,
}

/// Mean velocity of a point of a body over a drift. On something round the
/// point that touches is a new one at every moment.
pub(crate) fn mean(pace: Pace, arm: V3, rolls: bool, span: f64, back: bool) -> V3 {
    if rolls || span == 0.0 || pace.1 == 0.0 {
        return pace.0 + spin_cross(pace.1, arm);
    }
    let turned = if back { -swing(arm, -pace.1 * span) } else { swing(arm, pace.1 * span) };
    pace.0 + turned / span
}

impl Held {
    fn ends(&self) -> [(End, V3, f64); 2] {
        [(End::Body(self.f.a), self.arm_a, 1.0), (self.f.b, self.arm_b, -1.0)]
    }

    /// Friction's limit. `rough` weakens it.
    fn most(&self, rough: f64, bugs: Bugs) -> f64 {
        let s = self.f.surface;
        let mu = if self.stuck && !bugs.weak { s.stick } else { s.slide };
        if bugs.glue { f64::INFINITY } else { rough * mu * self.jn.max(0.0) }
    }
}

#[derive(Clone, Copy, Default)]
struct Bugs {
    weak: bool,
    glue: bool,
    pull: bool,
}

/// One unknown: an impulse, and the speed it must bring to zero.
struct Unknown {
    of: Of,
    ends: [(End, V3, f64); 2],
    /// Direction of the impulse, and of the speed.
    push: V3,
    along: V3,
    miss: f64,
}

#[derive(Clone, Copy)]
enum Of {
    /// The push of a contact, and its friction if that holds.
    Press(usize),
    Grip(usize),
    Joint(usize),
}

impl World {
    fn nudge(&mut self, k: &Held, j: V3) {
        for (end, arm, sign) in k.ends() {
            if let End::Body(i) = end {
                let b = &mut self.bodies[i];
                b.p += j * sign;
                if b.inertia > 0.0 {
                    b.spin += cross_z(arm, j * sign);
                }
            }
        }
    }

    /// How everything will move once the solved impulses are applied.
    pub(crate) fn paces_after(&self, held: &[Held]) -> Vec<Pace> {
        let mut paces = self.paces();
        for k in held {
            let j = k.n * k.jn + k.t * k.jt;
            for (end, arm, sign) in k.ends() {
                if let End::Body(i) = end {
                    let b = &self.bodies[i];
                    paces[i].0 += j * (sign / b.mass);
                    if b.inertia > 0.0 {
                        paces[i].1 += cross_z(arm, j * sign) / b.inertia;
                    }
                }
            }
        }
        paces
    }

    /// Speeds of opening and slip, over the stage's drift or now.
    fn speeds(&self, k: &Held, stage: Stage) -> (f64, f64) {
        let (a, b) = (self.pace_of(End::Body(k.f.a)), self.pace_of(k.f.b));
        match stage {
            Stage::Place(h) => {
                let slip =
                    mean(a, k.arm_a, k.f.rolls_a(), h, false) - mean(b, k.arm_b, k.f.rolls_b(), h, false);
                (k.f.gap_change(a, b, h) / h, slip.dot(k.t))
            }
            Stage::Pace => {
                let u = a.0 - b.0 + spin_cross(a.1, k.arm_a) - spin_cross(b.1, k.arm_b);
                (u.dot(k.n), u.dot(k.t))
            }
        }
    }

    /// Find impulses so that surfaces do not pass through each other, contact
    /// only pushes, and friction stays within its limit. Leaves momenta as they
    /// were: the totals are in `held`, and are applied when they are recorded.
    pub(crate) fn solve(&mut self, held: &mut [Held], stage: Stage, joints: &[Joint], rough: f64) {
        if held.is_empty() {
            match stage {
                Stage::Place(h) => self.hold_positions(h),
                Stage::Pace => self.settle_joints(),
            }
            return;
        }
        let start = self.start_joints(matches!(stage, Stage::Pace));
        let bugs = self.solver_bugs();
        // Nothing can be told apart below rounding.
        let (mut scale, mut noise) = (0.0f64, 0.0f64);
        for k in held.iter() {
            let (a, b) = (self.pace_of(End::Body(k.f.a)), self.pace_of(k.f.b));
            let (ta, tb) = (spin_cross(a.1, k.arm_a), spin_cross(b.1, k.arm_b));
            let u = a.0 - b.0 + (ta - tb);
            scale = scale.max(u.length() + k.target.abs() + k.jn.abs() * k.ease_n);
            noise = noise.max(a.0.length() + b.0.length() + ta.length() + tb.length());
        }
        let least = TIGHT * scale + 16.0 * f64::EPSILON * noise;
        // A shape held in more ways than it can move may ask for things that
        // disagree by as much as places are known, or as round ground bends
        // under a block. No push can settle that.
        let mut slack = LOOSE * scale + 1e3 * least;
        for k in held.iter() {
            if let Stage::Place(h) = stage {
                slack = slack.max(k.f.slop / h);
            }
            // Two faces that overlap a little are not quite parallel.
            let tilt = 4.0 * (k.f.gap.abs() + k.f.slop) / k.arm_a.length().max(k.arm_b.length());
            slack = slack.max(tilt * scale);
            let bend = k.f.curve() * k.arm_a.length();
            if bend < 1.0 / FLAT {
                slack = slack.max(bend * scale);
            }
        }
        for k in held.iter() {
            self.nudge(k, k.n * k.jn + k.t * k.jt);
        }
        let mut rounds = 0;
        // A jump can keep undoing what the rounds find when a touch is about to
        // open or slip. Each one that gains little is followed by more rounds.
        let (mut before, mut wait, mut waits) = (f64::INFINITY, 0u32, 0u32);
        loop {
            let mut worst = f64::INFINITY;
            for _ in 0..ROUNDS {
                rounds += 1;
                let loose = match stage {
                    Stage::Place(h) => self.place_round(joints, h, &start),
                    Stage::Pace => self.pace_round(joints, noise, &start),
                };
                worst =
                    (loose / (10.0 * crate::joint::TIGHT)).max(self.round(held, stage, rough, bugs) / least);
                if worst <= 1.0 {
                    break;
                }
            }
            if worst <= 1.0 {
                if self.let_go(held, stage, rough, bugs, 1e-9 * scale + 100.0 * least) {
                    continue;
                }
                break;
            }
            if rounds >= ENOUGH && worst * least <= slack {
                if self.let_go(held, stage, rough, bugs, 100.0 * slack) && rounds < 2 * MOST_ROUNDS {
                    continue;
                }
                break;
            }
            if rounds >= MOST_ROUNDS {
                break;
            }
            if waits > 0 {
                waits -= 1;
                continue;
            }
            if worst > 0.1 * before {
                wait = (2 * wait + 1).min(63);
                waits = wait;
            }
            before = worst;
            self.jump(held, stage, joints, &start, rough, bugs);
        }
        self.finish_joints(&start);
    }

    /// Go over the contacts once. Returns the largest change in speed.
    fn round(&mut self, held: &mut [Held], stage: Stage, rough: f64, bugs: Bugs) -> f64 {
        let mut worst = 0.0f64;
        for k in held.iter_mut() {
            let mut jn = k.jn - (self.speeds(k, stage).0 - k.target) / k.ease_n;
            if !bugs.pull {
                jn = jn.max(0.0);
            }
            let change = jn - k.jn;
            self.nudge(k, k.n * change);
            k.jn = jn;
            worst = worst.max(change.abs() * k.ease_n);

            let most = k.most(rough, bugs);
            if most == 0.0 && k.jt == 0.0 {
                continue;
            }
            let jt = (k.jt - self.speeds(k, stage).1 / k.ease_t).clamp(-most, most);
            let change = jt - k.jt;
            self.nudge(k, k.t * change);
            k.jt = jt;
            worst = worst.max(change.abs() * k.ease_t);
        }
        worst
    }

    /// Contacts whose static friction was not enough start to slide.
    fn let_go(&self, held: &mut [Held], stage: Stage, rough: f64, bugs: Bugs, still: f64) -> bool {
        let mut any = false;
        for k in held.iter_mut().filter(|k| k.stuck) {
            let most = k.most(rough, bugs);
            let pressed = k.jn > 0.0 || k.jt != 0.0;
            if pressed && k.jt.abs() >= most * (1.0 - 1e-9) && self.speeds(k, stage).1.abs() > still {
                k.stuck = false;
                any = true;
            }
        }
        any
    }

    /// Take the contacts that press, stick and slide now to be the right ones,
    /// and solve for all their impulses and those of joints at once. Goes towards the answer only
    /// until one of them would change.
    fn jump(
        &mut self,
        held: &mut [Held],
        stage: Stage,
        joints: &[Joint],
        start: &Start,
        rough: f64,
        bugs: Bugs,
    ) {
        let mut unknowns: Vec<Unknown> = vec![];
        for (contact, k) in held.iter().enumerate().filter(|(_, k)| k.jn != 0.0) {
            let (opening, slip) = self.speeds(k, stage);
            let most = k.most(rough, bugs);
            let slides = k.jt.abs() >= most * (1.0 - 1e-12);
            // Friction at its limit grows with the push.
            let push = if slides && most > 0.0 { k.n + k.t * (k.jt / k.jn) } else { k.n };
            let (ends, of) = (k.ends(), Of::Press(contact));
            unknowns.push(Unknown { of, ends, push, along: k.n, miss: k.target - opening });
            if !slides {
                unknowns.push(Unknown { of: Of::Grip(contact), ends, push: k.t, along: k.t, miss: -slip });
            }
        }
        let drift = if let Stage::Place(h) = stage { Some(h) } else { None };
        for (i, j) in joints.iter().enumerate() {
            for (push, along, miss) in self.joint_miss(j, drift).into_iter().flatten() {
                unknowns.push(Unknown { of: Of::Joint(i), ends: j.ends(), push, along, miss });
            }
        }
        let n = unknowns.len();
        // Rows are speeds, columns are impulses, and the last column is wanted.
        let mut m = vec![vec![0.0; n + 1]; n];
        for (row, r) in m.iter_mut().zip(&unknowns) {
            for (x, c) in row.iter_mut().zip(&unknowns) {
                *x = self.response(r, c);
            }
            row[n] = r.miss;
        }
        let step = eliminate(m);
        let mut part = 1.0f64;
        let mut next: Vec<(f64, f64)> = held.iter().map(|k| (k.jn, k.jt)).collect();
        for (u, &d) in unknowns.iter().zip(&step) {
            match u.of {
                Of::Press(i) => {
                    next[i].0 += d;
                    next[i].1 += d * u.push.dot(held[i].t);
                }
                Of::Grip(i) => next[i].1 += d,
                Of::Joint(_) => {}
            }
        }
        for (k, to) in held.iter().zip(&next) {
            if to.0 < 0.0 && !bugs.pull {
                part = part.min(k.jn / (k.jn - to.0));
            }
        }
        for (k, to) in held.iter().zip(&next) {
            let limit = |jn: f64| k.most(rough, bugs) / k.jn.max(f64::MIN_POSITIVE) * jn;
            if bugs.glue || k.jn <= 0.0 || to.1.abs() <= limit(to.0) * (1.0 + 1e-12) {
                continue;
            }
            // |jt + s dt| = μ (jn + s dn)
            let sign = to.1.signum();
            let (room, close) = (limit(k.jn) - sign * k.jt, sign * (to.1 - k.jt) - limit(to.0 - k.jn));
            if close > 0.0 && room >= 0.0 {
                part = part.min(room / close);
            }
        }
        if !part.is_finite() || step.iter().any(|x| !x.is_finite()) {
            return;
        }
        for (u, d) in unknowns.iter().zip(step) {
            if let Of::Joint(i) = u.of {
                self.pull(&joints[i], u.push * (d * part), start);
            }
        }
        for (k, to) in held.iter_mut().zip(next) {
            let (dn, dt) = ((to.0 - k.jn) * part, (to.1 - k.jt) * part);
            self.nudge(k, k.n * dn + k.t * dt);
            k.jn = if bugs.pull { k.jn + dn } else { (k.jn + dn).max(0.0) };
            k.jt += dt;
        }
    }

    pub(crate) fn jump_joints(&mut self, stage: Stage, joints: &[Joint], start: &Start) {
        self.jump(&mut [], stage, joints, start, 1.0, Bugs::default());
    }

    /// Relative speed that `row` looks at for a unit impulse of `column`.
    fn response(&self, row: &Unknown, column: &Unknown) -> f64 {
        let (d, e) = (row.along, column.push);
        let mut sum = 0.0;
        for (p, arm_p, sign_p) in row.ends {
            for (q, arm_q, sign_q) in column.ends {
                if let (End::Body(i), End::Body(j)) = (p, q)
                    && i == j
                {
                    let b = &self.bodies[i];
                    let turning =
                        if b.inertia > 0.0 { cross_z(arm_p, d) * cross_z(arm_q, e) / b.inertia } else { 0.0 };
                    sum += sign_p * sign_q * (d.dot(e) / b.mass + turning);
                }
            }
        }
        sum
    }

    fn solver_bugs(&self) -> Bugs {
        #[cfg(feature = "sabotage")]
        {
            use crate::step::Sabotage;
            let is = |s| self.sabotage == Some(s);
            Bugs { weak: is(Sabotage::WeakGrip), glue: is(Sabotage::Glue), pull: is(Sabotage::Sticky) }
        }
        #[cfg(not(feature = "sabotage"))]
        Bugs::default()
    }
}

/// Solve linear equations by elimination, choosing the largest pivot left. A
/// rigid body on more points than it needs has many answers: impulses that make
/// no difference are left unchanged.
fn eliminate(mut m: Vec<Vec<f64>>) -> Vec<f64> {
    let n = m.len();
    let mut columns: Vec<usize> = (0..n).collect();
    let mut first = 0.0;
    let mut rank = 0;
    for k in 0..n {
        let (mut best, mut at) = (0.0, (k, k));
        for (i, row) in m.iter().enumerate().skip(k) {
            for (j, x) in row[..n].iter().enumerate().skip(k) {
                if x.abs() > best {
                    (best, at) = (x.abs(), (i, j));
                }
            }
        }
        if k == 0 {
            first = best;
        }
        if best <= 1e-11 * first || best == 0.0 {
            break;
        }
        m.swap(k, at.0);
        columns.swap(k, at.1);
        for row in &mut m {
            row.swap(k, at.1);
        }
        let (above, below) = m.split_at_mut(k + 1);
        let pivot = &above[k];
        for row in below {
            let factor = row[k] / pivot[k];
            if factor != 0.0 {
                for (x, p) in row[k..].iter_mut().zip(&pivot[k..]) {
                    *x -= factor * p;
                }
            }
        }
        rank = k + 1;
    }
    let mut out = vec![0.0; n];
    for k in (0..rank).rev() {
        let known: f64 = (k + 1..rank).map(|j| m[k][j] * out[columns[j]]).sum();
        out[columns[k]] = (m[k][n] - known) / m[k][k];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elimination_solves_and_survives_spare_unknowns() {
        let x = eliminate(vec![vec![2.0, 1.0, 3.0], vec![1.0, 3.0, 5.0]]);
        assert!((x[0] - 0.8).abs() < 1e-15 && (x[1] - 1.4).abs() < 1e-15);
        // Two supports share one load. Any split will do.
        let x = eliminate(vec![vec![1.0, 1.0, 4.0], vec![1.0, 1.0, 4.0]]);
        assert_eq!(x[0] + x[1], 4.0);
    }
}
