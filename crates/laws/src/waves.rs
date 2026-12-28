//! Laws of oscillations and waves, checked while they run.
//! See docs/laws/oscillations-waves.md.

use crate::{Scope, Verdict, law};
use fs_core::V3;
use fs_core::math::{PI, TAU, atan2, cos, exp, sin};
use fs_waves::{Driven, End, Line, Room, Sheet, Speaker};

fn verdict(
    id: &str,
    scope: Scope,
    measured: Vec<f64>,
    expected: Vec<f64>,
    tolerance: f64,
    unit: &'static str,
) -> Verdict {
    Verdict { law: law(id).expect("in the catalogue"), scope, measured, expected, tolerance, unit }
}

fn no(reason: &str) -> Scope {
    Scope::DoesNotApply { reason: reason.into() }
}

// ---- a driven mass ----------------------------------------------------------

/// Position and velocity, long after the start, of a mass pushed by F₀ sin ωt.
pub fn steady(d: &Driven, t: f64) -> (f64, f64) {
    let w = TAU * d.frequency;
    // Solve for the parts in step with the push and a quarter turn behind it.
    let (gap, rub) = (d.k / d.mass - w * w, d.b * w / d.mass);
    let scale = d.push / d.mass / (gap * gap + rub * rub);
    let (a, b) = (scale * gap, -scale * rub);
    let (s, c) = (sin(d.turned(t)), cos(d.turned(t)));
    (a * s + b * c, w * (a * c - b * s))
}

pub fn steady_amplitude(d: &Driven) -> f64 {
    let w = TAU * d.frequency;
    let (gap, rub) = (d.k / d.mass - w * w, d.b * w / d.mass);
    d.push.abs() / d.mass / (gap * gap + rub * rub).sqrt()
}

/// The frequency of the push that gives the largest swing, if any does.
pub fn resonance(mass: f64, k: f64, b: f64) -> Option<f64> {
    let square = k / mass - b * b / (2.0 * mass * mass);
    (square > 0.0).then(|| square.sqrt() / TAU)
}

/// Free motion of the same mass after a time t, for any amount of drag.
fn free(d: &Driven, x: f64, u: f64, t: f64) -> (f64, f64) {
    let g = d.b / (2.0 * d.mass);
    let square = d.k / d.mass - g * g;
    // The solution that starts at 1 with slope 0, and at 0 with slope 1, if
    // there were no drag but a spring of strength `square`.
    let (c, s) = if square > 0.0 {
        let w = square.sqrt();
        (cos(w * t), sin(w * t) / w)
    } else if square < 0.0 {
        let w = (-square).sqrt();
        let (up, down) = (exp(w * t), exp(-w * t));
        ((up + down) / 2.0, (up - down) / (2.0 * w))
    } else {
        (1.0, t)
    };
    let (fade, slope) = (exp(-g * t), u + g * x);
    let y = x * c + slope * s;
    (fade * y, fade * (slope * c - square * x * s - g * y))
}

/// What a driven mass has done since `start`.
pub fn check_driven(start: &Driven, now: &Driven, accuracy: f64) -> Vec<Verdict> {
    let (t0, t1) = (start.time(), now.time());
    let w = TAU * now.frequency;
    let amplitude = steady_amplitude(now);
    let settled = steady(now, t1);
    let first = steady(start, t0);
    let left = free(start, start.x() - first.0, start.velocity() - first.1, t1 - t0);
    let measured = vec![now.x() - settled.0, (now.velocity() - settled.1) / w];
    // Leapfrog shifts the natural frequency by a small part, which counts for
    // more the sharper the resonance is.
    let own = (now.k / now.mass).sqrt();
    let sharp = if now.b > 0.0 { (own * now.mass / now.b).max(1.0) } else { 1.0 + own * t1 };
    let doubt = sharp * (own.max(w) * now.step_size()) * (own.max(w) * now.step_size()) / 12.0;
    let largest = amplitude + (start.x() - first.0).abs() + (start.velocity() - first.1).abs() / own;
    let tolerance = (accuracy + doubt) * largest;
    let gone = left.0.abs().max(left.1.abs() / w) <= tolerance / 2.0;
    let mut out = vec![if gone {
        verdict("OSC-5", Scope::Applies, measured, vec![0.0; 2], tolerance, "m")
    } else {
        let scope =
            no("This formula is for the steady swing that is left after a while. Here the wobble from the \
             start has not died away yet.");
        verdict("OSC-5", scope, measured, vec![left.0, left.1 / w], tolerance, "m")
    }];

    let energy = |d: &Driven| d.kinetic() + d.potential();
    let work = now.tally.work.get() - start.tally.work.get();
    let heat = now.tally.heat.get() - start.tally.heat.get();
    let change = energy(now) - energy(start);
    // From rest the first pushes move next to nothing, so what they are on the
    // way to counts too.
    let swing = 0.5 * now.k * amplitude * amplitude;
    let scale = energy(now).max(energy(start)).max(work.abs()).max(heat).max(swing);
    let step = own.max(w) * now.step_size();
    let tolerance = (accuracy + step * step / 6.0) * scale;
    out.push(verdict("ENE-1", Scope::Applies, vec![change + heat - work], vec![0.0], tolerance, "J"));
    let scope = if work.abs() <= tolerance {
        Scope::Applies
    } else {
        no("Energy stays the same only when none enters or leaves. Here something keeps pushing, which \
             adds or takes away energy.")
    };
    let expected = if work.abs() <= tolerance { 0.0 } else { work };
    out.push(verdict("ENE-2", scope, vec![change + heat], vec![expected], tolerance, "J"));
    out
}

