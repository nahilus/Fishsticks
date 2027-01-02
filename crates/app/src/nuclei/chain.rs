//! Hold back a chain reaction with rods.

use super::{Part, Thing, Window, draw_chamber, draw_flashes, part_at, plate, throw_away, tint};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::modern::{BAD, GOOD, HALF, HIGH, Hand, arrow, big};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Vec2};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_chamber};
use fs_nuclei::chamber::Slab;
use fs_nuclei::matter::{BORON, SLOW};
use fs_nuclei::{Chamber, find, reactor};

const SIZE: [usize; 2] = [18, 12];
const RODS: usize = 5;
/// Metres between two nuclei, and the same in the drawing.
const APART: f64 = 0.055;
const CELL: f64 = 0.53;
const TANK: Window = Window {
    middle: v3(-6.4 + 9.0 * CELL, -4.0 + 6.0 * CELL, 0.0),
    half: [9.0 * CELL, 6.0 * CELL],
    zoom: CELL / APART,
};
/// A rod is half as wide as the space between nuclei.
const ROD: f64 = 0.5 * APART;
/// One step, in seconds.
const STEP: f64 = 1e-6;
const THINGS: [Thing; 3] = [Thing::Neutron, Thing::Plate("boron"), Thing::Plate("lead")];
/// The meter: left, right, foot, top.
const METER: [f64; 4] = [4.3, 5.1, -3.4, 2.9];
/// Splits in 100 steps that fill the meter, and the band to aim for.
const FULL: f64 = 160.0;
const BAND: [f64; 2] = [0.25, 0.6];
/// Above this for a while, the rods drop by themselves.
const DANGER: f64 = 0.85;

/// What a hand holds: the bar with the rods, by its height, or a block.
#[derive(Clone, Copy, Debug)]
enum Grip {
    Bar(f64),
    Block(Part, V3),
}

#[derive(Clone)]
pub struct Chain {
    /// The rods are the first of its blocks.
    chamber: Chamber,
    /// How far the rods are in, from 0 to 1.
    deep: f64,
    /// How far in the rods are meant to be. They follow at a certain speed.
    aim: f64,
    /// Steps for which it has been too hot, and the step at which rods dropped.
    hot: u32,
    dropped: Option<u64>,
    /// Splits lately, smoothed.
    power: f64,
    last: u64,
    /// Steps in a row in the green band.
    good: u32,
    hand: Hand<Grip>,
}

pub fn chain() -> Box<dyn Lab> {
    let mut chamber = reactor(SIZE, APART, STEP, 1942);
    for k in 0..RODS {
        let at = V3::X * ((k as f64 - 0.5 * (RODS as f64 - 1.0)) * 3.0 * APART);
        chamber.slabs.push(Slab { stuff: &BORON, at, half: [0.5 * ROD, 1.0], thinner: 1.0 });
    }
    let hand = Hand::default();
    let mut lab =
        Chain { chamber, deep: 0.85, aim: 0.85, hot: 0, dropped: None, power: 0.0, last: 0, good: 0, hand };
    lab.set_rods();
    for i in 0..8 {
        lab.add(v3(-0.4 + 0.11 * f64::from(i), 0.0, 0.0));
    }
    Box::new(lab)
}

impl Chain {
    /// The bar that carries all rods.
    fn bar(&self) -> f64 {
        let high = 2.0 * TANK.half[1];
        (TANK.middle.y - TANK.half[1] + high * (1.92 - self.deep)).min(HALF.y - 0.35)
    }

    fn set_rods(&mut self) {
        let high = self.chamber.half[1];
        for s in &mut self.chamber.slabs[..RODS] {
            // Their feet hang at this depth, and their tops are far outside.
            s.at.y = high * (1.0 - 2.0 * self.deep) + s.half[1];
        }
    }

    /// A slow neutron.
    fn add(&mut self, r: V3) {
        let what = find("neutron").expect("listed");
        let angle = self.chamber.random.range(0.0, fs_core::math::TAU);
        let p = what.mass * SLOW / fs_core::constants::NATURE.c;
        self.chamber.shoot(what, r, fs_core::math::turn(V3::X * p, angle));
    }
}

