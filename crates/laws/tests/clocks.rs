//! Clocks and light in the shared space, against numbers that were measured and
//! formulas that are known. See docs/engine/space.md.

use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{PI, ln};
use fs_core::{V3, v3};
use fs_laws::harness::close;
use fs_space::{Body, Effect, End, Kind, NewBody, Switch, USUAL, World};

const G: f64 = NATURE.g;
const C: f64 = NATURE.c;
const SUN: f64 = 6.957e8;
const AU: f64 = 1.495_978_707e11;
const SECOND: f64 = PI / 180.0 / 3600.0;

fn moving(body: Body, at: V3, velocity: V3) -> NewBody {
    NewBody { velocity, ..NewBody::new(body, at) }
}

fn earth() -> NewBody {
    NewBody::new(Body::new(Kind::Planet, EARTH_MASS, EARTH_RADIUS), V3::ZERO)
}

/// Round the Earth on a circle.
fn round(r: f64) -> NewBody {
    let v = (G * EARTH_MASS / r).sqrt();
    moving(Body::new(Kind::Ball, 2000.0, 30.0), V3::X * r, V3::Z * v)
}

/// Seconds by which the clocks of the rest gain on that of the first in a day.
fn gains(all: &[NewBody], step: f64) -> Vec<f64> {
    let day = 86_400.0;
    let mut w = World::new(all, step, USUAL, day);
    (0..(day / step) as usize).for_each(|_| w.step());
    assert!(w.error() < 1.0 && w.halt().is_none());
    w.clocks().iter().map(|c| c - w.clocks()[0]).collect()
}

#[test]
fn satellite_clocks_gain_38_millionths_of_a_second_a_day() {
    let (high, low) = (EARTH_RADIUS + 2.0e7, EARTH_RADIUS + 4.0e5);
    let day = gains(&[earth(), round(high), round(low)], 60.0);
    let says = |r: f64| 86_400.0 * G * EARTH_MASS / (C * C) * (1.0 / EARTH_RADIUS - 1.5 / r);
    close(day[1], says(high), 1e-6);
    close(day[2], says(low), 1e-6);
    assert_eq!((day[1] * 1e6).round(), 38.0);
    // The space station loses 25: low down, speed counts for more than height.
    assert_eq!((day[2] * 1e6).round(), -25.0);
}

#[test]
fn a_fast_clock_is_slow_by_gamma() {
    let far = Body::new(Kind::Ball, 1.0, 0.1);
    let v = 0.6 * C;
    let mut w = World::new(&[NewBody::new(far, V3::ZERO), moving(far, V3::Y, V3::X * v)], 1.0, 1.0, 1.0);
    (0..10).for_each(|_| w.step());
    close(10.0 + w.clocks()[1], 8.0, 1e-9);
    assert!(w.clocks()[0].abs() < 1e-9);
}

#[test]
fn an_oval_takes_and_gives_back() {
    // On an oval a clock goes slowest where it is lowest. Over whole rounds the sum
    // hangs on the length of the oval only: 3GM/2ac².
    let (a, e) = (2.656_175e7f64, 0.3);
    let near = a * (1.0 - e);
    let v = (G * EARTH_MASS * (1.0 + e) / near).sqrt();
    let body = Body::new(Kind::Ball, 2000.0, 3.0);
    let period = 2.0 * PI * (a * a * a / (G * EARTH_MASS)).sqrt();
    let step = period / 200.0;
    let mut w = World::new(&[earth(), moving(body, V3::X * near, V3::Z * v)], step, USUAL, period);
    let half: Vec<f64> = (0..2)
        .map(|_| {
            let was = w.clocks()[1];
            (0..100).for_each(|_| w.step());
            w.clocks()[1] - was
        })
        .collect();
    close(half[0] + half[1], -1.5 * G * EARTH_MASS / (a * C * C) * period, 1e-7);
    close(half[0], half[1], 1e-5);
}

#[test]
fn without_relativity_all_clocks_agree() {
    let mut w = World::new(&[earth(), round(2.6e7)], 60.0, USUAL, 86_400.0);
    w.set_switch(Effect::Relativity, Switch::Off);
    (0..100).for_each(|_| w.step());
    assert_eq!(w.clocks(), [0.0, 0.0]);
}

#[test]
fn clocks_change_nothing_that_moves() {
    // Set far apart from each other, things still go the very same way.
    let mut one = World::new(&[earth(), round(2.6e7)], 60.0, USUAL, 86_400.0);
    let mut two = one.clone();
    two.set_clocks(&[1e6, -3e4]);
    (0..200).for_each(|_| (one.step(), two.step()).1);
    for i in 0..2 {
        assert_eq!(one.place(i), two.place(i));
    }
}

// ---- light

fn alone(body: Body, velocity: V3) -> World {
    World::new(&[moving(body, V3::ZERO, velocity)], 1.0, USUAL, 1.0)
}