// ---- a string or an air column ---------------------------------------------

/// Follows a line from the moment it is opened. Give it every step.
#[derive(Clone, Debug)]
pub struct LineBooks {
    energy: f64,
    work: f64,
    out: f64,
    heat: f64,
    /// Sum of energy times position, and what of it left at the far end.
    moment: f64,
    doubt: f64,
    largest: f64,
    /// Largest displacement so far, of the line and its parts together.
    tallest: f64,
    steps: u64,
    /// Energy moving right less that moving left, and all energy, over time.
    balance: f64,
    stay: f64,
    /// Both of these at the latest step.
    last: (f64, f64),
    parts: Option<[Line; 2]>,
    mode: Option<Mode>,
    joint: Option<Joint>,
}

/// A shape that the ends allow, and how far its swing has turned.
#[derive(Clone, Debug)]
struct Mode {
    /// Half waves that fit, times two, so odd numbers belong to one closed end.
    halves: u32,
    w: f64,
    last: (f64, f64),
    angle: f64,
}

/// Energy that reached and left the place where two strings meet.
#[derive(Clone, Debug)]
struct Joint {
    /// First cell of the second string.
    cell: usize,
    came: f64,
    back: f64,
    on: f64,
    /// From the other side.
    other: f64,
}

fn speed(l: &Line, cell: usize) -> f64 {
    let (w, t) = l.material(cell);
    (t / w).sqrt()
}

impl Mode {
    fn strongest(l: &Line) -> Option<Self> {
        let ideal = |e: End| matches!(e, End::Fixed | End::Free);
        let [a, b] = l.both_ends();
        if !(ideal(a) && ideal(b) && l.uniform() && l.linear()) || l.drag_per_length() > 0.0 {
            return None;
        }
        if l.buzzer.is_some() {
            return None;
        }
        // Waves shorter than a dozen cells are not worth following.
        let count = (l.cells() / 6) as u32;
        let modes = (1..=count).filter(|n| (n % 2 == 1) == (a != b));
        let w = |halves: u32| f64::from(halves) * PI / 2.0 / l.length() * speed(l, 0);
        let of = |halves| Self { halves, w: w(halves), last: Self::part(l, halves, w(halves)), angle: 0.0 };
        let size = |m: &Self| m.w * m.w * (m.last.0 * m.last.0 + m.last.1 * m.last.1);
        let best = modes.map(of).max_by(|a, b| size(a).total_cmp(&size(b)))?;
        (size(&best) > 0.0).then_some(best)
    }

    /// How much of this shape there is, and its velocity over w.
    fn part(l: &Line, halves: u32, w: f64) -> (f64, f64) {
        let k = f64::from(halves) * PI / 2.0 / l.length();
        let fixed = l.both_ends()[0] == End::Fixed;
        let (mut q, mut u) = (0.0, 0.0);
        for i in 0..=l.cells() {
            let x = k * l.x(i);
            let shape = if fixed { sin(x) } else { cos(x) };
            let share = if i == 0 || i == l.cells() { 0.5 } else { 1.0 };
            q += share * shape * l.y()[i];
            u += share * shape * l.u(i);
        }
        (q, u / w)
    }

