//! Lumps that send out rays, plates to put in their way, a magnet and a counter:
//! the chamber with nothing around it.

use super::{
    LUMPS, PLATES, Part, Thing, Window, draw_chamber, draw_slab, label, length, lump, part_at, part_place,
    plate, throw_away,
};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::modern::{HALF, HIGH, Hand, either};
use crate::optics::{CHALK, FAINT, Paper, words};
use crate::waves::{slide, slide_far};
use eframe::egui::{Align2, Painter, Rect, Ui, Vec2};
use fs_core::math::PI;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_chamber};
use fs_nuclei::Chamber;
use fs_nuclei::chamber::{Counter, Slab};
use fs_nuclei::matter::AIR;

const VIEW: Window = Window { middle: V3::ZERO, half: [6.6, 4.2], zoom: 44.0 };
const STEP: f64 = 2e-11;
/// Decays in a second. A real smoke alarm makes 37 000, but light crosses the room
/// too quickly to see one at a time.
const OFTEN: f64 = 2e9;
const BEAM: f64 = 0.07;
/// How far apart the three rows are.
const ROW: f64 = 0.053;
/// Half as wide and as high as plates are drawn.
const PLATE: [f64; 2] = [0.0022, 0.022];
const THINGS: [Thing; 9] = [
    Thing::Lump("americium-241"),
    Thing::Lump("yttrium-90"),
    Thing::Lump("barium-137m"),
    Thing::Lump("sodium-22"),
    Thing::Plate("paper"),
    Thing::Plate("aluminium"),
    Thing::Plate("lead"),
    Thing::Plate("water"),
    Thing::Counter,
];

#[derive(Clone)]
pub struct Shields {
    chamber: Chamber,
    /// The plate whose thickness can be set.
    picked: Option<usize>,
    hand: Hand<(Part, V3)>,
}

pub fn shields() -> Box<dyn Lab> {
    let mut c = Chamber::new(VIEW.chamber(), STEP, 1899);
    c.fill = &AIR;
    c.fade = 45;
    for (i, l) in LUMPS[..3].iter().enumerate() {
        c.sources.push(lump(l.0, v3(-0.1, ROW * (1.0 - i as f64), 0.0), OFTEN, BEAM));
    }
    // Each stands in a row that it does not stop.
    for (i, (x, y)) in [(-0.02, 0.0), (-0.02, -ROW), (0.045, ROW)].into_iter().enumerate() {
        let (id, _, _, thick) = PLATES[i];
        c.slabs.push(plate(id, v3(x, y, 0.0), thick, PLATE));
    }
    c.counter = Some(counter(v3(0.125, 0.0, 0.0)));
    c.mark();
    Box::new(Shields { chamber: c, picked: Some(0), hand: Hand::default() })
}

fn counter(at: V3) -> Counter {
    Counter { at, half: [0.012, 0.082], counts: [0; 4], latest: None }
}

impl Shields {
    fn changed(&mut self) {
        self.chamber.mark();
        if let Some(c) = &mut self.chamber.counter {
            c.counts = [0; 4];
        }
    }
}

impl Lab for Shields {
    fn about(&self) -> &str {
        "Three kinds of rays come out of nuclei. Alpha rays are heavy and hit so many atoms that paper stops \
         them. Beta rays are electrons, and need a few millimetres of metal. Gamma rays are light, and even \
         lead only thins them out."
    }

    fn step(&mut self) {
        self.chamber.step();
    }

