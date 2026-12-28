//! Laws of light: rays, images, openings, films and filters. See
//! docs/laws/light.md.

use crate::{Scope, Verdict, verdict};
use fs_core::math::{TAU, asin, atan, cos};
use fs_fields::flat::Flat;
use fs_optics::bench::angle_to;
use fs_optics::moving::Beam;
use fs_optics::opening::far_from;
use fs_optics::{Bench, Complex, Film, Kind, Round, Row, Slits, Trace, complex::complex, split};

const DEGREE: f64 = TAU / 360.0;

/// Keep only the worst case of each law.
fn enter(out: &mut Vec<Verdict>, new: Verdict) {
    let rank = |v: &Verdict| (v.residual() / v.tolerance, v.failure() / v.tolerance);
    match out.iter_mut().find(|v| v.law == new.law) {
        // Written so that something that is not a number stays.
        Some(old) if rank(&new).0.is_nan() || rank(&new) > rank(old) => *old = new,
        Some(_) => {}
        None => out.push(new),
    }
}

/// Every surface that light meets on a bench, and every image.
pub fn check_bench(bench: &Bench, trace: &Trace) -> Vec<Verdict> {
    let mut out = vec![];
    let rounding = 1e-12;
    for h in &trace.hits {
        let came = trace.rays[h.came];
        // Angles close to 90° lose half of their digits in a cosine.
        let first = angle_to(came.way, h.normal);
        if let Some(back) = h.back {
            let back = trace.rays[back];
            let turned = came.way.cross(h.normal).dot(back.way.cross(h.normal)).signum();
            let gap = angle_to(back.way, h.normal) * turned - first;
            enter(&mut out, verdict("OPT-1", None, gap / DEGREE, 0.0, 1e-9, "°"));
        }
        let glass = bench.things[h.thing].kind.glass().is_some();
        if let Some(on) = h.on {
            let on = trace.rays[on];
            let gap = h.beyond.re * on.way.cross(h.normal) - h.before * came.way.cross(h.normal);
            enter(&mut out, verdict("OPT-2", None, gap.z, 0.0, rounding * h.before.max(h.beyond.re), ""));
        }
        let share = h.reflected[0] + h.reflected[1] + h.passed[0] + h.passed[1];
        let (arrived, unit) = (came.total(), "%");
        enter(&mut out, verdict("OPT-4", None, (share / arrived - 1.0) * 100.0, 0.0, 1e-9, unit));
        if !glass || h.beyond.re == h.before {
            continue;
        }
        let (n1, n2) = (h.before, h.beyond);
        if n1 > n2.re {
            // The last angle that lets light through, and light just past it.
            let past = asin(n2.re / n1) + 1e-6;
            let through = |angle: f64| split(n1, n2, cos(angle)).passed.iter().sum::<f64>();
            let leak = if first > past { (h.passed[0] + h.passed[1]) / arrived } else { through(past) };
            // Just before it, some light must still pass.
            let lost = if through(past - 2e-6) > 1e-4 { 0.0 } else { 1.0 };
            enter(&mut out, verdict("OPT-3", None, 100.0 * (leak + lost), 0.0, 1e-9, "%"));
        }
        let glare = split(n1, n2, cos(atan(n2.re / n1))).reflected[1];
        enter(&mut out, verdict("OPT-12", None, 100.0 * glare, 0.0, 1e-9, "%"));
    }
    if trace.sent > 0.0 {
        let left = trace.sent - trace.gone - trace.heat - trace.faint;
        let tolerance = 1e-13 * (100.0 + trace.rays.len() as f64);
        enter(&mut out, verdict("OPT-4", None, 100.0 * left / trace.sent, 0.0, 100.0 * tolerance, "%"));
    }
    for f in bench.focuses(trace) {
        let kind: Kind = bench.things[f.glass].kind;
        let Some(seen) = bench.seen(&f, f.lit) else { continue };
        let (blur, doubt) = (f.blur(&kind, f.lit), f.doubt(&kind, f.lit));
        let missing = f.thickness(&kind) + blur;
        // So steep, or so far off the axis, that nothing is claimed.
        if doubt.is_nan() || doubt > 0.25 * (f.power.abs() + 1.0 / f.object) {
            continue;
        }
        let far = missing.abs() > 1.5 * doubt && missing.abs() > 0.025 * (f.power.abs() + 1.0 / f.object);
        let why = far.then_some(if blur.abs() > 0.5 * missing.abs() {
            "This formula is for light that passes close to the middle. Here some of it passes far from \
             the middle, and meets at a different place."
        } else {
            "This formula is for a thin lens. Here the lens is thick, so the light also travels some way \
             inside it, which shifts the image."
        });
        let (expected, tolerance) = if far { (missing, doubt) } else { (0.0, doubt + missing.abs()) };
        enter(&mut out, verdict("OPT-5", why, seen.inverse - f.thin(), expected, tolerance, "1/m"));
    }
    out
}