    fn enter(&mut self, l: &Line) {
        let ((q0, u0), (q1, u1)) = (self.last, Self::part(l, self.halves, self.w));
        self.angle += atan2(q0 * -u1 + u0 * q1, q0 * q1 + u0 * u1);
        self.last = (q1, u1);
    }
}

impl LineBooks {
    pub fn open(l: &Line) -> Self {
        let (kinetic, stored) = l.energy();
        let cells = 1..l.cells();
        let changes: Vec<usize> = cells.filter(|&c| l.material(c) != l.material(c - 1)).collect();
        // Only a wave that is still wholly in the first string can be followed.
        let joint = |cell: usize| {
            let beyond: f64 = (cell..l.cells()).map(|c| l.power(c)).map(|p| p.0 + p.1).sum();
            let all: f64 = (0..l.cells()).map(|c| l.power(c)).map(|p| p.0 + p.1).sum();
            (l.linear() && beyond <= 1e-9 * all).then_some(Joint {
                cell,
                came: 0.0,
                back: 0.0,
                on: 0.0,
                other: 0.0,
            })
        };
        Self {
            energy: kinetic + stored,
            work: l.tally.work.get(),
            out: l.tally.out.get(),
            heat: l.tally.heat.get(),
            moment: l.energy_moment(),
            doubt: l.energy_doubt(),
            largest: kinetic + stored,
            tallest: 0.0,
            steps: 0,
            balance: 0.0,
            stay: 0.0,
            last: (l.balance(), kinetic + stored),
            parts: l.linear().then(|| l.split()),
            mode: Mode::strongest(l),
            joint: if let &[cell] = changes.as_slice() { joint(cell) } else { None },
        }
    }

    pub fn enter(&mut self, l: &Line) {
        self.steps += 1;
        let (h, (kinetic, stored)) = (l.step_size(), l.energy());
        self.largest = self.largest.max(kinetic + stored);
        let now = (l.balance(), kinetic + stored);
        self.balance += h * (self.last.0 + now.0) / 2.0;
        self.stay += h * (self.last.1 + now.1) / 2.0;
        self.last = now;
        if let Some([_, rest]) = &mut self.parts {
            rest.follow(l.both_ends());
        }
        for part in self.parts.iter_mut().flatten() {
            part.step();
        }
        let parts = self.parts.iter().flatten().map(|p| most(p.y())).sum::<f64>();
        self.tallest = self.tallest.max(most(l.y()) + parts);
        if let Some(m) = &mut self.mode {
            m.enter(l);
        }
        if let Some(j) = &mut self.joint {
            let (before, after) = (l.power(j.cell - 1), l.power(j.cell));
            j.came += h * before.0;
            j.back += h * before.1;
            j.on += h * after.0;
            j.other += h * after.1;
        }
    }

    pub fn check(&self, l: &Line, accuracy: f64) -> Vec<Verdict> {
        let mut out = vec![];
        self.speed(l, accuracy, &mut out);
        self.sum(l, &mut out);
        self.energy(l, accuracy, &mut out);
        self.joint(l, accuracy, &mut out);
        self.mode(l, accuracy, &mut out);
        out
    }

    /// Waves carry their energy along at v. So the middle of the energy moves at
    /// v times the share that goes right less the share that goes left.
    fn speed(&self, l: &Line, accuracy: f64, out: &mut Vec<Verdict>) {
        let ideal = |e: End| !matches!(e, End::Moved(_));
        let still = l.buzzer.is_none() && l.drag_per_length() == 0.0;
        // The left end is at x = 0, so whatever passes there adds nothing.
        let told = l.uniform() && l.linear() && still && ideal(l.both_ends()[1]);
        let both_open = l.both_ends() == [End::Open; 2];
        if !told || both_open || self.balance.abs() <= 0.05 * self.stay || self.stay == 0.0 {
            return;
        }
        let left = if l.both_ends()[1] == End::Open { l.tally.out.get() - self.out } else { 0.0 };
        let moved = l.energy_moment() - self.moment + left * l.length();
        let v = speed(l, 0);
        // What a hand puts in at the left end lands within the first cell.
        let hand = (l.tally.work.get() - self.work).abs() * l.dx();
        let doubt = self.doubt.max(l.energy_doubt()) * l.length() + hand;
        let tolerance = accuracy * v * self.stay / self.balance.abs() + doubt / self.balance.abs();
        out.push(verdict(
            "WAV-1",
            Scope::Applies,
            vec![moved / self.balance - v],
            vec![0.0],
            tolerance,
            "m/s",
        ));
    }

