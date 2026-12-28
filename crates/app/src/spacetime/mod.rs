//! Relativity as labs. All of them run on one engine, `crates/sims/curved`: a
//! spacetime, and in it clocks, ships and light. A clock, a flash and a black
//! hole look the same in each. See docs/engine/curved.md.

mod disc;
mod fall;
mod funnel;
mod gps;
mod hole;
mod interval;
mod ripples;
mod sky;
mod stars;
mod straight;
mod throw;

use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, Vec2};

pub use disc::disc;
pub use fall::fall;
pub use funnel::funnel;
pub use gps::gps;
pub use hole::hole;
pub use interval::interval;
pub use ripples::ripples;
pub use sky::sky;
pub use stars::stars;
pub use straight::straight;
pub use throw::throw;

/// What the scenes of modern physics share.
use crate::modern::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, arrow, big, choose, either, new_row_if_narrow};

/// A clock. Its hand has turned `turns` times.
fn clock(painter: &Painter, at: Pos2, size: f32, turns: f64, ink: Color32) {
    painter.circle(at, size, Color32::from_rgb(0xEA, 0xF4, 0xFA), Stroke::new(0.22 * size, ink));
    let way =
        Vec2::angled(turns.rem_euclid(1.0) as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2);
    painter.line_segment([at, at + way * (0.75 * size)], Stroke::new(0.2 * size, Color32::BLACK));
}

/// A flash of light on its way.
fn flash(painter: &Painter, at: Pos2, bright: f32) {
    painter.circle_filled(at, 8.0, SUN.gamma_multiply(0.25 * bright));
    painter.circle_filled(at, 4.0, SUN.gamma_multiply(bright));
}

/// Black, with a warm rim.
fn dark(painter: &Painter, middle: Pos2, radius: f32) {
    for i in 1..=5 {
        let wide = radius * (1.0 + 0.09 * i as f32);
        painter.circle_filled(middle, wide, Color32::from_rgb(0xFF, 0xB3, 0x5C).gamma_multiply(0.10));
    }
    painter.circle(middle, radius, Color32::BLACK, Stroke::new(1.4, Color32::from_rgb(0xFF, 0xC9, 0x85)));
}

/// A broken line through many places.
fn broken(painter: &Painter, points: &[Pos2], stroke: Stroke) {
    painter.extend(Shape::dashed_line(points, stroke, 5.0, 5.0));
}
