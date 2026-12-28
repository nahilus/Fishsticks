//! Laws of stars, planets seen from afar, galaxies and the universe. See
//! docs/laws/astronomy.md.

use crate::{Verdict, verdict};
use fs_core::constants::{EARTH_RADIUS, NATURE};
use fs_core::math::{PI, TAU, acos, cos};
use fs_core::{V3, v3};
use fs_stars::balance::dead;
use fs_stars::life::Life;
use fs_stars::sky::{Far, Wink, stretch, stretch_by_crests};
use fs_stars::universe::NOW;
use fs_stars::{AU, Galaxy, Matter, Near, Star, Universe, near};
use std::sync::LazyLock;

const DEGREE: f64 = PI / 180.0;

/// Shells of matter: energy, and gravity against pressure.
pub fn check_star(star: &Star, accuracy: f64) -> Vec<Verdict> {
    let percent = 100.0 / star.scale();
    // Shocks cost some digits, and the last plunge into a black hole more.
    let slack = accuracy
        * match star.matter {
            Matter::Crowded if star.gone > 0 => 60.0,
            Matter::Crowded => 10.0,
            _ => 4.0,
        };
    let mut out =
        vec![verdict("ENE-1", None, percent * star.error(), 0.0, 100.0 * slack, "% of gravity's energy")];
    // By Newton's gravity, so not for neutron stars.
    if star.matter != Matter::Crowded
        && let Some([forces, motion]) = star.balance()
    {
        let near = 100.0 * (accuracy * (1.0 + forces.abs().max(motion.abs())));
        let still = motion.abs() < 2e-3;
        let why = (!still).then_some(if motion < 0.0 {
            "The two are equal only when nothing moves. Here gravity is stronger, and pulls it together."
        } else {
            "The two are equal only when nothing moves. Here pressure is stronger, and drives it apart."
        });
        let expected = if still { 0.0 } else { 100.0 * motion };
        let near = if still { near + 0.2 } else { near };
        out.push(verdict("AST-1", why, 100.0 * forces, expected, near, "% of gravity's part"));
    }
    out.extend(check_edge(star));
    out
}

/// A star in which nothing pushes back, `fell` seconds after it was let go at
/// `from`: its surface against the exact answer for a fall from rest.
pub fn check_motion(star: &Star, from: f64, fell: f64) -> Option<Verdict> {
    let x = star.radius() / from;
    if star.push || x >= 1.0 || x < 0.05 {
        return None;
    }
    let whole = PI / 2.0 * (from * from * from / (2.0 * NATURE.g * star.mass())).sqrt();
    let says = whole * 2.0 / PI * (acos(x.sqrt()) + (x * (1.0 - x)).sqrt());
    Some(verdict("AST-2", None, 100.0 * (fell - says) / whole, 0.0, 0.5, "% of the time"))
}

/// Rest mass, radius of half of it, and density in the middle, for dead stars
/// that can stand.
static STANDING: LazyLock<Vec<[f64; 3]>> = LazyLock::new(|| {
    let (a, b) = (fs_core::math::ln(3e8), fs_core::math::ln(2.3e18));
    let one = |i: i32| {
        let middle = fs_core::math::exp(a + (b - a) * f64::from(i) / 239.0);
        let (whole, layers) = dead(middle, true);
        let half = 0.5 * whole.rest;
        let k = layers.partition_point(|l| l[1] < half);
        let (p, q) = (layers[k - 1], layers[k]);
        let cube = |x: f64| x * x * x;
        let r3 = cube(p[0]) + (cube(q[0]) - cube(p[0])) * (half - p[1]) / (q[1] - p[1]);
        [whole.rest, fs_core::math::cbrt(r3), middle]
    };
    let all: Vec<[f64; 3]> = (0..240).map(one).collect();
    // Where more density in the middle holds more mass.
    all.windows(2).filter(|w| w[1][0] > w[0][0]).map(|w| w[0]).collect()
});

/// The radius of half the mass of a dead star at rest, from the balance of
/// forces, for one of electrons (`false`) or of neutrons.
pub fn standing(rest: f64, neutrons: bool) -> Option<f64> {
    let on = |s: &&[f64; 3]| (s[2] > 1e15) == neutrons;
    let these: Vec<_> = STANDING.iter().filter(on).collect();
    let w = these.windows(2).find(|w| (w[0][0]..w[1][0]).contains(&rest))?;
    Some(w[0][1] + (w[1][1] - w[0][1]) * (rest - w[0][0]) / (w[1][0] - w[0][0]))
}

