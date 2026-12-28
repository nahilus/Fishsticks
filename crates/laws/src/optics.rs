//! Laws of light: rays, images, openings, films and filters. See
//! docs/laws/light.md.

use crate::{Scope, Verdict, verdict};
use fs_core::math::{PI, TAU, asin, atan, cos, ln, sin};
use fs_core::{V3, v3};
use fs_optics::bench::angle_to;
use fs_optics::flat::Flat;
use fs_optics::moving::Beam;
use fs_optics::opening::far_from;
use fs_optics::table::{Arms, Piece, Shine, Strand, Table, What};
use fs_optics::{
    AIR, Bench, Complex, Film, GLASSES, Kind, Round, Row, Slits, Trace, complex::complex, rod, split,
};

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

// ---- the optical table

/// Every law of what stands on the table. Those about patterns wait until the
/// light has settled, and speak only where nothing else is in the way.
pub fn check_table(table: &Table) -> Vec<Verdict> {
    let mut out = vec![];
    for s in table.strands() {
        check_flat(&s.flat).into_iter().for_each(|v| enter(&mut out, v));
    }
    if !table.settled() {
        return out;
    }
    if let Some(arms) = table.arms() {
        out.extend(check_arms(table, &arms));
    }
    let solid = |p: &&Piece| !matches!(p.what, What::Meter { .. } | What::Beam { .. });
    let mut lamps = table.things().iter().filter(|p| matches!(p.what, What::Beam { .. }));
    let mut others = table.things().iter().filter(solid);
    let (Some(lamp), None, Some(thing), None) = (lamps.next(), lamps.next(), others.next(), others.next())
    else {
        return out;
    };
    let What::Beam { shine, wide, half } = lamp.what else { return out };
    if lamp.angle != 0.0 || thing.angle != 0.0 || lamp.at.x > thing.at.x {
        return out;
    }
    // The light, and a wall, go on past the top and the bottom of the table.
    let covers =
        |at: V3, half: f64| at.y - half <= table.margin() && at.y + half >= table.size().y - table.margin();
    let even = covers(lamp.at, half);
    match thing.what {
        What::Wall { slits, half } if even && covers(thing.at, half) => {
            if wide == 0.0 {
                for s in table.strands() {
                    check_slits(&slits, s.wave(), None, s.far()).into_iter().for_each(|v| enter(&mut out, v));
                    check_sharp(&slits, s).into_iter().for_each(|v| enter(&mut out, v));
                }
            } else if slits.count == 2 {
                out.push(check_step(&slits, wide, table.strands()));
            }
        }
        What::Glass { kind: Kind::Lens { high, .. }, frame } if even && covers(thing.at, high + frame) => {
            if let (Shine::One(_), true, Some(focus)) = (shine, wide == 0.0, table.focus()) {
                out.extend(check_focus(&table.strands()[0].flat, 1, 2.0 * high, focus.x - thing.at.x));
            }
        }
        What::Dust { .. } if wide == 0.0 && table.strands().len() > 2 => {
            out.extend(check_dust(table, thing, half))
        }
        What::Rough { half, deep, .. } if even && covers(thing.at, half) => {
            // The way through must differ by more than a wave from place to place.
            if deep * (GLASSES[0].index(table.strands()[0].wave()) - 1.0) > 0.9 * table.strands()[0].wave() {
                out.push(check_speckle(table));
            }
        }
        _ => {}
    }
    out
}

/// Light that comes back together from two arms, some of it to the meter and the
/// rest towards the lamp.
fn check_arms(table: &Table, arms: &Arms) -> Option<Verdict> {
    let lamp = table.things().iter().find(|p| p.shines())?;
    if table.strands().iter().any(|s| s.tilt() != 0.0) {
        return None;
    }
    let near = What::Meter { half: 0.6e-6 };
    let ahead = Piece { what: near, ..arms.meter };
    let back = Piece { what: near, at: lamp.at - v3(0.4e-6, 0.0, 0.0), angle: 0.0 };
    let mut out = vec![];
    for (s, (a, b)) in table.strands().iter().zip(table.meter(&ahead).into_iter().zip(table.meter(&back))) {
        let turns = arms.ahead(s.wave(), V3::ZERO);
        let says = cos(PI * turns) * cos(PI * turns);
        // Where it changes fast with the way, so does the error.
        enter(&mut out, verdict("OPT-13", None, a / (a + b) - says, 0.0, 0.1, "of the light"));
    }
    out.pop()
}

