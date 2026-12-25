//! Potentials at the joints, from Kirchhoff's rules.

use crate::part::Edge;

/// Two coils on one core: which parts, and the slope of each one's current
/// against the other one's voltage.
pub(crate) type Pair = (usize, usize, f64);

pub(crate) struct Network<'a> {
    /// The joints at the ends of each part.
    pub ends: &'a [[usize; 2]],
    /// The first joint of the piece each joint belongs to. It counts as 0 V.
    pub roots: &'a [usize],
    pub edges: &'a [Edge],
    pub pairs: &'a [Pair],
}

impl Network<'_> {
    /// Potentials, and the current of each part beyond its `base`.
    pub fn solve(&self) -> (Vec<f64>, Vec<f64>) {
        let n = self.roots.len();
        let mut web = Web::new(self);
        let mut volts = vec![0.0; n];
        let mut more: Vec<f64> = self.edges.iter().map(|e| e.g * e.push).collect();
        for &(a, b, g) in self.pairs {
            more[a] += g * self.edges[b].push;
            more[b] += g * self.edges[a].push;
        }
        // The first round solves. The others put right what rounding left over,
        // so that currents balance to their own last digits, even where wires
        // of a milliohm meet voltmeters of ten megohms.
        for _ in 0..3 {
            let mut left = vec![0.0; n];
            for ((&[a, b], e), more) in self.ends.iter().zip(self.edges).zip(&more) {
                let i = e.base + more;
                left[a] -= i;
                left[b] += i;
            }
            let change = web.potentials(left);
            let drop = |p: usize| change[self.ends[p][0]] - change[self.ends[p][1]];
            for (p, e) in self.edges.iter().enumerate() {
                more[p] += e.g * drop(p);
            }
            for &(a, b, g) in self.pairs {
                more[a] += g * drop(b);
                more[b] += g * drop(a);
            }
            volts.iter_mut().zip(&change).for_each(|(v, c)| *v += c);
        }
        (volts, more)
    }
}

/// Joints are taken out one at a time. When one goes, its neighbours are joined
/// directly instead (the star-mesh change). Conductances are only ever added,
/// never subtracted, so tiny ones survive next to huge ones.
struct Web {
    n: usize,
    /// Conductance between joints. A row is final once its joint is out.
    g: Vec<f64>,
    /// All that leads away from a joint when it goes.
    sum: Vec<f64>,
    order: Vec<usize>,
}

impl Web {
    fn new(net: &Network) -> Self {
        let n = net.roots.len();
        let mut g = vec![0.0; n * n];
        let mut join = |a: usize, b: usize, x: f64| {
            if a != b {
                g[a * n + b] += x;
                g[b * n + a] += x;
            }
        };
        for (&[a, b], e) in net.ends.iter().zip(net.edges) {
            join(a, b, e.g);
        }
        for &(p, q, x) in net.pairs {
            let ([a, b], [c, d]) = (net.ends[p], net.ends[q]);
            join(a, c, -x);
            join(b, d, -x);
            join(a, d, x);
            join(b, c, x);
        }
        let order: Vec<usize> = (0..n).filter(|&k| net.roots[k] != k).collect();
        let (mut sum, mut out) = (vec![0.0; n], vec![false; n]);
        for &k in &order {
            out[k] = true;
            let near: Vec<usize> = (0..n).filter(|&j| !out[j] && g[k * n + j] != 0.0).collect();
            sum[k] = near.iter().map(|&j| g[k * n + j]).sum();
            for (x, &i) in near.iter().enumerate() {
                for &j in &near[x + 1..] {
                    let through = g[k * n + i] * g[k * n + j] / sum[k];
                    g[i * n + j] += through;
                    g[j * n + i] += through;
                }
            }
        }
        Self { n, g, sum, order }
    }

    /// Potentials that carry away these currents, which flow into the joints.
    fn potentials(&mut self, mut into: Vec<f64>) -> Vec<f64> {
        let n = self.n;
        let mut out = vec![false; n];
        for &k in &self.order {
            out[k] = true;
            for j in (0..n).filter(|&j| !out[j]) {
                into[j] += into[k] * self.g[k * n + j] / self.sum[k];
            }
        }
        let mut volts = vec![0.0; n];
        for &k in self.order.iter().rev() {
            out[k] = false;
            let near: f64 = (0..n).filter(|&j| !out[j] && j != k).map(|j| self.g[k * n + j] * volts[j]).sum();
            volts[k] = (into[k] + near) / self.sum[k];
        }
        volts
    }
}