    fn sum(&self, l: &Line, out: &mut Vec<Verdict>) {
        let Some([a, b]) = &self.parts else { return };
        let both = a.y().iter().zip(b.y());
        let off = l.y().iter().zip(both).map(|(y, (a, b))| (y - a - b).abs()).fold(0.0, f64::max);
        let tolerance = rounding(self.steps) * self.tallest;
        out.push(verdict("WAV-2", Scope::Applies, vec![off], vec![0.0], tolerance, "m"));
    }

    fn energy(&self, l: &Line, accuracy: f64, out: &mut Vec<Verdict>) {
        let (kinetic, stored) = l.energy();
        let change = kinetic + stored - self.energy;
        let work = l.tally.work.get() - self.work;
        let left = l.tally.out.get() - self.out;
        let heat = l.tally.heat.get() - self.heat;
        let doubt = self.doubt.max(l.energy_doubt());
        // What the sources give in a period: at the start hardly anything has
        // moved yet, and then this says what counts as little.
        let hand = |side: usize| match l.both_ends()[side] {
            End::Moved(s) => {
                let (w, t) = l.material(side * (l.cells() - 1));
                let turn = TAU * s.frequency * s.amplitude;
                0.5 * (w * t).sqrt() * turn * turn / s.frequency
            }
            _ => 0.0,
        };
        let buzz = l.buzzer.map_or(0.0, |b| {
            let (w, t) = l.material(0);
            b.force * b.force / (4.0 * (w * t).sqrt()) / b.frequency
        });
        let largest = self.largest.max(hand(0)).max(hand(1)).max(buzz);
        out.extend(energy_verdicts(change, work, left, heat, largest, doubt, accuracy));
    }

    fn joint(&self, l: &Line, accuracy: f64, out: &mut Vec<Verdict>) {
        let Some(j) = &self.joint else { return };
        // All of the wave has reached the joint, and nothing can have come back
        // from the far end.
        let coming: f64 = (0..j.cell).map(|c| l.power(c).0).sum::<f64>() * l.dx() / speed(l, 0);
        let there_and_back = 2.0 * (l.length() - l.x(j.cell)) / speed(l, j.cell);
        let time = self.steps as f64 * l.step_size();
        let early = l.both_ends()[1] == End::Open || time < there_and_back;
        if j.came == 0.0 || coming > 1e-2 * accuracy * j.came || !early {
            return;
        }
        let z = |c| {
            let (w, t) = l.material(c);
            (w * t).sqrt()
        };
        let (a, b) = (z(j.cell - 1), z(j.cell));
        let r = (a - b) / (a + b) * ((a - b) / (a + b));
        let (back, on, t) = (j.back / j.came, j.on / j.came, 1.0 - r);
        out.push(verdict(
            "WAV-4",
            Scope::Applies,
            vec![back - r, on - t, j.other / j.came],
            vec![0.0; 3],
            5.0 * accuracy,
            "of the energy",
        ));
    }

    fn mode(&self, l: &Line, accuracy: f64, out: &mut Vec<Verdict>) {
        let Some(m) = &self.mode else { return };
        let time = self.steps as f64 * l.step_size();
        if m.angle.abs() < PI {
            return;
        }
        let f = m.w / TAU;
        // Waves on a grid lag by this part, or less.
        let k = m.w / speed(l, 0) * l.dx();
        let step = m.w * l.step_size();
        let tolerance = f * (accuracy + k * k / 24.0 + step * step / 4.0);
        let found = m.angle.abs() / TAU / time;
        out.push(verdict("WAV-5", Scope::Applies, vec![found - f], vec![0.0], tolerance, "Hz"));
    }
}

fn most(y: &[f64]) -> f64 {
    y.iter().fold(0.0, |m, y| m.max(y.abs()))
}

/// Rounding in a sum over neighbours, step after step. Errors spread as waves
/// do, so they pile up no faster than the steps.
fn rounding(steps: u64) -> f64 {
    4.0 * f64::EPSILON * (steps + 8) as f64
}

