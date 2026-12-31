//! The net that shows how masses bend space and time: a level sheet through the
//! middle of the scene, which sinks where clocks go slower. It shows only that.
//! Nothing rolls down it, and it follows the masses as they move.

use super::View;
use super::effects::length;
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Vec2};
use fs_core::math::{log10_floor, pow};
use fs_core::{V3, v3};
use fs_space::World;

const YEAR: f64 = 3.155_76e7;
/// Beyond this the simple sum of the masses is not right any more.
const MOST: f64 = 0.1;
/// Squares each way from the middle, and points on a line in each.
const SQUARES: i32 = 20;
const FINE: i32 = 4;
/// Squares that it sinks before it is cut off, so that it stays in the picture.
const DEEPEST: f64 = 4.0;

/// The next 1, 2 or 5 with zeros, at or above.
pub fn round_up(x: f64) -> f64 {
    let ten = pow(10.0, f64::from(log10_floor(x)));
    [1.0, 2.0, 5.0, 10.0].map(|k| k * ten).into_iter().find(|&r| r >= x * (1.0 - 1e-9)).unwrap_or(10.0 * ten)
}

/// Metres of a square, and the part that a clock loses where the net sinks by
/// one square.
fn scale(world: &World, camera: &Camera3, part: f64) -> (f64, f64) {
    let seen = camera.distance * camera.lens;
    let square = round_up(seen / 12.0);
    // The deepest that a line of the net can show, one square from a middle.
    let deepest =
        |i: usize| world.seen(i, part).map(|(b, at)| world.bent(at + V3::X * square.max(b.radius), part));
    let most = (0..world.count()).filter_map(deepest).fold(1e-300, f64::max).min(MOST);
    (square, round_up(most / 2.0))
}

pub fn draw(world: &World, p: &mut Picture, camera: &Camera3, from: V3, part: f64) {
    let (square, one) = scale(world, camera, part);
    // It lies under what is looked at, and does not slide along with it.
    let near = |x: f64| (x / square).round() * square;
    let middle = v3(near(camera.centre.x), 0.0, near(camera.centre.z));
    if camera.flat {
        // From above no depth shows, so there it is a shade.
        let half = 0.5 * square;
        for i in -2 * SQUARES..2 * SQUARES {
            for k in -2 * SQUARES..2 * SQUARES {
                let at = middle + v3(f64::from(i) * half, 0.0, f64::from(k) * half);
                let bent = world.bent(at + v3(0.5 * half, 0.0, 0.5 * half) + from, part) / one;
                let shade =
                    blend(theme::ink(theme::PAPER), theme::ink(theme::MOMENTUM), (0.22 * bent).min(0.7));
                let corner = |x: f64, z: f64| at + v3(x, -square, z);
                p.face(&[corner(0.0, 0.0), corner(half, 0.0), corner(half, half), corner(0.0, half)], shade);
            }
        }
    }
    let ink = blend(theme::ink(theme::MOMENTUM), theme::ink(theme::PAPER), 0.45);
    let deep = theme::ink(theme::MOMENTUM);
    for across in [false, true] {
        for line in -SQUARES..=SQUARES {
            let mut points: Vec<V3> = vec![];
            let mut most = 0.0f64;
            for k in -SQUARES * FINE..=SQUARES * FINE {
                let (a, b) = (f64::from(line) * square, f64::from(k) * square / f64::from(FINE));
                let at = middle + if across { v3(a, 0.0, b) } else { v3(b, 0.0, a) };
                let bent = world.bent(at + from, part);
                let shown = bent < MOST && bent < DEEPEST * one;
                if shown {
                    points.push(at - V3::Y * (square * bent / one));
                    most = most.max(bent / one);
                }
                if !shown || points.len() > FINE as usize || k == SQUARES * FINE {
                    let shade = blend(ink, deep, (0.6 * most).min(1.0));
                    p.path(&points, 1.0 + (0.8 * most).min(1.4) as f32, shade);
                    points = if shown { points.split_off(points.len() - 1) } else { vec![] };
                    most = 0.0;
                }
            }
        }
    }
}

/// A time as people say it.
fn time(s: f64) -> String {
    let two = |x: f64| {
        let digits = (1 - log10_floor(x)).clamp(0, 2) as usize;
        format!("{x:.digits$}")
    };
    match s {
        s if s >= 86_400.0 => format!("{} days", two(s / 86_400.0)),
        s if s >= 3600.0 => format!("{} hours", two(s / 3600.0)),
        s if s >= 60.0 => format!("{} minutes", two(s / 60.0)),
        s if s >= 0.1 => format!("{} s", two(s)),
        s if s >= 1e-3 => format!("{} thousandths of a second", two(s * 1e3)),
        s if s >= 1e-6 => format!("{} millionths of a second", two(s * 1e6)),
        s if s >= 1e-9 => format!("{} billionths of a second", two(s * 1e9)),
        _ => "less than a billionth of a second".into(),
    }
}