/// Reflection off a mirror that moves at `beta` times c along its own normal,
/// towards the light when above zero. `back` is what this observer sees.
pub fn check_mirror(came: Beam, back: Beam, normal: fs_core::V3, beta: f64) -> Verdict {
    let (i, r) = (angle_to(came.way, normal), angle_to(back.way, normal));
    let why = (beta != 0.0).then_some(
        "The two angles are equal only for a mirror at rest. Here the \
                                       mirror moves for this observer, which changes the angle at which \
                                       light leaves it.",
    );
    // Einstein, 1905, section 8.
    let c = cos(i);
    let turned = ((1.0 + beta * beta) * c + 2.0 * beta) / (1.0 + 2.0 * beta * c + beta * beta);
    let expected = if beta == 0.0 { 0.0 } else { (fs_core::math::acos(turned.min(1.0)) - i) / DEGREE };
    verdict("OPT-1", why, (r - i) / DEGREE, expected, 1e-6, "°")
}

/// The books of Maxwell's equations on a flat grid.
pub fn check_flat(flat: &Flat) -> Vec<Verdict> {
    let mut out = vec![];
    let near = 1e-15 * (100.0 + flat.step_number() as f64);
    let (leak, most) = flat.magnetic_leak();
    if most > 0.0 {
        out.push(verdict("MAG-2", None, leak, 0.0, near * most, "Wb/m"));
    }
    let (error, size) = flat.energy_error();
    if size > 0.0 {
        out.push(verdict("MAG-6", None, error, 0.0, near * size, "J/m"));
    }
    out
}

/// Brightness very far behind a watched column, in the direction whose sine is
/// given. It has no set scale.
pub fn far_behind(flat: &Flat, watched: usize) -> impl Fn(f64) -> f64 + use<> {
    let line: Vec<Complex> = flat.swing(watched).iter().map(|&[a, b]| complex(a, b)).collect();
    let (step, wave) = (flat.side(), flat.glow.wave);
    move |sin| far_from(&line, step, wave, sin).square()
}

/// Where a pattern has its highest (or lowest) place in a range, between points.
fn extreme(pattern: &impl Fn(f64) -> f64, from: f64, to: f64, most: bool) -> f64 {
    const N: usize = 200;
    let sign = if most { 1.0 } else { -1.0 };
    let gap = (to - from) / N as f64;
    let f = |x: f64| sign * pattern(x);
    let best = (0..=N).map(|i| from + gap * i as f64).max_by(|a, b| f(*a).total_cmp(&f(*b))).unwrap();
    let (a, b, c) = (f(best - gap), f(best), f(best + gap));
    let curve = a - 2.0 * b + c;
    if curve < 0.0 { best + gap * ((a - c) / (2.0 * curve)).clamp(-1.0, 1.0) } else { best }
}

/// Bright and dark places behind slits. `pattern` gives the brightness against
/// sin θ on a screen at this distance, or very far away.
pub fn check_slits(
    slits: &Slits,
    wave: f64,
    screen: Option<f64>,
    pattern: impl Fn(f64) -> f64,
) -> Vec<Verdict> {
    let mut out = vec![];
    if slits.count > 1 && wave < 0.85 * slits.apart {
        // In units of λ/d, in which the law says 1. Each slit alone sends less
        // light to the side, which pulls the bright place in a little: by the
        // pattern of its width, and by cos² θ since E vanishes on the metal.
        let first = wave / slits.apart;
        let found = extreme(&pattern, 0.7 * first, 1.3 * first, true) / first;
        let alone = |s: f64| slits.far(s, wave) * (1.0 - s * s).max(0.0);
        let pull = (extreme(&alone, 0.7 * first, 1.3 * first, true) / first - 1.0).abs();
        let mut expected = 0.0;
        let mut why = None;
        let mut tolerance = 1.5 * pull + 0.02;
        if pull > 0.06 {
            why = Some(
                "This formula treats each slit as if it sent light evenly to all sides. Here each slit \
                 sends much less light to the side than straight on, which pulls the bright places \
                 inwards.",
            );
            (expected, tolerance) = (-pull, 0.3 * pull + 0.02);
        }
        if let Some(screen) = screen {
            // Where one path really is a wave longer.
            let gap = |s: f64| {
                let y = screen * s / (1.0 - s * s).sqrt();
                let path = |slit: f64| ((y - slit) * (y - slit) + screen * screen).sqrt();
                path(-slits.apart / 2.0) - path(slits.apart / 2.0) - wave
            };
            let (mut a, mut b) = (0.0, 0.999);
            for _ in 0..60 {
                let middle = (a + b) / 2.0;
                if gap(middle) < 0.0 { a = middle } else { b = middle }
            }
            let near = a / first - 1.0;
            if near.abs() > 0.02 {
                why = Some(
                    "This formula is for a screen far away, where the paths from the two slits run side \
                     by side. Here the screen is so near that they do not.",
                );
                (expected, tolerance) = (near, 1.5 * pull + 0.02);
            }
        }
        out.push(verdict("OPT-6", why, found - 1.0, expected, tolerance, "λ/d"));
    }
    if slits.count == 1 && wave < 0.6 * slits.width {
        let first = wave / slits.width;
        if let Some(screen) = screen.filter(|s| slits.width * slits.width / (wave * s) > 0.1) {
            // Brightness where it should be dark, from the part of the path
            // length that grows as the square of the height in the slit.
            let size = slits.width * slits.width / (TAU * wave * screen) * (1.0 - first * first);
            let why = Some(
                "This formula is for a screen far away, where the paths from all parts of the slit run \
                 side by side. Here the screen is so near that they do not.",
            );
            let measured = pattern(first) / pattern(0.0);
            out.push(verdict("OPT-7", why, measured, size * size, 0.15 * size * size, ""));
        } else {
            let found = extreme(&pattern, 0.6 * first, 1.4 * first, false) / first;
            // Light is weaker close to metal edges, over about a wavelength.
            out.push(verdict("OPT-7", None, found - 1.0, 0.0, 0.02 + 1.4 * first * first, "λ/a"));
        }
    }
    out
}