/// How narrow the first bright place beside the middle is.
fn check_sharp(slits: &Slits, strand: &Strand) -> Option<Verdict> {
    let first = strand.wave() / slits.apart;
    if slits.count < 3 || first * (1.0 + 1.0 / slits.count as f64) > 0.97 || slits.width > 0.7 * slits.apart {
        return None;
    }
    let far = strand.far();
    let gap = 1.0 / slits.count as f64;
    let dark = |side: f64| {
        let ends = [1.0 + side * 0.6 * gap, 1.0 + side * 1.4 * gap].map(|x| x * first);
        extreme(&far, ends[0].min(ends[1]), ends[0].max(ends[1]), false) / first
    };
    let found = (dark(1.0) - dark(-1.0)) / 2.0 / gap;
    Some(verdict("OPT-16", None, found - 1.0, 0.0, 0.05, "λ/(mN)"))
}

/// How much stripes of two slits stand out in light from a wide lamp.
fn check_step(slits: &Slits, wide: f64, strands: &[Strand]) -> Verdict {
    let wave = strands[0].wave();
    let all: Vec<_> = strands.iter().map(|s| (s.share, s.far())).collect();
    let far = |sin: f64| all.iter().map(|(share, far)| share * far(sin)).sum::<f64>();
    // Between the middle and the first bright places, for the light that each slit
    // alone sends there.
    let beside = 0.5 * wave / slits.apart;
    let one = Slits { count: 1, ..*slits };
    let (middle, between) = (far(0.0), (far(beside) + far(-beside)) / 2.0 / one.far(beside, wave));
    let found = (middle - between) / (middle + between);
    let x = PI * slits.apart * wide / wave;
    verdict("OPT-17", None, found - sin(x) / x, 0.0, 0.08, "")
}

