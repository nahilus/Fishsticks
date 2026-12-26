//! Finds the impulses of everything that touches or is pinned, together.
//! See docs/engine/contact.md.
//!
//! Going over the contacts one by one finds which of them press, stick and
//! slide. Given that, the impulses follow from a set of linear equations. The two
//! take turns, because a stack would need thousands of rounds of the first.

use fs_core::{V3, v3};
use glam::DMat3;

/// Solved until surfaces move by less than this fraction of the speeds at play.
const TIGHT: f64 = 1e-13;
/// Good enough when going on does not help: dry friction between rigid solids
/// does not always have an exact answer.
pub(crate) const FAIR: f64 = 1e-5;
/// The same in m/s, for what hardly moves: a hair's width in a minute.
pub(crate) const CREEP: f64 = 1e-6;
const ROUNDS: usize = 6;
const PASSES: usize = 6;
/// How much of a step is tried when all of it is too much.
const PARTLY: [f64; 5] = [0.5, 0.25, 0.1, 0.03, 0.01];
const LONGEST: usize = 4000;
/// The same, once the answer is fair.
const NEARLY: usize = 48;
/// Rounds without getting twice as close before the best so far has to do.
const IDLE: usize = 12;

/// How something moves, and how easily it is moved.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Motion {
    pub v: V3,
    pub w: V3,
    /// 1/m and I⁻¹. Both are zero for what is fixed to the ground.
    pub light: f64,
    pub ease: DMat3,
}

/// At rest, and not to be moved. A matrix is not zero by default.
impl Default for Motion {
    fn default() -> Self {
        Self { v: V3::ZERO, w: V3::ZERO, light: 0.0, ease: DMat3::ZERO }
    }
}

impl Motion {
    pub fn at(&self, arm: V3) -> V3 {
        self.v + self.w.cross(arm)
    }

    fn push(&mut self, j: V3, arm: V3) {
        self.v += j * self.light;
        self.w += self.ease * arm.cross(j);
    }
}

/// One place where two things push on each other.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    /// `None` is the ground, or a fixed point.
    pub a: Option<usize>,
    pub b: Option<usize>,
    pub arm_a: V3,
    pub arm_b: V3,
    /// From `a` to `b`. Zero for a pin, which holds in every direction.
    pub normal: V3,
    /// How `b` is to move relative to `a` here: exactly so for a pin, and at
    /// least so along the normal for a contact.
    pub target: V3,
    pub stick: f64,
    pub slide: f64,
    /// Nothing slides here yet, so the larger friction limit counts.
    pub grips: bool,
    /// The impulse on `b`. It starts as a guess.
    pub j: V3,
}

impl Row {
    fn is_pin(&self) -> bool {
        self.normal == V3::ZERO
    }

    pub fn motion(&self, all: &[Motion]) -> V3 {
        let of = |i: Option<usize>, arm| i.map_or(V3::ZERO, |i| all[i].at(arm));
        of(self.b, self.arm_b) - of(self.a, self.arm_a)
    }

    pub fn push(&self, all: &mut [Motion], j: V3) {
        if let Some(b) = self.b {
            all[b].push(j, self.arm_b);
        }
        if let Some(a) = self.a {
            all[a].push(-j, self.arm_a);
        }
    }

    /// Change in relative velocity here from a unit impulse `c` at `other`.
    fn answer(&self, all: &[Motion], other: &Row, c: V3) -> V3 {
        let mut u = V3::ZERO;
        for (i, arm, sign) in [(self.a, self.arm_a, -1.0), (self.b, self.arm_b, 1.0)] {
            let Some(i) = i else { continue };
            for (k, lever, push) in [(other.a, other.arm_a, -1.0), (other.b, other.arm_b, 1.0)] {
                if k == Some(i) {
                    let m = &all[i];
                    u += (c * m.light + (m.ease * lever.cross(c)).cross(arm)) * (sign * push);
                }
            }
        }
        u
    }