impl Lab for Chain {
    fn stage(&mut self, step: &fs_session::Step) {
        if step.show.iter().any(|s| s == "out") {
            self.aim = 0.0;
        }
    }

    fn about(&self) -> &str {
        "A neutron splits a nucleus of uranium, which frees three more neutrons, which split three more. Rods \
         that swallow neutrons hold it back. Pull them out until the meter is green, and keep it there."
    }

    fn step(&mut self) {
        let speed = if self.dropped.is_some() { 0.02 } else { 0.004 };
        self.deep += (self.aim - self.deep).clamp(-speed, speed);
        self.set_rods();
        self.chamber.step();
        // Real reactors have a small source too, so that there is always one to begin
        // with. Uranium also sends one out by itself now and then.
        let steps = self.chamber.step_number();
        if steps.is_multiple_of(80) || (steps.is_multiple_of(60) && self.chamber.flyers().len() < 6) {
            let k = steps as f64 / 20.0;
            let part = |x: f64, half: f64| half * (1.6 * (k * x).fract() - 0.8);
            let [w, h] = self.chamber.half;
            self.add(v3(part(0.618, w), part(0.414, h), 0.0));
        }
        let splits = (self.chamber.happened - self.last) as f64 * 100.0;
        self.last = self.chamber.happened;
        self.power += (splits / FULL - self.power) * 0.012;
        self.hot = if self.power > DANGER { self.hot + 1 } else { 0 };
        self.good = if (BAND[0]..BAND[1]).contains(&self.power) { self.good + 1 } else { 0 };
        if self.hot > 120 {
            (self.aim, self.dropped) = (1.0, Some(self.chamber.step_number()));
        }
        if self.dropped.is_some_and(|at| self.chamber.step_number() > at + 500) {
            self.dropped = None;
        }
    }

    fn step_size(&self) -> f64 {
        // As long as a slow neutron takes from one place to the next, or so.
        STEP
    }