fn energy_verdicts(
    change: f64,
    work: f64,
    left: f64,
    heat: f64,
    largest: f64,
    doubt: f64,
    accuracy: f64,
) -> Vec<Verdict> {
    let scale = largest.max(work.abs()).max(left).max(heat);
    let tolerance = accuracy * scale + 2.0 * doubt;
    let measured = change + left - work;
    let absorbed = heat > tolerance;
    let scope = if absorbed {
        no("A wave keeps its energy only when nothing soaks it up. Here drag slowly turns the wave into \
             heat.")
    } else {
        Scope::Applies
    };
    let expected = if absorbed { -heat } else { 0.0 };
    vec![
        verdict("WAV-3", scope, vec![measured], vec![expected], tolerance, "J"),
        verdict("ENE-1", Scope::Applies, vec![measured + heat], vec![0.0], tolerance, "J"),
    ]
}

// ---- sound in a room ---------------------------------------------------------

/// Follows a room from the moment it is opened.
#[derive(Clone, Debug)]
pub struct RoomBooks {
    energy: f64,
    work: f64,
    out: f64,
    doubt: f64,
    largest: f64,
    step: u64,
    /// The sound of what there was and of each speaker alone.
    parts: Vec<Sheet>,
}

impl RoomBooks {
    /// With `parts`, every speaker also plays in a silent copy of the room, and
    /// what was there already goes on in another. That is as much work again for
    /// each of them.
    pub fn open(s: &Sheet, parts: bool) -> Self {
        let (kinetic, stored) = s.energy();
        let mut copies = vec![];
        if parts {
            let count = s.room().speakers.len();
            copies.extend((0..count).map(|i| {
                s.quiet(|r| {
                    let one = r.speakers[i];
                    r.speakers = vec![one];
                })
            }));
            if kinetic + stored > 0.0 {
                let mut old = s.clone();
                old.ears.clear();
                old.change(|r| r.speakers.clear());
                copies.push(old);
            }
        }
        Self {
            energy: kinetic + stored,
            work: s.tally.work.get(),
            out: s.tally.out.get(),
            doubt: s.energy_doubt(),
            largest: kinetic + stored,
            step: s.step_number(),
            parts: copies,
        }
    }

    /// Give it every step.
    pub fn enter(&mut self) {
        self.parts.iter_mut().for_each(Sheet::step);
    }

    pub fn check(&self, s: &Sheet, accuracy: f64) -> Vec<Verdict> {
        let mut out = vec![];
        if !self.parts.is_empty() {
            let cells = 0..s.cells()[0] * s.cells()[1];
            let (mut off, mut size) = (0.0f64, 0.0f64);
            for c in cells {
                let each = self.parts.iter().map(|p| p.pressure(c));
                off = off.max((s.pressure(c) - each.clone().sum::<f64>()).abs());
                size = size.max(s.pressure(c).abs() + each.map(f64::abs).sum::<f64>());
            }
            let tolerance = rounding(s.step_number() - self.step) * size;
            out.push(verdict("WAV-2", Scope::Applies, vec![off], vec![0.0], tolerance, "Pa"));
        }
        let (kinetic, stored) = s.energy();
        let energy = kinetic + stored;
        let work = s.tally.work.get() - self.work;
        let left = s.tally.out.get() - self.out;
        let doubt = self.doubt.max(s.energy_doubt());
        // What a speaker gives in a period, as for a line.
        let air = s.room().air;
        let one = |s: &Speaker| air.density * TAU * s.flow * s.flow / 8.0;
        let given = s.room().speakers.iter().map(one).sum();
        let largest = self.largest.max(energy).max(given);
        out.extend(energy_verdicts(energy - self.energy, work, left, 0.0, largest, doubt, accuracy));
        out.extend(doppler(s, accuracy));
        out
    }
}

/// When the sound that arrives at `r` at time t was sent. A source slower than
/// sound sends it once. For a faster one this is the last time before t, if the
/// sound has arrived at all.
fn sent(s: &Speaker, v: f64, r: V3, t: f64) -> Option<f64> {
    // |r − x(t − d)| = vd, solved for the delay d.
    let (gap, u) = (r - s.at(t), s.velocity);
    let (a, b, c) = (v * v - u.length_squared(), gap.dot(u), gap.length_squared());
    let root = b * b + a * c;
    if root < 0.0 {
        return None;
    }
    // (v² − u²)d² − 2(gap·u)d − gap² = 0, in a form that is good for u = v.
    let delays = if a > 0.0 {
        vec![(b + root.sqrt()) / a]
    } else {
        vec![c / (root.sqrt() - b), (b - root.sqrt()) / a]
    };
    delays.into_iter().filter(|d| *d >= 0.0 && t - d >= 0.0).map(|d| t - d).reduce(f64::max)
}