/// How the light thrown aside by dust grows towards short waves.
fn check_dust(table: &Table, dust: &Piece, beam: f64) -> Option<Verdict> {
    let What::Dust { half, radius, count, .. } = dust.what else { return None };
    let bits: Vec<V3> = dust.bits().into_iter().map(|b| dust.outwards(b)).collect();
    // Two lines beside the dust, as far from the beam as the table allows.
    let room = table.margin() + 0.3e-6;
    let heights = [room, table.size().y - room];
    if heights.iter().any(|y| (y - dust.at.y).abs() < beam.max(half[1]) + 1.2e-6) {
        return None;
    }
    let cell = table.strands()[0].flat.side();
    let spot = |i: i32, y: f64| v3(dust.at.x + f64::from(i) * 2.0 * cell, y, 0.0);
    let spots: Vec<V3> = heights.iter().flat_map(|&y| (-40..=40).map(move |i| spot(i, y))).collect();
    let index = |r: &V3| (r.x / cell).round() as usize + table.cells()[0] * (r.y / cell).round() as usize;
    const TURNS: usize = 36;
    let (mut points, mut exact) = (vec![], vec![]);
    for s in table.strands() {
        let (bright, k) = (s.flat.bright(), TAU / s.wave());
        let found: f64 = spots.iter().map(|r| bright(index(r))).sum();
        // What one bit throws to each side, by the exact sum of round waves.
        let glass = GLASSES[0].index(s.wave()) / AIR;
        let aside: Vec<f64> =
            (0..=TURNS).map(|i| rod(radius, glass, s.wave(), PI * i as f64 / TURNS as f64)).collect();
        // Light that meets a second bit, or light too faint beside the beam, is
        // another story.
        let lost = aside.iter().sum::<f64>() * TAU / aside.len() as f64 * count as f64 / (2.0 * half[1]);
        if lost > 1.2 || lost < 0.05 {
            return None;
        }
        // Where the bits happen to stand makes speckles. Huygens' wavelets, one
        // from each bit and all of the same strength, have the same ones.
        let (mut same, mut thrown, mut plain) = (0.0, 0.0, 0.0);
        for r in &spots {
            let mut sum = Complex::default();
            for b in &bits {
                let way = *r - *b;
                let far = way.length();
                sum = sum + Complex::turned(k * (b.x + far)) * (1.0 / far.sqrt());
                let turn = fs_core::math::acos((way.x / far).clamp(-1.0, 1.0)) / PI * TURNS as f64;
                thrown += aside[turn.round() as usize] / far;
                plain += 1.0 / far;
            }
            same += sum.square();
        }
        points.push((ln(s.wave()), ln(found / same)));
        exact.push((ln(s.wave()), ln(thrown / plain)));
    }
    let (found, exact) = (-slope(&points) - 3.0, -slope(&exact) - 3.0);
    // Light that meets two bits blurs the speckles, so the power is off by 0.5 on
    // average over many clouds of this size.
    const NOISE: f64 = 1.5;
    let why = (exact.abs() > NOISE).then_some(
        "Rayleigh's law needs bits much smaller than a wave. Here they are too large, and throw the other \
         colours aside too.",
    );
    let (expected, tolerance) = if why.is_some() { (exact, NOISE) } else { (0.0, NOISE + exact.abs()) };
    Some(verdict("OPT-14", why, found, expected, tolerance, "in the power of 1/λ"))
}

/// Of the straight line with the least sum of squares.
fn slope(points: &[(f64, f64)]) -> f64 {
    let n = points.len() as f64;
    let mean = points.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n));
    let sums = points.iter().fold((0.0, 0.0), |s, p| {
        let x = p.0 - mean.0;
        (s.0 + x * (p.1 - mean.1), s.1 + x * x)
    });
    sums.0 / sums.1
}

/// How grainy light looks behind rough glass, over the directions near straight
/// ahead.
fn check_speckle(table: &Table) -> Verdict {
    const WIDE: f64 = 0.36;
    const N: usize = 240;
    let all: Vec<_> = table.strands().iter().map(|s| (s.share, s.far())).collect();
    let far = |sin: f64| all.iter().map(|(share, far)| share * far(sin)).sum::<f64>();
    let bright: Vec<f64> = (0..=N).map(|i| far(WIDE * (2.0 * i as f64 / N as f64 - 1.0))).collect();
    let mean = bright.iter().sum::<f64>() / bright.len() as f64;
    let spread = bright.iter().map(|b| (b - mean) * (b - mean)).sum::<f64>() / bright.len() as f64;
    let found = spread.sqrt() / mean;
    // Two parts of a lamp give patterns that differ once they are further apart
    // than one grain is wide.
    let strands = table.strands();
    let high = table.size().y - 2.0 * table.margin();
    let shared = |a: &Strand, b: &Strand| {
        let x = PI * high * (sin(a.tilt()) - sin(b.tilt())) / a.wave();
        let same = if x.abs() < 1e-9 { 1.0 } else { sin(x) / x };
        if a.wave() == b.wave() { a.share * b.share * same * same } else { 0.0 }
    };
    let grain: f64 =
        strands.iter().flat_map(|a| strands.iter().map(move |b| shared(a, b))).sum::<f64>().sqrt();
    let says = 1.0 / (strands.len() as f64).sqrt();
    let why = (grain > 1.15 * says).then_some(
        "The law needs patterns that have nothing to do with each other. Here the parts of the lamp are so \
         close together that their patterns overlap.",
    );
    let expected = if why.is_some() { grain - says } else { 0.0 };
    verdict("OPT-15", why, found - says, expected, 0.55 * grain, "")
}