    fn step_number(&self) -> u64 {
        self.chamber.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_chamber(&self.chamber)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Power", 100.0 * self.power, "%"),
            ("Neutrons in flight", self.chamber.flyers().len() as f64, ""),
            ("Rods in", 100.0 * self.deep, "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        1.2e-4
    }

    fn observer(&self) -> &str {
        "Reactor"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(TANK.middle.x, self.bar(), 0.0);
        Some((camera.to_screen(at), "Pull the rods up, a little at a time"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit = (camera.scale * CELL) as f32;
        let glow = (self.power * 90.0).min(90.0) as u8;
        let in_tank = draw_chamber(&p, &inside, &TANK, &self.chamber, glow);
        for (i, a) in self.chamber.atoms.iter().enumerate() {
            let there = self.chamber.is_ready(i);
            let ink = if there { tint(a.what) } else { Color32::from_rgb(0x55, 0x60, 0x50) };
            in_tank.circle_filled(p.at(TANK.out(a.r)), 0.15 * unit, ink);
        }
        draw_flashes(&p, &in_tank, &TANK, &self.chamber, 0.3, 40.0);
        // The rods hang from one bar, which is above the tank.
        let (top, steel) = (self.bar(), Color32::from_rgb(0xB4, 0xBC, 0xB8));
        let across = |k: usize| TANK.out(self.chamber.slabs[k].at).x;
        for k in 0..RODS {
            let half = 0.5 * ROD * TANK.zoom;
            let foot = TANK.middle.y + TANK.half[1];
            if top > foot {
                let [a, b] = [v3(across(k) - half, foot, 0.0), v3(across(k) + half, top, 0.0)];
                let ink = Color32::from_rgb(0x4A, 0x52, 0x50);
                inside.rect_filled(Rect::from_two_pos(p.at(a), p.at(b)), 2.0, ink);
            }
        }
        let ends = [across(0), across(RODS - 1)];
        inside.line_segment(
            [p.at(v3(ends[0], top, 0.0)), p.at(v3(ends[1], top, 0.0))],
            Stroke::new(5.0, steel),
        );
        handle(&inside, p.at(v3(TANK.middle.x, top, 0.0)));
        // The meter.
        let [left, right, foot, high] = METER;
        let level = |part: f64| foot + (high - foot) * part.clamp(0.0, 1.0);
        let band = |a: f64, b: f64| {
            Rect::from_two_pos(p.at(v3(left, level(a), 0.0)), p.at(v3(right, level(b), 0.0)))
        };
        inside.rect_filled(band(0.0, 1.0), 4.0, Color32::from_white_alpha(18));
        inside.rect_filled(band(BAND[0], BAND[1]), 0.0, GOOD.gamma_multiply(0.35));
        inside.rect_filled(band(DANGER, 1.0), 0.0, BAD.gamma_multiply(0.4));
        let at = p.at(v3(right + 0.75, level(self.power), 0.0));
        arrow(&inside, at, p.at(v3(right + 0.08, level(self.power), 0.0)), Stroke::new(3.0, CHALK));
        let head = p.at(v3((left + right) / 2.0, high, 0.0)) - Vec2::new(0.0, 6.0);
        words(&inside, head, Align2::CENTER_BOTTOM, "Power", CHALK);
        let (text, ink) = if self.dropped.is_some() {
            ("Too hot! The rods drop", BAD)
        } else if self.good > 1200 {
            ("Steady. Well done!", GOOD)
        } else if self.power > DANGER {
            ("Too hot!", BAD)
        } else if self.power < 0.08 {
            ("It dies out", FAINT)
        } else {
            return;
        };
        let at = p.at(v3(0.5 * (left + right) + 0.1, foot - 0.2, 0.0));
        big(&inside, at, Align2::CENTER_TOP, text, 14.0, ink);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        THINGS.iter().map(|t| t.slot()).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let r = TANK.inside(camera.world_at(at));
        let [w, h] = self.chamber.half;
        if r.x.abs() > w || r.y.abs() > h || self.chamber.slabs.len() > RODS + 6 {
            return Edit::None;
        }
        match THINGS[slot] {
            Thing::Plate(id) => {
                self.chamber.slabs.push(plate(id, r, 0.03, [0.0, 0.09]));
                self.chamber.mark();
            }
            _ => self.add(r),
        }
        Edit::New
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let r = TANK.inside(touch.at);
        match touch.phase {
            Phase::Down => {
                let far = (touch.at.x - TANK.middle.x).abs();
                let bar = far < 6.5 * CELL && (touch.at.y - self.bar()).abs() < 0.35 + touch.reach;
                let block = || {
                    let part = part_at(&self.chamber, r, touch.reach / TANK.zoom)?;
                    let Part::Plate(i) = part else { return None };
                    (i >= RODS).then(|| Grip::Block(part, self.chamber.slabs[i].at - r))
                };
                let held = if bar { Some(Grip::Bar(touch.at.y)) } else { block() };
                self.hand.down(held)
            }
            Phase::Move => {
                match self.hand.held? {
                    Grip::Bar(from) => {
                        // A long way for the hand is a short one for the rods.
                        let gap = (from - touch.at.y) / (2.0 * TANK.half[1]);
                        self.aim = (self.aim + gap).clamp(0.0, 1.0);
                        self.hand.held = Some(Grip::Bar(touch.at.y));
                        self.dropped = None;
                        self.deep = self.aim;
                        self.set_rods();
                    }
                    Grip::Block(part, off) => {
                        *super::part_place(&mut self.chamber, part)? = r + off;
                        self.chamber.mark();
                    }
                }
                self.hand.edit()
            }
            Phase::Up => {
                if let Some(Grip::Block(part, _)) = self.hand.held
                    && !TANK.holds(touch.at)
                {
                    throw_away(&mut self.chamber, part);
                }
                self.hand.up()
            }
        }
    }
}
