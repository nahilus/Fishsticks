//! Finds the impulses of everything that touches or is pinned, together.
//! See docs/engine/contact.md.
//!
//! Going over the contacts one by one finds which of them press, stick and
//! slide. Given that, the impulses follow from a set of linear equations. The two
//! take turns, because a stack would need thousands of rounds of the first.

use fs_core::V3;
use glam::DMat3;

/// Solved until surfaces move by less than this fraction of the speeds at play.
const TIGHT: f64 = 1e-13;
/// Good enough when rounding allows no better.
const LOOSE: f64 = 1e-11;
const ROUNDS: usize = 6;
const ENOUGH: usize = 60;
const MOST: usize = 200;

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
pub(crate) fn solve(all: &mut [Motion], rows: &mut [Row]) -> Outcome {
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
    let (tight, loose) = (TIGHT * fastest + 1e-18, LOOSE * fastest + 1e-15);
    for r in rows.iter() {
        r.push(all, r.j);
    }
    let mut solved = false;
    // Each time around, contacts that turn out to slide lose their firmer grip.
    for _ in 0..=rows.len() {
        solved = false;
        let mut best = f64::INFINITY;
        for round in 0..MOST {
            for _ in 0..ROUNDS {
                for (r, e) in rows.iter_mut().zip(&ease) {
                    relax(all, r, e);
                }
            }
            let mut off = worst(all, rows, &ease);
            if off > tight {
                let before: Vec<V3> = rows.iter().map(|r| r.j).collect();
                let motion = all.to_vec();
                direct(all, rows, &ease);
                let then = worst(all, rows, &ease);
                if then < off {
                    off = then;
                } else {
                    all.copy_from_slice(&motion);
                    rows.iter_mut().zip(before).for_each(|(r, j)| r.j = j);
                }
            }
            // Points of one solid can ask for speeds that disagree, by as much as
            // their places are known. Then going on does not help.
            let stuck = off > 0.5 * best;
            best = best.min(off);
            if off <= tight || (stuck && off <= loose) || (round >= ENOUGH && off <= 1e5 * loose) {
                solved = true;
                break;
            }
        }
        let mut again = false;
        for r in rows.iter_mut().filter(|r| !r.is_pin() && r.grips && r.slide < r.stick) {
            let press = r.j.dot(r.normal);
            let rub = r.j - r.normal * press;
            if press > 0.0 && rub.length() >= r.stick * press * (1.0 - 1e-9) {
                r.grips = false;
                again = true;
            }
        }
        if !again {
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

/// Solve for all contacts at once, taking for granted which press and slide.
fn direct(all: &mut [Motion], rows: &mut [Row], ease: &[Ease]) {
    let states: Vec<State> = rows.iter().zip(ease).map(|(r, e)| wish(all, r, e).1).collect();
    // Each unknown: whose it is, the push of one unit, and the direction in
    // which the speed is asked for.
    let mut unknown: Vec<(usize, V3, V3)> = vec![];
    for (i, (r, s)) in rows.iter_mut().zip(&states).enumerate() {
        let j = match *s {
            State::Open => V3::ZERO,
            State::Stuck => {
                unknown.extend(V3::AXES.map(|x| (i, x, x)));
                r.j
            }
            State::Slides(way) => {
                let one = r.normal + way * r.limit();
                unknown.push((i, one, r.normal));
                one * r.j.dot(r.normal).max(0.0)
            }
        };
        r.push(all, j - r.j);
        r.j = j;
    }
    let n = unknown.len();
    if n == 0 {
        return;
    }
    let mut m = vec![0.0; n * n];
    let mut most = 0.0_f64;
    for (k, &(i, _, ask)) in unknown.iter().enumerate() {
        for (l, &(j, push, _)) in unknown.iter().enumerate() {
            m[k * n + l] = ask.dot(rows[i].answer(all, &rows[j], push));
        }
        most = most.max(m[k * n + k].abs());
    }
    // More points of contact than a solid has ways to move leave the split
    // between them open. This picks the smallest change.
    (0..n).for_each(|k| m[k * n + k] += 1e-12 * most);
    let Some(order) = factor(&mut m, n) else { return };
    for _ in 0..4 {
        let need: Vec<f64> =
            unknown.iter().map(|&(i, _, ask)| ask.dot(rows[i].target - rows[i].motion(all))).collect();
        let x = back(&m, n, &order, need);
        for (&(i, push, _), x) in unknown.iter().zip(x) {
            rows[i].push(all, push * x);
            rows[i].j += push * x;
        }
    }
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
