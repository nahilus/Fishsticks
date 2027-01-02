//! The Earth and the Moon as balls, lit from one side.

use super::{BLUE, Color32, Painter, Pos2, Rect, Vec2};
use crate::optics::Slide;
use fs_core::math::{TAU, asin, atan2, cos, sin};
use fs_core::{V3, v3};

/// Dots across a picture of a ball.
const DOTS: usize = 170;

/// Where there is land, in squares of 10°: from 90° north down, and from 180°
/// west to the east. Drawn by hand, and only good enough to know the place.
const LAND: [&[u8; 36]; 18] = [
    b"...........####.....................",
    b"......#####.###........#...####.....",
    b".###########.##.#..####.############",
    b"..#..#######.....####.###########.#.",
    b".....#######.....####.#########.....",
    b"......####.......###.##########.....",
    b".......#.#......######.#.#####......",
    b"........##......#######..#.##.#.....",
    b"..........###....######....###......",
    b"..........#####....###......####....",
    b"..........####.....####.......###...",
    b"...........###.....###.......####...",
    b"...........##......##........#..#..#",
    b"..........##......................#.",
    b"...........#........................",
    b"...........#..........###########...",
    b"##.######################.########..",
    b"####################################",
];

/// How much land there is at a place, smoothly, from its direction on the
/// globe: x where the equator meets Greenwich, z to the north.
fn land(e: V3) -> f64 {
    let x = (atan2(e.y, e.x) / TAU + 0.5) * 36.0 - 0.5;
    let y = ((0.25 - asin(e.z.clamp(-1.0, 1.0)) / TAU) * 36.0 - 0.5).clamp(0.0, 16.999);
    let (i, k) = (x.floor(), y.floor());
    let at = |i: f64, k: f64| f64::from(LAND[k as usize][i.rem_euclid(36.0) as usize] == b'#');
    let (a, b) = (x - i, y - k);
    (at(i, k) * (1.0 - a) + at(i + 1.0, k) * a) * (1.0 - b)
        + (at(i, k + 1.0) * (1.0 - a) + at(i + 1.0, k + 1.0) * a) * b
}

/// A ball as a picture. `ink` gives red, green and blue for a direction as we
/// see it: x to the right, y up, and z towards us.
fn ball(slide: &mut Slide, painter: &Painter, at: Pos2, radius: f32, ink: impl Fn(V3) -> [f64; 3]) {
    let one = |i: usize| {
        let place = |k: usize| (k as f64 + 0.5) / DOTS as f64 * 2.0 - 1.0;
        let (x, y) = (1.02 * place(i % DOTS), -1.02 * place(i / DOTS));
        let far = (x * x + y * y).sqrt();
        // One dot wide, the edge fades.
        let whole = ((1.0 - far) * DOTS as f64 / 2.0 + 0.5).clamp(0.0, 1.0);
        if whole == 0.0 {
            return Color32::TRANSPARENT;
        }
        let n = v3(x, y, (1.0 - far * far).max(0.0).sqrt());
        let [r, g, b] = ink(n).map(|c| (255.0 * c.clamp(0.0, 1.0)) as u8);
        Color32::from_rgb(r, g, b).gamma_multiply(whole as f32)
    };
    let room = Rect::from_center_size(at, Vec2::splat(2.04 * radius));
    slide.show(painter, room, [DOTS, DOTS], (0..DOTS * DOTS).map(one).collect());
}

/// The Earth. `axes` are its directions to Greenwich at the equator, to 90° east,
/// and to the north, as we see them, and `sun` is the way to the Sun.
pub fn earth(slide: &mut Slide, painter: &Painter, at: Pos2, radius: f32, axes: [V3; 3], sun: V3) {
    ball(slide, painter, at, radius, |n| {
        let e = v3(n.dot(axes[0]), n.dot(axes[1]), n.dot(axes[2]));
        let ice = e.z.abs() > 0.955 && (e.z < 0.0 || land(e) > 0.2) || e.z < -0.92;
        let base = match land(e) {
            _ if ice => [0.90, 0.94, 0.96],
            l if l > 0.5 => [0.36, 0.60, 0.36],
            _ => [0.17, 0.42, 0.62],
        };
        let light = 0.16 + 0.92 * smooth(n.dot(sun));
        base.map(|c| c * light)
    });
}

/// Night to day, with a little dusk between.
fn smooth(up: f64) -> f64 {
    ((up + 0.03) / 0.12).clamp(0.0, 1.0) * (0.62 + 0.38 * up.max(0.0))
}

/// Dark plains on the side of the Moon that we see: east, north, and size, in
/// degrees and in radii of the Moon.
const PLAINS: [[f64; 3]; 10] = [
    [-16.0, 33.0, 0.31],
    [17.0, 28.0, 0.19],
    [31.0, 8.0, 0.23],
    [59.0, 17.0, 0.14],
    [-56.0, 18.0, 0.30],
    [-45.0, 0.0, 0.24],
    [-39.0, -24.0, 0.12],
    [-16.0, -20.0, 0.18],
    [51.0, -7.0, 0.18],
    [35.0, -15.0, 0.09],
];

/// The Moon as we see it, north up. `shadow` tells how much of the Sun the Earth
/// hides at a place on it, in units of its radius to the right and up.
pub fn moon(
    slide: &mut Slide,
    painter: &Painter,
    at: Pos2,
    radius: f32,
    sun: V3,
    shadow: impl Fn(f64, f64) -> f64,
) {
    let plains = PLAINS.map(|[east, north, size]| {
        let (a, b) = (east * TAU / 360.0, north * TAU / 360.0);
        (v3(cos(b) * sin(a), sin(b), cos(b) * cos(a)), size)
    });
    ball(slide, painter, at, radius, |n| {
        let dark = plains.iter().map(|(c, size)| ((size - (n - *c).length()) / 0.05).clamp(0.0, 1.0));
        let base = 0.86 - 0.26 * dark.fold(0.0, f64::max);
        let day = ((n.dot(sun) + 0.01) / 0.10).clamp(0.0, 1.0);
        let hidden = shadow(n.x, n.y);
        // In the shadow, a little red light still comes round the Earth.
        let light = |c: f64, red: f64| base * (0.07 + day * (0.95 * c * (1.0 - hidden) + red * hidden));
        [light(1.0, 0.42), light(0.98, 0.13), light(0.92, 0.07)]
    });
}

/// A small Moon, half of it lit, as seen from above.
pub fn small_moon(painter: &Painter, at: Pos2, radius: f32, sun: Vec2) {
    painter.circle_filled(at, radius, Color32::from_gray(0x3A));
    let turn = sun.angle();
    let half = (0..=16).map(|i| {
        let a = turn + std::f32::consts::PI * (i as f32 / 16.0 - 0.5);
        at + Vec2::angled(a) * radius
    });
    let light = Color32::from_rgb(0xE4, 0xE2, 0xD6);
    painter.add(super::Shape::convex_polygon(half.collect(), light, super::Stroke::NONE));
    painter.circle_stroke(at, radius, super::Stroke::new(1.0, BLUE.gamma_multiply(0.5)));
}
