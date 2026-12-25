//! Metal surfaces as flat triangles, each evenly charged. Charge settles so that
//! each piece of metal has one potential throughout. Book section 24.6.

use crate::quadrature::across;
use fs_core::math::{PI, TAU, atan2, cos, ln, sin};
use fs_core::{V3, v3};
use serde::{Deserialize, Serialize};

type Panel = [V3; 3];

/// A surface about its own origin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mesh {
    pub(crate) panels: Vec<Panel>,
    /// Closed surfaces have an inside.
    pub closed: bool,
}

impl Mesh {
    /// A sphere, from an icosahedron whose edges are cut into `cuts`.
    pub fn ball(radius: f64, cuts: usize) -> Self {
        let g = (1.0 + 5f64.sqrt()) / 2.0;
        let mut corners = vec![];
        for (a, b) in [(1.0, g), (1.0, -g), (-1.0, g), (-1.0, -g)] {
            corners.extend([v3(0.0, a, b), v3(a, b, 0.0), v3(b, 0.0, a)]);
        }
        let near = |a: V3, b: V3| (a - b).length() < 2.1;
        let mut panels = vec![];
        for (i, &a) in corners.iter().enumerate() {
            for (j, &b) in corners.iter().enumerate().skip(i + 1) {
                for &c in corners.iter().skip(j + 1) {
                    if near(a, b) && near(b, c) && near(a, c) {
                        let out = (b - a).cross(c - a).dot(a) > 0.0;
                        let (b, c) = if out { (b, c) } else { (c, b) };
                        cut([a, b, c], cuts, &mut panels);
                    }
                }
            }
        }
        for p in &mut panels {
            *p = p.map(|v| v.normalize() * radius);
        }
        Self { panels, closed: true }
    }

    /// A thin round plate facing z. Rings crowd towards the rim, where charge does.
    pub fn plate(radius: f64, rings: usize) -> Self {
        let mut panels = vec![];
        let edge = |i: usize| radius * sin(PI / 2.0 * i as f64 / rings as f64);
        let round = |i: usize| (6 * i).min(36);
        let at = |i: usize, k: usize| {
            let t = TAU * k as f64 / round(i).max(1) as f64;
            v3(cos(t), sin(t), 0.0) * edge(i)
        };
        for i in 0..rings {
            let (inner, outer) = (round(i), round(i + 1));
            // Walk round both rims, always taking the shorter step.
            let (mut a, mut b) = (0, 0);
            while a < inner || b < outer {
                let next_out = a >= inner || (b < outer && (b + 1) * inner <= (a + 1) * outer);
                if next_out {
                    panels.push([at(i, a), at(i + 1, b), at(i + 1, b + 1)]);
                    b += 1;
                } else {
                    panels.push([at(i, a), at(i + 1, b), at(i, a + 1)]);
                    a += 1;
                }
            }
        }
        Self { panels, closed: false }
    }

    /// A box with sides `size`, each cut into `cuts` by `cuts` squares.
    pub fn cuboid(size: V3, cuts: usize) -> Self {
        let mut panels = vec![];
        let edge = |i: usize| -cos(PI * i as f64 / cuts as f64);
        for n in [V3::X, -V3::X, V3::Y, -V3::Y, V3::Z, -V3::Z] {
            let (a, b) = across(n);
            for i in 0..cuts {
                for j in 0..cuts {
                    let at = |i, j| (n + a * edge(i) + b * edge(j)) * size / 2.0;
                    let (p, q, r, s) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                    panels.extend([[p, q, r], [p, r, s]]);
                }
            }
        }
        Self { panels, closed: true }
    }

    pub fn len(&self) -> usize {
        self.panels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.panels.is_empty()
    }

    pub fn reach(&self) -> f64 {
        self.panels.iter().flatten().map(|v| v.length()).fold(0.0, f64::max)
    }

    pub(crate) fn placed(&self, at: V3, turn: glam::DQuat) -> impl Iterator<Item = Panel> + '_ {
        self.panels.iter().map(move |p| p.map(|v| at + turn * v))
    }
}

fn cut([a, b, c]: Panel, n: usize, out: &mut Vec<Panel>) {
    let at = |i: usize, j: usize| a + (b - a) * (i as f64 / n as f64) + (c - b) * (j as f64 / n as f64);
    for i in 0..n {
        for j in 0..=i {
            out.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
            if j < i {
                out.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
            }
        }
    }
}

pub fn middle(p: &Panel) -> V3 {
    (p[0] + p[1] + p[2]) / 3.0
}