fn past(w: &World, b: f64, far: f64) -> fs_space::Ray {
    w.light(V3::Y * b, V3::X, [far, far], 1.0)
}

#[test]
fn starlight_at_the_edge_of_the_sun_turns_by_1_75_seconds() {
    let w = alone(Body::new(Kind::Star, SUN_MASS, SUN), V3::ZERO);
    let b = 1.0001 * SUN;
    let ray = past(&w, b, 1e4 * SUN);
    assert_eq!(ray.end, End::Away);
    close(ray.turned() / SECOND, 1.75, 2e-3);
    close(ray.turned(), 4.0 * G * SUN_MASS / (C * C * b), 1e-4);
    // Towards the Sun.
    assert!(ray.marks.last().unwrap().way.y < 0.0);
    // Twice as far out it turns half as much.
    close(past(&w, 2.0 * b, 1e4 * SUN).turned(), 0.5 * ray.turned(), 1e-4);
    // A little lower it lands on it.
    let hit = past(&w, 0.5 * SUN, 1e4 * SUN);
    assert_eq!(hit.end, End::On(0));
    close(hit.marks.last().unwrap().at.length(), SUN, 1e-6);
}

#[test]
fn radio_to_mars_and_back_comes_a_quarter_of_a_thousandth_second_late() {
    // Behind the Sun, as when the Viking landers were there: about 250 µs.
    let w = alone(Body::new(Kind::Star, SUN_MASS, SUN), V3::ZERO);
    let (b, mars) = (1.0001 * SUN, 1.524 * AU);
    let ray = w.light(V3::Y * b, V3::X, [AU, mars], 1.0);
    let late = 2.0 * ray.marks.last().unwrap().behind / C;
    let says = 4.0 * G * SUN_MASS / (C * C * C) * ln(4.0 * AU * mars / (b * b));
    close(late, says, 1e-3);
    close(late, 247e-6, 5e-3);
}

/// The angle by which light turns beside a mass, as an integral over the way of
/// Schwarzschild's spacetime, for a closest distance r₀ in units of GM/c².
fn exact(r0: f64) -> f64 {
    // With r = r₀/(1 − u²)-like steps the edge is smooth.
    let n = 20_000;
    let sum: f64 = (0..n)
        .map(|k| {
            let u = (k as f64 + 0.5) / n as f64;
            // 1/r = (1 − u²)/r₀
            let w = (1.0 - u * u) / r0;
            let edge = (1.0 - 2.0 / r0) / (r0 * r0);
            let under = edge - w * w * (1.0 - 2.0 * w);
            2.0 * u / r0 / under.max(1e-300).sqrt()
        })
        .sum();
    2.0 * sum / n as f64 - PI
}

#[test]
fn close_to_a_hole_light_turns_as_much_as_in_the_exact_spacetime() {
    let hole = Body::hole(10.0 * SUN_MASS);
    let k = 0.5 * hole.radius;
    let w = alone(hole, V3::ZERO);
    for r0 in [100.0, 20.0, 8.0, 4.0] {
        let b = r0 / (1.0f64 - 2.0 / r0).sqrt() * k;
        let ray = past(&w, b, 1e6 * k);
        let turned = if exact(r0) > PI { 2.0 * PI - ray.turned() } else { ray.turned() };
        close(turned, exact(r0), 2e-4);
    }
    // The shadow is √27 GM/c² wide.
    let edge = 27.0f64.sqrt() * k;
    assert_eq!(past(&w, 0.999 * edge, 1e6 * k).end, End::Into(0));
    assert_eq!(past(&w, 1.001 * edge, 1e6 * k).end, End::Away);
}

#[test]
fn a_mass_that_flies_along_bends_light_less() {
    // 4GM/bc² (1 − v/c) for one that flies away with the light.
    let v = 1e-3 * C;
    let sun = Body::new(Kind::Star, SUN_MASS, SUN);
    let turned = |v: V3| past(&alone(sun, v), 2.0 * SUN, 1e4 * SUN).turned();
    let still = turned(V3::ZERO);
    close(turned(V3::X * v) / still - 1.0, -1e-3, 0.01);
    close(turned(V3::X * -v) / still - 1.0, 1e-3, 0.01);
}

#[test]
fn light_goes_straight_where_nothing_bends_it() {
    let mut w = alone(Body::new(Kind::Star, SUN_MASS, SUN), V3::ZERO);
    w.set_switch(Effect::Relativity, Switch::Off);
    let ray = past(&w, 1.1 * SUN, 1e3 * SUN);
    assert_eq!((ray.turned(), ray.marks.last().unwrap().behind), (0.0, 0.0));
    assert_eq!(past(&w, 0.9 * SUN, 1e3 * SUN).end, End::On(0));
    // A ball does not bend it by anything that could be seen.
    let ball = alone(Body::new(Kind::Ball, 0.1, 0.05), v3(0.0, 0.0, 1.0));
    assert!(past(&ball, 0.06, 100.0).turned() < 1e-20);
}
