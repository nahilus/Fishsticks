//! Field lines: curves that follow E or B. How close they are shows how strong
//! the field is. Book sections 22.5 and 29.5.

use crate::eye::{Eye, Field};
use crate::lab::Kind;
use crate::mesh::{area, middle};
use crate::quadrature::across;
use crate::shape::Shape;
use fs_core::math::{PI, TAU, cos, sin};
use fs_core::{Id, V3, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Electric,
    Magnetic,
}

/// Directions spread evenly over a sphere.
pub fn spread(n: usize) -> Vec<V3> {
    let golden = PI * (3.0 - 5f64.sqrt());
    (0..n)
        .map(|i| {
            let z = 1.0 - (2 * i + 1) as f64 / n as f64;
            let flat = (1.0 - z * z).sqrt();
            let a = golden * i as f64;
            v3(flat * cos(a), flat * sin(a), z)
        })
        .collect()
}

impl Line {
    fn of(self, f: Field) -> V3 {
        match self {
            Self::Electric => f.e,
            Self::Magnetic => f.b,
        }
    }
}

impl Eye<'_> {
    /// Follow the field from `start`, with it or against it, until the line
    /// closes, ends on something, or is `limit` away from `about`.
    pub fn trace(&self, line: Line, start: V3, with: bool, about: V3, limit: f64) -> Vec<V3> {
        let way = if with { 1.0 } else { -1.0 };
        let at = |r: V3| line.of(self.field(r)) * way;
        let first = at(start);
        let mut out = vec![start];
        if first.length_squared() == 0.0 {
            return out;
        }
        let (mut r, mut k1, mut strength) = (start, first.normalize(), first.length());
        let mut h = limit * 0.01;
        let mut length = 0.0;
        for _ in 0..600 {
            // Bogacki and Shampine's pair of orders 2 and 3.
            let unit = |r: V3| at(r).normalize_or_zero();
            let k2 = unit(r + k1 * (h / 2.0));
            let k3 = unit(r + k2 * (h * 0.75));
            let next = r + (k1 * 2.0 + k2 * 3.0 + k3 * 4.0) * (h / 9.0);
            let there = at(next);
            let k4 = there.normalize_or_zero();
            let error = (k1 * -5.0 / 72.0 + k2 / 12.0 + k3 / 9.0 - k4 / 8.0).length() * h;
            let allowed = limit * 1e-4;
            if error > allowed && h > limit * 1e-4 {
                h /= 2.0;
                continue;
            }
            // Inside metal there is no field, and at a charge it turns round.
            if there.length() < strength * 1e-3 || k4.dot(k1) < -0.5 {
                break;
            }
            length += h;
            (r, k1, strength) = (next, k4, there.length());
            out.push(r);
            if self.ends_at(line, r) || (r - about).length() > limit {
                break;
            }
            if length > 6.0 * h && (r - start).length() < 0.75 * h && k4.dot(first) > 0.0 {
                out.push(start);
                break;
            }
            if error < allowed / 10.0 {
                h = (h * 1.6).min(limit * 0.05);
            }
        }
        out
    }

    fn ends_at(&self, line: Line, r: V3) -> bool {
        let ends = |id: Id| match self.lab.kind(id) {
            Kind::Charged { shape: Shape::Ball { radius } | Shape::Shell { radius }, charge } => {
                *charge != 0.0 && (r - self.position(id)).length() < *radius
            }
            _ => false,
        };
        line == Line::Electric && self.lab.ids().any(ends)
    }

    /// Lines that show the whole scene, about `count` for the largest source.
    pub fn lines(&self, line: Line, count: usize, about: V3, limit: f64) -> Vec<Vec<V3>> {
        let mut out = vec![];
        match line {
            Line::Electric => self.electric_lines(count, about, limit, &mut out),
            Line::Magnetic => self.magnetic_lines(count, about, limit, &mut out),
        }
        let far = self.far_field(line);
        if far.length_squared() > 0.0 && out.is_empty() {
            let (a, b) = across(far.normalize());
            for i in -2..=2 {
                for j in -2..=2 {
                    let side = (a * f64::from(i) + b * f64::from(j)) * (limit * 0.2);
                    let from = about + side - far.normalize() * (limit * 0.7);
                    out.push(self.trace(line, from, true, about, limit));
                }
            }
        }
        out.retain(|l| l.len() > 2);
        out
    }

    fn far_field(&self, line: Line) -> V3 {
        let far = self.lab.uniform;
        line.of(Field { e: far.e, b: far.b })
    }

    fn electric_lines(&self, count: usize, about: V3, limit: f64, out: &mut Vec<Vec<V3>>) {
        let ids: Vec<Id> = self.lab.ids().collect();
        let size = |id: Id| match self.lab.kind(id) {
            Kind::Charged { shape: Shape::Line, charge } => charge.abs() * limit,
            Kind::Gap { charge, .. } => charge.abs(),
            Kind::Metal { .. } => self.panels(id).iter().map(|(p, s)| area(p) * s.abs()).sum(),
            _ => self.lab.charge(id).abs(),
        };
        let most = ids.iter().map(|&id| size(id)).fold(0.0, f64::max);
        if most == 0.0 {
            return;
        }
        // Those that start on positive charge first. Then those that end on
        // negative charge and did not start on anything.
        for with in [true, false] {
            let sign = if with { 1.0 } else { -1.0 };
            for &id in &ids {
                let n = (count as f64 * size(id) / most).round() as usize;
                for from in self.seeds(id, n, sign) {
                    let mut path = self.trace(Line::Electric, from, with, about, limit);
                    let last = *path.last().unwrap();
                    let lost = (last - about).length() >= limit;
                    if with || lost {
                        if !with {
                            path.reverse();
                        }
                        out.push(path);
                    }
                }
            }
        }
    }

    /// Places just outside the charge of this sign on a thing.
    fn seeds(&self, id: Id, n: usize, sign: f64) -> Vec<V3> {
        let (at, turn) = (self.position(id), self.attitude(id));
        match self.lab.kind(id) {
            Kind::Metal { .. } => {
                let panels = self.panels(id);
                let own = |p: &([V3; 3], f64)| (p.1 * sign).max(0.0) * area(&p.0);
                let whole: f64 = panels.iter().map(own).sum();
                let all: f64 = panels.iter().map(|(p, s)| area(p) * s.abs()).sum();
                let n = (n as f64 * whole / all.max(f64::MIN_POSITIVE)).round();
                if n < 1.0 {
                    return vec![];
                }
                let (mut out, mut sum, mut next) = (vec![], 0.0, 0.5);
                for p in &panels {
                    sum += own(p) / whole * n;
                    while sum > next {
                        let c = middle(&p.0);
                        let normal = (p.0[1] - p.0[0]).cross(p.0[2] - p.0[0]).normalize();
                        let gap = area(&p.0).sqrt() * 0.05;
                        let up = self.field(c + normal * gap).e.dot(normal) * sign;
                        let down = -self.field(c - normal * gap).e.dot(normal) * sign;
                        out.push(c + normal * if up > down { gap } else { -gap });
                        next += 1.0;
                    }
                }
                out
            }
            Kind::Charged { shape, charge } if charge * sign > 0.0 => match *shape {
                Shape::Ball { radius } | Shape::Shell { radius } => {
                    spread(n).into_iter().map(|d| at + d * (radius * 1.001)).collect()
                }
                _ => {
                    let reach = if shape.reach() > 0.0 { shape.reach() } else { 1.0 };
                    let golden = PI * (3.0 - 5f64.sqrt());
                    let place = |i: usize| {
                        let part = (i as f64 + 0.5) / n as f64;
                        let a = golden * i as f64;
                        let (out, up) = (v3(cos(a), sin(a), 0.0), V3::Z * (2.0 * part - 1.0));
                        let from = match shape {
                            Shape::Ring { radius } => {
                                let round = v3(cos(TAU * part), sin(TAU * part), 0.0);
                                round * *radius + (round * out.x + V3::Z * out.y) * (0.03 * reach)
                            }
                            _ => up * reach + out * (0.03 * reach),
                        };
                        at + turn * from
                    };
                    (0..n).map(place).collect()
                }
            },
            Kind::Gap { half, charge, .. } if *charge != 0.0 => {
                let end = at + turn * V3::Z * (half * charge.signum() * sign);
                spread(n).into_iter().map(|d| end + d * (0.05 * half)).collect()
            }
            _ => vec![],
        }
    }

    fn magnetic_lines(&self, count: usize, about: V3, limit: f64, out: &mut Vec<Vec<V3>>) {
        let ids: Vec<Id> = self.lab.ids().collect();
        let flux = |id: Id| match self.lab.kind(id) {
            Kind::Magnet { radius, .. } | Kind::Coil { radius, .. } | Kind::Circuit { radius, .. } => {
                self.lab.current(id).abs() * self.lab.things[id.0 as usize].turns() * radius
            }
            Kind::Wire { current } => current.abs() * limit * 0.3,
            Kind::Gap { current, half, .. } => current.abs() * half,
            _ => 0.0,
        };
        let most = ids.iter().map(|&id| flux(id)).fold(0.0, f64::max);
        for id in ids {
            let n = if most > 0.0 { (count as f64 * flux(id) / most).round() as usize } else { 0 };
            let (at, turn) = (self.position(id), self.attitude(id));
            let mut both = |from: V3| {
                let mut path = self.trace(Line::Magnetic, from, true, about, limit);
                if path.last() != Some(&from) || path.len() < 3 {
                    let mut back = self.trace(Line::Magnetic, from, false, about, limit);
                    back.reverse();
                    back.pop();
                    back.append(&mut path);
                    path = back;
                }
                out.push(path);
            };
            match self.lab.kind(id) {
                Kind::Wire { .. } | Kind::Gap { .. } => {
                    let rings = n.div_ceil(4).max(1);
                    for i in 0..rings {
                        let r = limit * 0.08 * (i + 1) as f64;
                        both(at + turn * V3::X * r);
                    }
                }
                Kind::Magnet { radius, .. } | Kind::Coil { radius, .. } | Kind::Circuit { radius, .. } => {
                    let golden = PI * (3.0 - 5f64.sqrt());
                    for i in 0..n {
                        let r = radius * 0.94 * ((i as f64 + 0.5) / n as f64).sqrt();
                        let a = golden * i as f64;
                        both(at + turn * v3(r * cos(a), r * sin(a), 0.0));
                    }
                }
                _ => {}
            }
        }
    }
}