pub fn area(p: &Panel) -> f64 {
    (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.0
}

/// ∫dA/|r − r′| over an evenly charged triangle, and minus its gradient. Exact.
pub fn panel(p: &Panel, r: V3) -> (f64, V3) {
    let normal = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
    let to = p.map(|v| v - r);
    let far = to.map(|v| v.length());
    let height = -to[0].dot(normal);
    let (mut v, mut e) = (0.0, V3::ZERO);
    for i in 0..3 {
        let j = (i + 1) % 3;
        let side = p[j] - p[i];
        let l = side.length();
        let out = side.cross(normal) / l;
        // Ends that meet the point make the logarithm endless, but only there.
        let gap = far[i] + far[j] - l;
        if gap > 1e-14 * l {
            let log = ln((far[i] + far[j] + l) / gap);
            v += to[i].dot(out) * log;
            e += out * log;
        }
    }
    // The solid angle, by Van Oosterom and Strackee.
    let top = to[0].dot(to[1].cross(to[2]));
    let bottom = far[0] * far[1] * far[2]
        + to[0].dot(to[1]) * far[2]
        + to[1].dot(to[2]) * far[0]
        + to[2].dot(to[0]) * far[1];
    let angle = -2.0 * atan2(top, bottom);
    // On the surface itself the field is the mean of both sides.
    let angle = if height == 0.0 { 0.0 } else { angle };
    v -= height * angle;
    e += normal * angle;
    (v, e)
}

/// A matrix taken apart, so that solving with it is quick.
#[derive(Clone, Debug)]
pub struct Factor {
    n: usize,
    rows: Vec<f64>,
    order: Vec<usize>,
}

impl Factor {
    /// Gaussian elimination with the largest pivot.
    pub fn new(n: usize, mut m: Vec<f64>) -> Self {
        let mut order: Vec<usize> = (0..n).collect();
        for k in 0..n {
            let best = (k..n).fold(k, |b, i| if m[i * n + k].abs() > m[b * n + k].abs() { i } else { b });
            if best != k {
                order.swap(k, best);
                for j in 0..n {
                    m.swap(k * n + j, best * n + j);
                }
            }
            let (head, tail) = m.split_at_mut((k + 1) * n);
            let pivot = &head[k * n..];
            for row in tail.chunks_exact_mut(n) {
                let f = row[k] / pivot[k];
                row[k] = f;
                if f != 0.0 {
                    for (x, p) in row[k + 1..].iter_mut().zip(&pivot[k + 1..]) {
                        *x -= f * p;
                    }
                }
            }
        }
        Self { n, rows: m, order }
    }

    pub fn solve(&self, b: &[f64]) -> Vec<f64> {
        let n = self.n;
        let mut x: Vec<f64> = self.order.iter().map(|&i| b[i]).collect();
        for i in 0..n {
            let s: f64 = (0..i).map(|j| self.rows[i * n + j] * x[j]).sum();
            x[i] -= s;
        }
        for i in (0..n).rev() {
            let s: f64 = (i + 1..n).map(|j| self.rows[i * n + j] * x[j]).sum();
            x[i] = (x[i] - s) / self.rows[i * n + i];
        }
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Panel = [v3(0.1, 0.0, 0.2), v3(1.0, 0.2, 0.0), v3(0.3, 0.9, 0.4)];

    #[test]
    fn a_panel_has_the_field_of_its_charge() {
        let mut small = vec![];
        cut(P, 60, &mut small);
        for r in [v3(0.5, 0.5, 1.0), v3(-1.0, 0.3, 0.1), v3(0.4, 0.3, -0.5), v3(3.0, 2.0, 1.0)] {
            let (v, e) = panel(&P, r);
            let (mut dv, mut de) = (0.0, V3::ZERO);
            for s in &small {
                let d = r - middle(s);
                dv += area(s) / d.length();
                de += d * (area(s) / (d.length() * d.length_squared()));
            }
            assert!((v / dv - 1.0).abs() < 1e-3, "{v} {dv}");
            assert!((e - de).length() < 1e-3 * e.length(), "{e} {de}");
        }
    }

    #[test]
    fn meshes_cover_what_they_should() {
        let whole = |m: &Mesh| m.panels.iter().map(area).sum::<f64>();
        assert_eq!(Mesh::ball(1.0, 3).len(), 180);
        assert!((whole(&Mesh::ball(1.0, 8)) / (4.0 * PI) - 1.0).abs() < 0.01);
        assert!((whole(&Mesh::plate(1.0, 8)) / PI - 1.0).abs() < 0.01);
        assert!((whole(&Mesh::cuboid(v3(1.0, 2.0, 3.0), 4)) - 22.0).abs() < 1e-12);
        for m in [Mesh::ball(1.0, 3), Mesh::cuboid(V3::ONE, 3)] {
            for p in &m.panels {
                assert!((p[1] - p[0]).cross(p[2] - p[0]).dot(middle(p)) > 0.0);
            }
        }
    }

    #[test]
    fn solving_undoes_multiplying() {
        let m = vec![0.0, 2.0, 1.0, 1.0, 1.0, 0.0, 3.0, 0.0, 1.0];
        let x = Factor::new(3, m).solve(&[7.0, 3.0, 6.0]);
        assert!(x.iter().zip([1.0, 2.0, 3.0]).all(|(a, b)| (a - b).abs() < 1e-14), "{x:?}");
    }
}