    fn limit(&self) -> f64 {
        if self.grips { self.stick.max(self.slide) } else { self.slide }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Open,
    Stuck,
    /// Sliding; friction acts along this direction.
    Slides(V3),
}

struct Ease {
    /// Velocity for an impulse, and back.
    whole: DMat3,
    back: DMat3,
    along: f64,
    across: f64,
}

/// What the solver found.
pub(crate) struct Outcome {
    pub solved: bool,
}

/// Change `j` of every row, and the motion with it, until all are content.
/// Solids that nothing connects, other than the ground, are solved apart.
pub(crate) fn solve(all: &mut [Motion], rows: &mut [Row]) -> Outcome {
    let mut group: Vec<usize> = (0..all.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    let moves = |all: &[Motion], i: Option<usize>| i.filter(|&i| all[i].light > 0.0);
    for r in rows.iter() {
        if let (Some(a), Some(b)) = (moves(all, r.a), moves(all, r.b)) {
            let (a, b) = (root(&mut group, a), root(&mut group, b));
            group[a.max(b)] = a.min(b);
        }
    }
    let of: Vec<usize> = rows
        .iter()
        .map(|r| moves(all, r.b).or(moves(all, r.a)).map_or(usize::MAX, |i| root(&mut group, i)))
        .collect();
    let mut groups = of.clone();
    groups.sort_unstable();
    groups.dedup();
    let mut solved = true;
    for g in groups {
        // Numbered anew, so that the rest costs nothing.
        let which: Vec<usize> = (0..rows.len()).filter(|&k| of[k] == g).collect();
        let mut members: Vec<usize> = which.iter().flat_map(|&k| [rows[k].a, rows[k].b]).flatten().collect();
        members.sort_unstable();
        members.dedup();
        let place = |i: Option<usize>| i.map(|i| members.binary_search(&i).expect("it is a member"));
        let mut own: Vec<Motion> = members.iter().map(|&i| all[i]).collect();
        let mut part: Vec<Row> = which
            .iter()
            .map(|&k| Row { a: place(rows[k].a), b: place(rows[k].b), ..rows[k].clone() })
            .collect();
        solved &= group_solve(&mut own, &mut part).solved;
        members.iter().zip(own).for_each(|(&i, m)| all[i] = m);
        for (&k, r) in which.iter().zip(part) {
            (rows[k].j, rows[k].grips) = (r.j, r.grips);
        }
    }
    Outcome { solved }
}

fn group_solve(all: &mut [Motion], rows: &mut [Row]) -> Outcome {
    let start = all.to_vec();
    if attempt(all, rows).solved {
        return Outcome { solved: true };
    }
    // Rigid solids with dry friction do not always have an answer. Without
    // friction there always is one, so that is used, and said to be amiss.
    all.copy_from_slice(&start);
    let grip: Vec<(f64, f64)> = rows.iter().map(|r| (r.stick, r.slide)).collect();
    for r in rows.iter_mut() {
        (r.stick, r.slide, r.j) = (0.0, 0.0, V3::ZERO);
    }
    attempt(all, rows);
    for (r, g) in rows.iter_mut().zip(grip) {
        (r.stick, r.slide) = g;
    }
    Outcome { solved: false }
}

fn attempt(all: &mut [Motion], rows: &mut [Row]) -> Outcome {
    if rows.is_empty() {
        return Outcome { solved: true };
    }
    let ease: Vec<Ease> = rows
        .iter()
        .map(|r| {
            let whole =
                DMat3::from_cols(r.answer(all, r, V3::X), r.answer(all, r, V3::Y), r.answer(all, r, V3::Z));
            let along = r.normal.dot(whole * r.normal);
            let trace = whole.x_axis.x + whole.y_axis.y + whole.z_axis.z;
            Ease { whole, back: whole.inverse(), along, across: trace - along }
        })
        .collect();
    let fastest = rows.iter().fold(0.0_f64, |m, r| {
        let speed = |i: Option<usize>, arm: V3| {
            i.map_or(0.0, |i| all[i].v.length() + all[i].w.length() * arm.length())
        };
        m.max(speed(r.a, r.arm_a)).max(speed(r.b, r.arm_b)).max(r.target.length())
    });
    let tight = TIGHT * fastest + 1e-15;
    let fair = FAIR * fastest + CREEP;
    for r in rows.iter() {
        r.push(all, r.j);
    }
    let mut solved = false;
    // Each time around, contacts that turn out to slide lose their firmer grip.
    for _ in 0..=rows.len() {
        let mut best = (f64::INFINITY, all.to_vec(), rows.iter().map(|r| r.j).collect::<Vec<V3>>());
        let (mut idle, mut rounds) = (0, ROUNDS);
        loop {
            for _ in 0..rounds {
                for (r, e) in rows.iter_mut().zip(&ease) {
                    relax(all, r, e);
                }
            }
            let mut off = worst(all, rows, &ease);
            if off > tight {
                let before: Vec<V3> = rows.iter().map(|r| r.j).collect();
                let motion = all.to_vec();
                direct(all, rows, &ease, tight);
                let then = worst(all, rows, &ease);
                if then < off {
                    off = then;
                } else {
                    // Too far, but perhaps the right way: part of it may help.
                    let there: Vec<(V3, V3)> = all.iter().map(|m| (m.v, m.w)).collect();
                    let aim: Vec<V3> = rows.iter().map(|r| r.j).collect();
                    let take = |t: f64, all: &mut [Motion], rows: &mut [Row]| {
                        for ((m, a), b) in all.iter_mut().zip(&motion).zip(&there) {
                            (m.v, m.w) = (a.v + (b.0 - a.v) * t, a.w + (b.1 - a.w) * t);
                        }
                        rows.iter_mut()
                            .zip(before.iter().zip(&aim))
                            .for_each(|(r, (a, b))| r.j = *a + (*b - *a) * t);
                    };
                    let mut part = (off, 0.0);
                    for t in PARTLY {
                        take(t, all, rows);
                        let then = worst(all, rows, &ease);
                        if then < part.0 {
                            part = (then, t);
                        }
                    }
                    take(part.1, all, rows);
                    off = part.0;
                    // What presses and slides is not clear yet.
                    let most = if best.0 <= fair { NEARLY } else { LONGEST };
                    rounds = (rounds * 2).min(most);
                }
            }
            // Points of one solid can ask for speeds that disagree, by as much as
            // their places are known. Then going on does not help.
            idle = if off <= 0.5 * best.0 && off.is_finite() { 0 } else { idle + 1 };
            if off < best.0 {
                best = (off, all.to_vec(), rows.iter().map(|r| r.j).collect());
            }
            if off <= tight || idle > 0 && best.0 <= fair || idle > IDLE {
                break;
            }
        }
        all.copy_from_slice(&best.1);
        rows.iter_mut().zip(&best.2).for_each(|(r, j)| r.j = *j);
        solved = best.0 <= fair;
        let mut again = false;
        for r in rows.iter_mut().filter(|r| !r.is_pin() && r.grips && r.slide < r.stick) {
            let press = r.j.dot(r.normal);
            let rub = r.j - r.normal * press;
            if press > 0.0 && rub.length() >= r.stick * press * (1.0 - 1e-9) {
                r.grips = false;
                again = true;
            }
        }
        if !again || !solved {
            break;
        }
    }
    Outcome { solved }
}

/// What the impulse of one contact should be, given how it moves now.
fn wish(all: &[Motion], r: &Row, e: &Ease) -> (V3, State) {
    let u = r.motion(all) - r.target;
    if r.is_pin() {
        return (r.j - e.back * u, State::Stuck);
    }
    let n = r.normal;
    let press = r.j.dot(n) - u.dot(n) / e.along;
    if press <= 0.0 {
        return (V3::ZERO, State::Open);
    }
    let rub = (r.j - n * r.j.dot(n)) - (u - n * u.dot(n)) / e.across;
    let most = r.limit() * press;
    let size = rub.length();
    if size <= most && most > 0.0 {
        (n * press + rub, State::Stuck)
    } else {
        let way = if size > 0.0 { rub / size } else { V3::ZERO };
        (n * press + way * most, State::Slides(way))
    }
}

/// How far the worst contact is from what it should be, as a speed.
fn worst(all: &[Motion], rows: &[Row], ease: &[Ease]) -> f64 {
    let off = |(r, e): (&Row, &Ease)| {
        if r.is_pin() {
            return (r.motion(all) - r.target).length();
        }
        let d = wish(all, r, e).0 - r.j;
        let along = d.dot(r.normal);
        along.abs() * e.along + (d - r.normal * along).length() * e.across
    };
    rows.iter().zip(ease).map(off).fold(0.0, f64::max)
}

/// Bring one contact to rest by itself, or to the edge of its friction.
fn relax(all: &mut [Motion], r: &mut Row, e: &Ease) {
    let u = r.motion(all) - r.target;
    let full = r.j - e.back * u;
    let n = r.normal;
    let j = if r.is_pin() {
        full
    } else {
        let press = full.dot(n);
        if press > 0.0 && (full - n * press).length() <= r.limit() * press {
            full
        } else {
            let (guess, state) = wish(all, r, e);
            match state {
                State::Open => V3::ZERO,
                State::Stuck => guess,
                State::Slides(way) => {
                    // The press that stops it along the normal, friction included.
                    let one = n + way * r.limit();
                    let ease = n.dot(e.whole * one);
                    let still = n.dot(u - e.whole * r.j);
                    if ease > 0.0 { one * (-still / ease).max(0.0) } else { guess }
                }
            }
        }
    };
    r.push(all, j - r.j);
    r.j = j;
}

/// Solve for all contacts at once, taking for granted which press and slide. Of
/// the many points where flat sides meet some then pull or rub too hard. Those
/// are let go or left to slide, and the rest is solved again.
fn direct(all: &mut [Motion], rows: &mut [Row], ease: &[Ease], tight: f64) {
    let mut states: Vec<State> = rows.iter().zip(ease).map(|(r, e)| wish(all, r, e).1).collect();
    for _ in 0..PASSES {
        let turned = newton(all, rows, ease, &states);
        let mut amiss = false;
        for (r, s) in rows.iter().zip(&mut states).filter(|(r, s)| !r.is_pin() && **s != State::Open) {
            let press = r.j.dot(r.normal);
            let rub = r.j - r.normal * press;
            if press < 0.0 {
                (*s, amiss) = (State::Open, true);
            } else if *s == State::Stuck && rub.length() > r.limit() * press * (1.0 + 1e-9) {
                (*s, amiss) = (State::Slides(rub.normalize()), true);
            }
        }
        if !amiss && turned <= tight {
            break;
        }
    }
}

/// What a contact asks for, near how it is now: `by_u` times the change of
/// its motion and `by_j` times the change of its impulse are to undo `off`.
struct Ask {
    row: usize,
    by_u: DMat3,
    by_j: DMat3,
    off: V3,
    /// The inverse of `by_j`, times what was added to its diagonal.
    back: DMat3,
}

fn ask(all: &[Motion], row: usize, r: &Row, e: &Ease, state: State, little: f64) -> Ask {
    let u = r.motion(all) - r.target;
    let n = r.normal;
    let outer = |a: V3, b: V3| DMat3::from_cols(a * b.x, a * b.y, a * b.z);
    let (mut by_u, mut by_j, mut off) = (DMat3::IDENTITY, DMat3::ZERO, u);
    if let State::Slides(_) = state {
        // The friction is the limit times the direction in which it would have
        // to push. Both change with everything else.
        let limit = r.limit();
        let press = (r.j.dot(n) - u.dot(n) / e.along).max(0.0);
        let rub = r.j - n * r.j.dot(n);
        let wish = rub - (u - n * u.dot(n)) / e.across;
        let size = wish.length();
        let way = if size > 0.0 { wish / size } else { V3::ZERO };
        let turns = if size > 0.0 { (limit * press / size).min(1.0) } else { 0.0 };
        let flat = DMat3::IDENTITY - outer(n, n);
        let side = (flat - outer(way, way)) * turns;
        by_u = outer(n, n) + outer(way, n) * (e.across * limit / e.along) + side;
        by_j = (flat - outer(way, n) * limit - side) * e.across;
        off = n * u.dot(n) + (rub - way * (limit * press)) * e.across;
    }
    // More points of contact than a solid has ways to move leave the split
    // between them open. A little on the diagonal picks the smallest change.
    let back = (by_j + DMat3::IDENTITY * little).inverse() * little;
    Ask { row, by_u, by_j, off, back }
}

/// One step of Newton's method for all contacts together, with one equation for
/// each way in which a solid can move. With G the arms of the contacts, W how
/// easily things move, and U and D what is asked of motions and impulses, the
/// change x of the impulses follows from (D + U G W Gᵀ) x = −off by way of
/// y = Gᵀ x. Gives how far friction was from its direction before.
fn newton(all: &mut [Motion], rows: &mut [Row], ease: &[Ease], states: &[State]) -> f64 {
    for (r, _) in rows.iter_mut().zip(states).filter(|(_, s)| **s == State::Open) {
        r.push(all, -r.j);
        r.j = V3::ZERO;
    }
    let most = ease.iter().fold(0.0_f64, |m, e| m.max(e.along + e.across));
    let little = 1e-8 * most;
    let asks: Vec<Ask> = rows
        .iter()
        .zip(ease)
        .zip(states)
        .enumerate()
        .filter(|(_, (_, s))| **s != State::Open)
        .map(|(i, ((r, e), s))| ask(all, i, r, e, *s, little))
        .collect();
    // Solids that can move, by number.
    let mut place = vec![usize::MAX; all.len()];
    let mut size = 0;
    for k in asks.iter().flat_map(|a| [rows[a.row].a, rows[a.row].b]).flatten() {
        if place[k] == usize::MAX && all[k].light > 0.0 {
            place[k] = size;
            size += 6;
        }
    }
    if size == 0 {
        return 0.0;
    }
    let sides = |r: &Row| {
        [(r.a, r.arm_a, -1.0), (r.b, r.arm_b, 1.0)]
            .map(|(k, arm, sign)| k.filter(|&k| place[k] != usize::MAX).map(|k| (k, arm, sign)))
    };
    let mut m = vec![0.0; size * size];
    for a in &asks {
        let give = a.back * a.by_u;
        for (l, lever, push) in sides(&rows[a.row]).into_iter().flatten() {
            for (x, unit) in V3::AXES.into_iter().enumerate() {
                // What a unit of momentum, or of spin, of solid `l` does here.
                for (c, u) in [(x, unit * all[l].light), (x + 3, (all[l].ease * unit).cross(lever))] {
                    let j = give * (u * push);
                    for (k, arm, sign) in sides(&rows[a.row]).into_iter().flatten() {
                        let (p, s) = (j * sign, arm.cross(j * sign));
                        for (d, v) in [p.x, p.y, p.z, s.x, s.y, s.z].into_iter().enumerate() {
                            m[(place[k] + d) * size + place[l] + c] += v;
                        }
                    }
                }
            }
        }
    }
    (0..size).for_each(|k| m[k * size + k] += little);
    let Some(order) = factor(&mut m, size) else { return f64::INFINITY };
    let first: Vec<(V3, V3)> = asks.iter().map(|a| (rows[a.row].motion(all), rows[a.row].j)).collect();
    // Going over it again removes the error of the little on the diagonal.
    for _ in 0..4 {
        let need: Vec<V3> = asks
            .iter()
            .zip(&first)
            .map(|(a, (u, j))| {
                let r = &rows[a.row];
                -(a.off + a.by_u * (r.motion(all) - *u) + a.by_j * (r.j - *j))
            })
            .collect();
        let mut sum = vec![0.0; size];
        for (a, need) in asks.iter().zip(&need) {
            let j = a.back * *need;
            for (k, arm, sign) in sides(&rows[a.row]).into_iter().flatten() {
                let (p, s) = (j * sign, arm.cross(j * sign));
                for (d, v) in [p.x, p.y, p.z, s.x, s.y, s.z].into_iter().enumerate() {
                    sum[place[k] + d] += v;
                }
            }
        }
        let y = back(&m, size, &order, sum);
        // Each solid as it would move with these pushes alone.
        let mut moved = all.to_vec();
        for (k, m) in moved.iter_mut().enumerate().filter(|(k, _)| place[*k] != usize::MAX) {
            let y = &y[place[k]..place[k] + 6];
            (m.v, m.w) = (v3(y[0], y[1], y[2]) * m.light, m.ease * v3(y[3], y[4], y[5]));
        }
        for (a, need) in asks.iter().zip(&need) {
            let r = &mut rows[a.row];
            let mut u = V3::ZERO;
            for (k, arm, sign) in [(r.a, r.arm_a, -1.0), (r.b, r.arm_b, 1.0)] {
                if let Some(k) = k.filter(|&k| place[k] != usize::MAX) {
                    u += moved[k].at(arm) * sign;
                }
            }
            let x = a.back * (*need - a.by_u * u) / little;
            r.push(all, x);
            r.j += x;
        }
    }
    let slides = asks.iter().filter(|a| matches!(states[a.row], State::Slides(_)));
    slides.fold(0.0, |m, a| m.max(a.off.length()))
}

/// Gauss's method, with the largest pivot of each column.
fn factor(m: &mut [f64], n: usize) -> Option<Vec<usize>> {
    let mut order: Vec<usize> = (0..n).collect();
    for k in 0..n {
        let best = (k..n).max_by(|&a, &b| m[a * n + k].abs().total_cmp(&m[b * n + k].abs()))?;
        if m[best * n + k] == 0.0 {
            return None;
        }
        if best != k {
            order.swap(k, best);
            for c in 0..n {
                m.swap(k * n + c, best * n + c);
            }
        }
        let (top, rest) = m.split_at_mut((k + 1) * n);
        let pivot = &top[k * n..];
        for row in rest.chunks_exact_mut(n) {
            let f = row[k] / pivot[k];
            if f != 0.0 {
                row[k] = f;
                for c in k + 1..n {
                    row[c] -= f * pivot[c];
                }
            }
        }
    }
    Some(order)
}

fn back(m: &[f64], n: usize, order: &[usize], b: Vec<f64>) -> Vec<f64> {
    let mut x: Vec<f64> = order.iter().map(|&i| b[i]).collect();
    for k in 0..n {
        let s: f64 = (0..k).map(|c| m[k * n + c] * x[c]).sum();
        x[k] -= s;
    }
    for k in (0..n).rev() {
        let s: f64 = (k + 1..n).map(|c| m[k * n + c] * x[c]).sum();
        x[k] = (x[k] - s) / m[k * n + k];
    }
    x
}