/// The spot that a lens makes of waves, where its rays meet. `opening` is the
/// height of the lens and `far` the way from it to the watched column.
pub fn check_focus(flat: &Flat, watched: usize, opening: f64, far: f64) -> Option<Verdict> {
    let wide = spot(flat, watched)? / opening;
    let expected = SPOT * flat.glow.wave * far / (opening * opening);
    let why = (expected > 0.1).then_some(
        "Light can be drawn as rays only when its waves are tiny next to everything else. Here they are \
         not tiny next to the lens, so the light spreads into a wide spot and not a point.",
    );
    let (expected, tolerance) =
        if why.is_some() { (expected, 0.3 * expected) } else { (0.0, 1.3 * expected) };
    Some(verdict("OPT-10", why, wide, expected, tolerance, "of the lens"))
}

/// Where (sin x/x)² falls to a half, twice, over π.
const SPOT: f64 = 0.886;

/// Width of the brightest spot on a watched column, at half of its brightness.
pub fn spot(flat: &Flat, watched: usize) -> Option<f64> {
    let bright: Vec<f64> = flat.swing(watched).iter().map(|&[a, b]| a * a + b * b).collect();
    let top = (0..bright.len()).max_by(|&a, &b| bright[a].total_cmp(&bright[b]))?;
    let half = bright[top] / 2.0;
    let edge = |mut all: Box<dyn Iterator<Item = usize>>| {
        let mut last = top;
        let next = all.find(|&i| {
            let under = bright[i] < half;
            if !under {
                last = i;
            }
            under
        })?;
        Some((last as f64 - top as f64).abs() + (bright[last] - half) / (bright[last] - bright[next]))
    };
    let up = edge(Box::new(top..bright.len()))?;
    let down = edge(Box::new((0..=top).rev()))?;
    Some((up + down) * flat.side())
}

/// The finest detail that a round opening can show.
pub fn check_round(round: &Round, wave: f64) -> Verdict {
    let found = round.first_dark(wave) * round.diameter / wave;
    verdict("OPT-8", None, found - 1.22, 0.0, 0.002, "λ/D")
}

/// Brightness behind each filter.
pub fn check_row(row: &Row) -> Vec<Verdict> {
    let mut out: Vec<Verdict> = vec![];
    let means = row.means();
    for (f, pair) in row.filters.iter().zip(means.windows(2)) {
        let (before, after) = (pair[0], pair[1]);
        if before.total() < 1e-20 {
            continue;
        }
        let one_way = before.degree();
        // Light without a direction has no θ, and the filter's own is as good as
        // any.
        let theta = if one_way > 0.5 { f.angle - before.angle() } else { 0.0 };
        let says = cos(theta) * cos(theta);
        let found = after.total() / before.total() - says;
        let why = (one_way < 1.0 - 1e-9).then_some(
            "This formula is for light that swings in a single direction. Here the light swings in more \
             than one, so there is no single angle to put into the formula.",
        );
        let expected = if why.is_some() { (1.0 + one_way * cos(2.0 * theta)) / 2.0 - says } else { 0.0 };
        let new = verdict("OPT-9", why, found, expected, 1e-12, "");
        // One that holds says more about the law than one that is out of scope.
        match out.first() {
            Some(old) if old.residual() <= old.tolerance && old.scope == Scope::Applies => {
                if new.residual() > new.tolerance {
                    out[0] = new;
                }
            }
            _ => out = vec![new],
        }
    }
    out
}

/// The thinnest film that shines most: half a wave to and fro.
pub fn check_film(film: &Film, wave: f64) -> Verdict {
    let thick = film.extreme(0.0, wave, true);
    let found = 2.0 * film.film * thick / wave - 0.5;
    let why = (!film.one_flip()).then_some(
        "This formula is for a film where just one of the two surfaces turns the wave upside down as it \
         reflects. Here both do, or neither does, so a different thickness shines most.",
    );
    verdict("OPT-11", why, found, if why.is_some() { 0.5 } else { 0.0 }, 1e-5, "λ")
}