/// A dead star that has come to rest, against its balance of forces solved in
/// another way.
pub fn check_dead(star: &Star) -> Option<Verdict> {
    let n = star.shells();
    if star.gone > 0 || star.motion() > 1e-5 * star.depth().abs() {
        return None;
    }
    let rest: f64 = star.rest.iter().sum();
    let mut inside = 0.0;
    let k = (0..n).find(|&j| {
        inside += star.rest[j];
        inside >= 0.5 * rest
    })?;
    let cube = |x: f64| x * x * x;
    let part = 1.0 - (inside - 0.5 * rest) / star.rest[k];
    let r = fs_core::math::cbrt(cube(star.r[k]) + (cube(star.r[k + 1]) - cube(star.r[k])) * part);
    let says = standing(rest, star.rho[0] > 1e15)?;
    // Few and thick shells, and near its limit a small change matters a lot.
    Some(verdict("AST-3", None, 100.0 * (r / says - 1.0), 0.0, 6.0, "%"))
}

/// Where light last got away from a star that fell in, against its mass.
pub fn check_edge(star: &Star) -> Option<Verdict> {
    let [r, mass] = star.edge?;
    let says = 2.0 * NATURE.g * mass / (NATURE.c * NATURE.c);
    Some(verdict("AST-4", None, 100.0 * (r / says - 1.0), 0.0, 2.0, "%"))
}

/// How far a star is, from its shift and from its light.
pub fn check_far(far: &Far) -> Vec<Verdict> {
    let mut out = vec![];
    if far.sent > 0 {
        let expected = far.expected();
        let off = far.caught as f64 - expected;
        out.push(verdict("AST-5", None, off, 0.0, 5.0 * expected.sqrt() + 3.0, "flashes"));
    }
    if let Some(p) = far.parallax() {
        // The formula takes the angle for its tangent.
        let ratio = AU / far.distance;
        let off = 100.0 * (AU / p / far.distance - 1.0);
        out.push(verdict("AST-6", None, off, 0.0, 100.0 * (ratio * ratio + 2e-4), "%"));
    }
    out
}

/// What a star has shone while hydrogen burned in the middle, against what
/// there was to burn.
pub fn check_life(life: Life) -> Verdict {
    let burnt = 10.0 * life.fuel();
    verdict("AST-7", None, burnt - 35.0, 0.0, 25.0, "% of the hydrogen, from 35")
}

pub fn check_wink(wink: &Wink) -> Vec<Verdict> {
    let k = wink.planet / wink.star;
    let (depth, plain) = (100.0 * wink.depth(), 100.0 * k * k);
    let even = wink.dims == [0.0; 2];
    // Only for a planet that passes wholly in front.
    if wink.above + k > 1.0 {
        return vec![];
    }
    let there = 100.0 * wink.depth_there();
    let why = (!even).then_some("This formula is for a star that is equally bright all over. Here it is darker near its edge, as real stars are.");
    let expected = if even { 0.0 } else { there - plain };
    // The star's light changes a little across the planet.
    let slack = plain * (0.004 + if even { 0.0 } else { 2.0 * k * k + 0.25 * wink.above * k });
    vec![verdict("AST-8", why, depth - plain, expected, slack, "%")]
}

pub fn check_galaxy(galaxy: &Galaxy, accuracy: f64) -> Vec<Verdict> {
    let mut out = vec![];
    let off = 100.0 * galaxy.spin_error();
    out.push(verdict("ROT-2", None, off, 0.0, 100.0 * accuracy, "%"));
    // Of the stars on round paths, the one whose speed is furthest off.
    let round = |r: V3, v: V3| {
        let (far, fast) = (r.length(), v.length());
        r.dot(v).abs() < 2e-3 * far * fast
    };
    let need = |r: f64| galaxy.speed(r);
    let all = galaxy.stars.iter();
    let off = all.map(|s| (round(s.r, s.v), s.v.length() / need(s.r.length()) - 1.0));
    let worst = |x: f64, y: f64| if y.abs() > x.abs() { y } else { x };
    let (mut calm, mut any) = (0.0, 0.0);
    let mut count = 0;
    for (on, off) in off {
        any = worst(any, off);
        if on {
            (calm, count) = (worst(calm, off), count + 1);
        }
    }
    // While most go round on circles.
    if 2 * count > galaxy.stars.len() && any.abs() < 0.02 {
        out.push(verdict("AST-9", None, 100.0 * calm, 0.0, 2.0, "%"));
    } else {
        // A star that goes too fast for a circle moves outwards faster and
        // faster. The one furthest out tells most.
        let far = |i: &usize| galaxy.stars[*i].r.length();
        if let Some(i) = (0..galaxy.stars.len()).max_by(|a, b| far(a).total_cmp(&far(b))) {
            let s = galaxy.stars[i];
            let (r, circle) = (s.r.length(), need(s.r.length()));
            let across = fs_core::math::cross_z(s.r, s.v) / r;
            let found = across * across / (circle * circle) - 1.0;
            // From where it is a little before and after.
            let dt = 0.01 * r / circle;
            let one = Galaxy { stars: vec![s], ..galaxy.clone() };
            let at = |dt: f64| {
                let mut g = one.clone();
                g.step(dt);
                g.stars[0].r.length()
            };
            let outwards = (at(dt) + at(-dt) - 2.0 * r) / (dt * dt);
            let says = outwards * r / (circle * circle);
            let why = Some(
                "This formula is for round paths. Here many stars leave their circles, since the pull does not fit their speed.",
            );
            out.push(verdict("AST-9", why, 100.0 * found, 100.0 * says, 0.1 + 0.1 * found.abs(), "%"));
        }
    }
    out
}

