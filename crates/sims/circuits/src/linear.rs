//! What a circuit of plain parts must do, worked out without stepping: the exact
//! solution of its equations. The laws compare the steps with it.

use crate::circuit::Circuit;
use crate::part::Kind;
use fs_core::math::{TAU, cos, sin};

/// One piece of a circuit with only linear parts, sources of one frequency, and
/// n capacitors and coils: x′ = A x + b + s sin(ωt + φ). x is the voltage of each
/// capacitor and the current of each coil.
#[derive(Clone, Debug)]
pub struct Linear {
    /// The parts that hold something.
    pub parts: Vec<usize>,
    /// Any alternating source.
    pub supply: Option<usize>,
    a: Vec<Vec<f64>>,
    b: Vec<f64>,
    s: Vec<f64>,
    omega: f64,
    phase: f64,
}

impl Linear {
    /// The piece this part belongs to. None if the piece is not linear.
    pub fn of(c: &Circuit, part: usize) -> Option<Self> {
        let piece = |p: usize| c.piece(c.ends(p)[0]);
        let mut pieces = vec![piece(part)];
        // Two coils on a core tie their pieces together.
        loop {
            let tied = |p: &usize| {
                let mate = c.mate(*p).map(|m| piece(m.0));
                pieces.contains(&piece(*p)) && mate.is_some_and(|m| !pieces.contains(&m))
            };
            let Some(p) = (0..c.len()).find(tied) else { break };
            pieces.push(piece(c.mate(p)?.0));
        }
        let members: Vec<usize> = (0..c.len()).filter(|&p| pieces.contains(&piece(p))).collect();
        if members.iter().any(|&p| !c.kind(p).is_linear() || c.sparks(p)) {
            return None;
        }
        let supplies: Vec<usize> =
            members.iter().copied().filter(|&p| matches!(c.kind(p), Kind::Supply { .. })).collect();
        let supply = supplies.first().copied();
        if supplies.len() > 1 {
            return None;
        }
        let parts: Vec<usize> = members.iter().copied().filter(|&p| c.kind(p).stores()).collect();
        // Quiet: every steady source off.
        let mut quiet = c.clone();
        quiet.set_core(None);
        for &p in &members {
            match quiet.kind(p) {
                Kind::Battery { inside, .. } => quiet.set(p, Kind::Battery { emf: 0.0, inside }),
                Kind::Supply { inside, .. } => quiet.set(p, Kind::Battery { emf: 0.0, inside }),
                _ => {}
            }
        }
        let none = vec![0.0; c.len()];
        let rates = |c: &Circuit, held: &[f64]| -> Vec<f64> {
            let all = c.frozen(held, 0.0);
            parts.iter().map(|&p| all[p] / size(c, p)).collect()
        };
        let mut columns = vec![];
        for &p in &parts {
            let mut one = none.clone();
            one[p] = size(c, p);
            columns.push(rates(&quiet, &one));
        }
        let n = parts.len();
        let a = (0..n).map(|i| columns.iter().map(|x| x[i]).collect()).collect();
        let mut steady = c.clone();
        let (mut s, mut omega, mut phase) = (vec![0.0; n], 0.0, 0.0);
        if let Some(p) = supply
            && let Kind::Supply { emf, frequency, phase: f, inside } = c.kind(p)
        {
            steady.set(p, Kind::Battery { emf: 0.0, inside });
            let mut only = quiet.clone();
            only.set(p, Kind::Battery { emf, inside });
            s = rates(&only, &none);
            (omega, phase) = (TAU * frequency, f);
        }
        let b = rates(&steady, &none);
        Some(Self { parts, supply, a, b, s, omega, phase })
    }

    /// Voltages of capacitors and currents of coils.
    pub fn read(&self, c: &Circuit, held: &[f64]) -> Vec<f64> {
        self.parts.iter().map(|&p| held[p] / size(c, p)).collect()
    }

    /// The other way round: what `Circuit::flow_if` takes.
    pub fn held(&self, c: &Circuit, x: &[f64]) -> Vec<f64> {
        let mut held = vec![0.0; c.len()];
        self.parts.iter().zip(x).for_each(|(&p, x)| held[p] = x * size(c, p));
        held
    }

    /// The fastest rate in it, 1/s.
    pub fn fastest(&self) -> f64 {
        self.a.iter().map(|row| row.iter().map(|x| x.abs()).sum()).fold(0.0, f64::max)
    }

    /// For one store: its time constant, and where it is heading.
    pub fn time_constant(&self) -> Option<(f64, f64)> {
        (self.parts.len() == 1 && self.a[0][0] < 0.0)
            .then(|| (-1.0 / self.a[0][0], -self.b[0] / self.a[0][0]))
    }

    /// For two stores: how fast it dies away, γ, and ω². In one loop these are
    /// R/2L and 1/LC − (R/2L)². A negative ω² does not swing.
    pub fn swing(&self) -> Option<(f64, f64)> {
        if self.parts.len() != 2 {
            return None;
        }
        let a = &self.a;
        let gamma = -(a[0][0] + a[1][1]) / 2.0;
        // As a difference of squares of what is small, not of what is large.
        let half = (a[0][0] - a[1][1]) / 2.0;
        Some((gamma, -a[0][1] * a[1][0] - half * half))
    }