/// Whether sound goes straight from the source to everyone who listens.
fn plain(room: &Room) -> bool {
    room.walls.is_empty() && room.pockets.is_empty() && !room.closed && room.speakers.len() == 1
}

/// What each listener heard against the time at which it was sent. That is the
/// Doppler formula for any direction; along a line it becomes Eq. 16.46.
fn doppler(s: &Sheet, accuracy: f64) -> Vec<Verdict> {
    let room = s.room();
    if s.ears.is_empty() || !plain(room) {
        return vec![];
    }
    let (source, v) = (&room.speakers[0], room.air.speed());
    let f = source.frequency;
    if source.velocity.length() >= v {
        return ahead(s, source, v);
    }
    let (mut measured, mut expected, mut tolerance) = (vec![], vec![], 0.0f64);
    let mut light = vec![];
    for ear in s.ears.iter().filter(|e| e.velocity.length() < v) {
        let Some((count, from, to)) = ear.periods() else { continue };
        let (Some(a), Some(b)) = (sent(source, v, ear.at(from), from), sent(source, v, ear.at(to), to))
        else {
            continue;
        };
        let span = to - from;
        let (heard, should) = (count / span, f * (b - a) / span);
        // Waves on the grid are a little slow, and shorter ones more so. The
        // source then follows its own waves more closely, which adds to it.
        let ahead = 1.0 - source.velocity.length() / v;
        let lag = (1.0 - s.grid_lag(f / ahead)).abs() / ahead;
        let way = v * ((to - b) - (from - a)).abs();
        let doubt = 1.25 * f * way / v / span * lag;
        // When a crossing falls is known to about a hundredth of a period.
        tolerance = tolerance.max(accuracy * should + doubt + 0.01 / span);
        measured.push(heard - should);
        // With light only the speed at which they close in would count.
        let gap = |t: f64| (ear.at(t) - source.at(t)).length();
        let closing = (gap(from) - gap(to)) / span / v;
        if closing.abs() < 1.0 && closing.abs() > 0.05 {
            let seen = f * ((1.0 + closing) / (1.0 - closing)).sqrt();
            light.push((heard - seen, should - seen));
        }
        expected.push(0.0);
    }
    if measured.is_empty() {
        return vec![];
    }
    let mut out = vec![verdict("WAV-6", Scope::Applies, measured, expected, tolerance, "Hz")];
    if !light.is_empty() {
        let (measured, expected) = light.into_iter().unzip();
        let scope =
            no("This formula is for light, which needs nothing to travel through. Here the wave is sound, \
             which travels through air, so it matters whether the source or the listener moves through \
             that air.");
        out.push(verdict("WAV-7", scope, measured, expected, tolerance, "Hz"));
    }
    out
}

/// A source faster than its sound: whoever it has not passed yet hears nothing,
/// although the formula gives a frequency.
fn ahead(s: &Sheet, source: &Speaker, v: f64) -> Vec<Verdict> {
    let t = s.time();
    // How loud the source is nearby, to tell silence from sound.
    let near = s.room().air.density * TAU * source.frequency * source.flow / 4.0;
    // The source has a size, so its sound sets out a little early.
    let early = 2.0 * source.radius / v;
    let quiet = s.ears.iter().filter(|e| sent(source, v, e.at(t + early), t + early).is_none());
    let heard: Vec<f64> = quiet.map(|e| e.loudest() / near).collect();
    if heard.is_empty() {
        return vec![];
    }
    let formula = source.frequency * v / (v - source.velocity.length());
    let scope =
        no("This formula is for a source slower than its own waves. Here it outruns its sound, which piles \
         up into a cone behind it. Whoever the cone has not reached hears nothing.");
    let measured = heard.iter().map(|h| if *h < 0.01 { -formula } else { 0.0 }).collect();
    let tolerance = 1e-9 * formula.abs();
    vec![verdict("WAV-6", scope, measured, vec![-formula; heard.len()], tolerance, "Hz")]
}