/// One in so many, as people say it.
fn one_in(part: f64) -> String {
    match 1.0 / part {
        n if n < 1e4 => format!("1 part in {n:.0}"),
        n if n < 1e6 => format!("1 part in {:.0} thousand", n / 1e3),
        n if n < 1e9 => format!("1 part in {:.0} million", n / 1e6),
        n if n < 1e12 => format!("1 part in {:.0} billion", n / 1e9),
        _ => "less than 1 part in a million million".into(),
    }
}

/// What the net means, and what it is like under the pointer.
pub fn words(world: &World, painter: &Painter, rect: Rect, view: &View, from: V3, part: f64) {
    let (square, one) = scale(world, &view.camera, part);
    let mut lines = vec![];
    if let Some(at) = view.at.and_then(|p| view.camera.on_plane(p, V3::ZERO, V3::Y)) {
        let bent = world.bent(at + from, part);
        lines.push(if bent < MOST {
            format!("Here a clock loses {} a year,", time(bent * YEAR))
        } else {
            "So close, this simple net is not right any more.".into()
        });
        if bent < MOST {
            lines.push(format!("and a metre is longer by {}.", one_in(bent)));
        }
    } else {
        lines.push("Point at the net to read it.".into());
    }
    lines.push(if view.camera.flat {
        format!("Darkest: a clock loses {} a year or more.", time(3.2 * one * YEAR))
    } else {
        format!("One square down: a clock loses {} a year.", time(one * YEAR))
    });
    lines.push(format!("A square is {} wide.", length(square)));
    lines.push("Speed and spin bend it too, but are left out here.".into());
    let first = if view.at.is_some() { 2 } else { 0 };
    card(painter, rect, lines, |i| if i < first { theme::INK } else { theme::SOFT_INK });
}

/// Lines on a card at the lower left, above the bar.
pub fn card(painter: &Painter, rect: Rect, lines: Vec<String>, ink: impl Fn(usize) -> Color32) {
    // In so low a view, as in the pictures of the catalog, it would cover the scene.
    if rect.height() < 352.0 {
        return;
    }
    let font = FontId::proportional(12.5);
    let wide = (rect.width() - 40.0).min(330.0);
    let one = |(i, l)| painter.layout(l, font.clone(), ink(i), wide);
    let made: Vec<_> = lines.into_iter().enumerate().map(one).collect();
    let size = made.iter().fold(Vec2::ZERO, |s, g| Vec2::new(s.x.max(g.size().x), s.y + g.size().y));
    // The bar grows a row where it is narrow. Its open list covers this for a moment.
    let bar = painter.ctx().memory(|m| m.area_rect(eframe::egui::Id::unique("lab")));
    let above = bar.filter(|b| b.height() < 160.0).map_or(f32::INFINITY, |b| b.top() - 6.0);
    let foot = Pos2::new(rect.left() + 12.0, above.min(rect.bottom() - 125.0));
    let card = Align2::LEFT_BOTTOM.anchor_size(foot, size + Vec2::splat(14.0));
    painter.rect_filled(card, 8.0, theme::CARD.gamma_multiply(0.94));
    let mut at = card.min + Vec2::splat(7.0);
    for galley in made {
        let high = galley.size().y;
        painter.galley(at, galley, Color32::BLACK);
        at.y += high;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_clocks_on_the_ground_lose() {
        // On the Earth's surface a clock loses 0.022 s a year against one far away.
        let earth = super::super::setups::lone_earth();
        let world = World::new(&[earth], 1.0, 0.02, 1.0);
        let ground = V3::X * world.body(0).radius;
        let lost = world.bent(ground, 1.0) * YEAR;
        assert!((lost - 0.02195).abs() < 1e-4, "{lost}");
        assert_eq!(time(lost), "22 thousandths of a second");
        assert_eq!(one_in(world.bent(ground, 1.0)), "1 part in 1 billion");
    }

    #[test]
    fn round_numbers() {
        assert_eq!([0.9, 1.0, 1.7, 3.0, 7.0].map(round_up), [1.0, 1.0, 2.0, 5.0, 10.0]);
    }
}