    /// Two stores, t after they were at x0, by the textbook's formula with this
    /// ω². It is exact only for the true one.
    pub fn swung(&self, x0: &[f64], t: f64, square: f64) -> Option<Vec<f64>> {
        let (gamma, _) = self.swing()?;
        let mut m = self.a.clone();
        let rest = dense(m.clone(), self.b.iter().map(|b| -b).collect())?;
        let y = [x0[0] - rest[0], x0[1] - rest[1]];
        (m[0][0], m[1][1]) = (m[0][0] + gamma, m[1][1] + gamma);
        let e = fs_core::math::exp(-gamma * t);
        let w = square.abs().sqrt();
        let (c, s) = if square > 0.0 { (cos(w * t), sin(w * t) / w) } else { (1.0, t) };
        Some((0..2).map(|i| rest[i] + e * (y[i] * c + (m[i][0] * y[0] + m[i][1] * y[1]) * s)).collect())
    }

    /// The steady swing under the alternating source, once the start has died
    /// away.
    pub fn steady(&self, t: f64) -> Option<Vec<f64>> {
        let n = self.parts.len();
        // (iω − A) X = s, written out in real numbers.
        let mut m = vec![vec![0.0; 2 * n]; 2 * n];
        for i in 0..n {
            for j in 0..n {
                (m[i][j], m[n + i][n + j]) = (-self.a[i][j], -self.a[i][j]);
            }
            (m[i][n + i], m[n + i][i]) = (-self.omega, self.omega);
        }
        let x = dense(m, self.s.iter().copied().chain(vec![0.0; n]).collect())?;
        let angle = self.omega * t + self.phase;
        Some((0..n).map(|i| x[i] * sin(angle) + x[n + i] * cos(angle)).collect())
    }

    /// The exact solution, `t` seconds after x0 at time `t0`.
    pub fn exact(&self, x0: &[f64], t0: f64, t: f64) -> Option<Vec<f64>> {
        let n = self.parts.len();
        let still = vec![0.0; n];
        let (then, now) = if self.supply.is_some() {
            (self.steady(t0)?, self.steady(t0 + t)?)
        } else {
            (still.clone(), still)
        };
        // d/dt (x, 1) = [A b; 0 0] (x, 1).
        let mut m = self.a.clone();
        m.iter_mut().zip(&self.b).for_each(|(row, b)| row.push(*b));
        m.push(vec![0.0; n + 1]);
        let grown = growth(m, t);
        let from: Vec<f64> = x0.iter().zip(&then).map(|(x, s)| x - s).chain([1.0]).collect();
        let to = |i: usize| grown[i].iter().zip(&from).map(|(g, x)| g * x).sum::<f64>() + now[i];
        Some((0..n).map(to).collect())
    }
}

/// Turns charge into voltage. A coil holds its current as it is.
fn size(c: &Circuit, p: usize) -> f64 {
    match c.kind(p) {
        Kind::Capacitor { farads } => farads,
        _ => 1.0,
    }
}

type Matrix = Vec<Vec<f64>>;

fn times(a: &Matrix, b: &Matrix) -> Matrix {
    let n = a.len();
    let one = |i: usize, j: usize| (0..n).map(|k| a[i][k] * b[k][j]).sum();
    (0..n).map(|i| (0..n).map(|j| one(i, j)).collect()).collect()
}

/// e^(mt): a series for a short time, then squared again and again.
fn growth(m: Matrix, t: f64) -> Matrix {
    let n = m.len();
    let largest = m.iter().map(|r| r.iter().map(|x| x.abs()).sum::<f64>()).fold(0.0, f64::max) * t;
    let (mut halvings, mut scale) = (0, t);
    while largest * scale / t > 0.25 {
        (halvings, scale) = (halvings + 1, scale / 2.0);
    }
    let m: Matrix = m.into_iter().map(|r| r.into_iter().map(|x| x * scale).collect()).collect();
    // e^m − 1, which keeps the small changes of slow parts.
    let mut term = m.clone();
    let mut sum = m.clone();
    for k in 2..16 {
        term = times(&term, &m);
        term.iter_mut().flatten().for_each(|x| *x /= f64::from(k));
        sum.iter_mut().flatten().zip(term.iter().flatten()).for_each(|(s, t)| *s += t);
    }
    for _ in 0..halvings {
        // (1 + s)² − 1 = 2s + s².
        let square = times(&sum, &sum);
        sum.iter_mut().flatten().zip(square.iter().flatten()).for_each(|(s, q)| *s = 2.0 * *s + q);
    }
    (0..n).for_each(|i| sum[i][i] += 1.0);
    sum
}

/// Solve m x = y. None if no single answer exists.
fn dense(mut m: Matrix, mut y: Vec<f64>) -> Option<Vec<f64>> {
    let n = y.len();
    for k in 0..n {
        let best = (k..n).max_by(|&i, &j| m[i][k].abs().total_cmp(&m[j][k].abs()))?;
        if m[best][k] == 0.0 {
            return None;
        }
        m.swap(k, best);
        y.swap(k, best);
        for i in k + 1..n {
            let f = m[i][k] / m[k][k];
            for j in k..n {
                m[i][j] -= f * m[k][j];
            }
            y[i] -= f * y[k];
        }
    }
    for k in (0..n).rev() {
        let known: f64 = (k + 1..n).map(|j| m[k][j] * y[j]).sum();
        y[k] = (y[k] - known) / m[k][k];
    }
    Some(y)
}