/// How space grows: `apart` and `later` are distances between galaxies before
/// and after `took` seconds.
pub fn check_growth(u: &Universe, apart: &[f64], later: &[f64], took: f64) -> Vec<Verdict> {
    let mut out = vec![];
    out.push(verdict("AST-11", None, 100.0 * u.error(), 0.0, 0.1, "% of the growth"));
    if took > 0.0 {
        let one = |(a, b): (&f64, &f64)| {
            let (v, d) = ((b - a) / took, 0.5 * (a + b));
            (v - u.hubble() * d).abs() / (d * NOW)
        };
        let worst = apart.iter().zip(later).map(one).fold(0.0, f64::max);
        // H itself changes a little during the step.
        let slack = 2.0 * took * (u.hubble() * u.hubble() + NOW * NOW) / NOW + 1e-6;
        out.push(verdict("AST-10", None, 100.0 * worst, 0.0, 100.0 * slack, "% of today's growth"));
    }
    out
}

/// Light that set out when space had the size `from`, by following two crests.
pub fn check_stretch(u: &Universe, from: f64, far: f64) -> Option<Verdict> {
    let [longer, now] = u.stretched(from, far)?;
    Some(verdict("AST-12", None, 100.0 * (longer * from / now - 1.0), 0.0, 0.6, "%"))
}

/// Light of a star that moves away at `v`.
pub fn check_shift(v: f64) -> Verdict {
    let off = stretch_by_crests(v) / stretch(v) - 1.0;
    verdict("WAV-7", None, 100.0 * off, 0.0, 1e-9, "%")
}

/// A place on the Earth on one day of the year.
pub fn check_place(latitude: f64, season: f64, tilt: f64) -> Vec<Verdict> {
    let over = near::overhead(season, tilt);
    // The highest that the Sun stands, by looking all day.
    let best = (-720..720).map(|i| near::height(latitude, season, TAU * f64::from(i) / 1440.0, tilt));
    let best = best.fold(-PI, f64::max);
    let says = PI / 2.0 - (latitude - over).abs();
    let (long, formula) =
        (near::daylight(latitude, season, tilt), near::daylight_formula(latitude, season, tilt));
    let near_pole =
        latitude.abs() + over.abs() > 89.0 * DEGREE && latitude.abs() + over.abs() < 91.0 * DEGREE;
    vec![
        verdict("AST-13", None, (best - says) / DEGREE, 0.0, 1e-6, "°"),
        // It is looked at once a minute.
        verdict("AST-14", None, 60.0 * (long - formula), 0.0, if near_pole { 200.0 } else { 3.0 }, "minutes"),
    ]
}

pub fn check_moon(near: &Near) -> Verdict {
    let says = 0.5 * (1.0 - cos(near.apart()));
    // The Sun is 389 times further than the Moon, not endlessly far.
    verdict("AST-15", None, 100.0 * (near.lit() - says), 0.0, 0.5, "%")
}

/// The pull that stretches the Earth, for a body so far away, on the side below
/// it.
pub fn check_tide(mass: f64, far: f64) -> Verdict {
    let found = near::tide(mass, V3::X * far, v3(EARTH_RADIUS, 0.0, 0.0)).x;
    let says = 2.0 * NATURE.g * mass * EARTH_RADIUS / (far * far * far);
    let ratio = EARTH_RADIUS / far;
    // The next term of the series is 3/2 r/d of the first.
    let near = 1.5 * ratio + 4.0 * ratio * ratio;
    let off = 100.0 * (found / says - 1.0);
    if near > 0.1 {
        return verdict(
            "AST-16",
            Some(
                "This formula is for a body that is far away. Here it is so close that the near side is pulled much more strongly than the formula says.",
            ),
            off,
            150.0 * ratio,
            1000.0 * ratio * ratio,
            "%",
        );
    }
    verdict("AST-16", None, off, 0.0, 100.0 * near, "%")
}