    fn step_size(&self) -> f64 {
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
        let n = self.chamber.counter.map_or([0; 4], |c| c.counts);
        vec![
            ("Alpha rays counted", n[0] as f64, ""),
            ("Beta rays counted", n[1] as f64, ""),
            ("Gamma rays counted", n[2] as f64, ""),
            ("Heat in what they hit", self.chamber.heat.get(), "MeV"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        1.4e-9
    }

    fn observer(&self) -> &str {
        "Table"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = self.chamber.slabs.first()?.at;
        Some((camera.to_screen(VIEW.out(at)), "Drag the paper in front of each ray. Which one does it stop?"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        // The paper, or the lead, in front of all three.
        for s in &step.show {
            let Some(l) = PLATES.iter().find(|l| l.0 == s) else {
                self.chamber.field = if s == "magnet" { 0.05 } else { self.chamber.field };
                continue;
            };
            let tall = [PLATE[0], 0.08];
            self.chamber.slabs = vec![plate(l.0, v3(-0.075, 0.0, 0.0), l.3, tall)];
            self.picked = Some(0);
            self.changed();
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let night = p.within(p.night(-HALF, HALF));
        let inside = draw_chamber(&p, &night, &VIEW, &self.chamber, 0);
        for s in &self.chamber.sources {
            let Some(l) = LUMPS.iter().find(|l| l.0 == s.what.id) else { continue };
            let at = p.at(VIEW.out(s.r) - V3::Y * 0.42);
            words(&inside, at, Align2::CENTER_TOP, l.3, CHALK);
        }
        for (i, s) in self.chamber.slabs.iter().enumerate() {
            if self.picked == Some(i) {
                draw_slab(&p, &inside, &VIEW, s, true);
            }
            let top = p.at(VIEW.out(s.at + V3::Y * s.half[1])) - Vec2::new(0.0, 4.0);
            let text = format!("{}, {}", s.stuff.name, length(s.thick()));
            label(&inside, top, Align2::CENTER_BOTTOM, &text, CHALK);
        }
        if let Some(c) = &self.chamber.counter {
            for (k, name) in ["α", "β", "γ"].iter().enumerate() {
                let at = p.at(VIEW.out(c.at + V3::Y * (ROW * (1.0 - k as f64))));
                let text = format!("{name} {}", c.counts[k]);
                label(&inside, at, Align2::CENTER_CENTER, &text, CHALK);
            }
        }
        let foot = p.at(v3(-VIEW.half[0], -VIEW.half[1], 0.0)) + Vec2::new(8.0, -6.0);
        words(&inside, foot, Align2::LEFT_BOTTOM, "In air, 30 cm wide. Dotted: neutrinos", FAINT);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        THINGS.iter().map(|t| t.slot()).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let at = camera.world_at(at);
        let r = VIEW.inside(at);
        let c = &mut self.chamber;
        if !VIEW.holds(at) || c.slabs.len() + c.sources.len() > 16 {
            return Edit::None;
        }
        match THINGS[slot] {
            // From the bar, they come without a holder.
            Thing::Lump(id) => c.sources.push(lump(id, r, OFTEN, PI)),
            Thing::Plate(id) => {
                let thick = PLATES.iter().find(|l| l.0 == id).expect("listed").3;
                c.slabs.push(plate(id, r, thick, PLATE));
                self.picked = Some(c.slabs.len() - 1);
            }
            _ => c.counter = Some(counter(r)),
        }
        self.changed();
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut edit = Edit::None;
            if let Some(s) = self.picked.and_then(|i| self.chamber.slabs.get(i)).copied() {
                let mut thick = s.thick() * 1e3;
                let hint = "How thick the picked plate is";
                edit = slide_far(ui, Icon::Sheet, hint, &mut thick, 0.01..=100.0, "mm");
                if edit != Edit::None {
                    let half = [PLATE[0], s.half[1]];
                    let new = plate(s.stuff.id, s.at, thick * 1e-3, half);
                    self.chamber.slabs[self.picked.expect("one is picked")] = Slab { ..new };
                    self.changed();
                }
            }
            let mut field = self.chamber.field * 1e3;
            let bend =
                slide(ui, Icon::Magnet, "Magnet that bends what is charged", &mut field, 0.0..=500.0, "mT");
            if bend != Edit::None {
                self.chamber.field = field * 1e-3;
                self.changed();
            }
            either(edit, bend)
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let r = VIEW.inside(touch.at);
        match touch.phase {
            Phase::Down => {
                let near = (0.3 + touch.reach) / VIEW.zoom;
                let part = part_at(&self.chamber, r, near);
                if let Some(Part::Plate(i)) = part {
                    self.picked = Some(i);
                }
                let off = part.and_then(|x| part_place(&mut self.chamber, x).map(|at| (x, *at - r)));
                self.hand.down(off)
            }
            Phase::Move => {
                let (part, off) = self.hand.held?;
                *part_place(&mut self.chamber, part)? = r + off;
                self.changed();
                self.hand.edit()
            }
            Phase::Up => {
                if let Some((part, _)) = self.hand.held
                    && !VIEW.holds(touch.at)
                {
                    throw_away(&mut self.chamber, part);
                    self.picked = None;
                    self.changed();
                }
                self.hand.up()
            }
        }
    }
}
