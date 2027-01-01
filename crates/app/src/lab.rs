//! Where simulations that are not made of bodies plug in: waves, gases, fields,
//! circuits, rays. A topic writes a `Lab` and adds one line to `LABS`. Play,
//! rewind, undo, zoom, the laws, the plots and the catalog come from here.
//! See docs/app/labs.md.

use crate::app::{Fishsticks, Panel};
use crate::camera::Camera;
use crate::fields::{FieldLab, LightLab};
use crate::icons::Icon;
use crate::solids::SolidLab;
use crate::{modern, nuclei, optics, space, spacetime, stars, theme, waves};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use fs_core::{Topic, V3};
use fs_fields::presets;
use fs_laws::Verdict;
use fs_session::{Session, Step};
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Entry {
    /// What a lesson calls it, and what follows `#` in the address.
    pub id: &'static str,
    pub title: &'static str,
    pub topic: Topic,
    pub build: fn() -> Box<dyn Lab>,
}

/// In book order.
pub const LABS: &[Entry] = &[
    Entry {
        id: "cans",
        title: "Knock down the cans",
        topic: Topic::Momentum,
        build: || SolidLab::boxed(fs_solids::presets::cans),
    },
    Entry {
        id: "dominoes",
        title: "Topple the dominoes",
        topic: Topic::Energy,
        build: || SolidLab::boxed(fs_solids::presets::dominoes),
    },
    Entry {
        id: "phones",
        title: "Flip your phone",
        topic: Topic::Rotation,
        build: || SolidLab::boxed(fs_solids::presets::phones),
    },
    Entry {
        id: "wheel",
        title: "A wheel that will not fall",
        topic: Topic::Rotation,
        build: || SolidLab::boxed(fs_solids::presets::wheel),
    },
    Entry {
        id: "toys",
        title: "A box of toys",
        topic: Topic::Rotation,
        build: || SolidLab::boxed(fs_solids::presets::toys),
    },
    Entry {
        id: "floating",
        title: "Why does iron float?",
        topic: Topic::Fluids,
        build: crate::fluids::floating,
    },
    Entry { id: "channel", title: "Squeeze a hose", topic: Topic::Fluids, build: crate::fluids::channel },
    Entry {
        id: "resonance",
        title: "Towers in an earthquake",
        topic: Topic::Oscillations,
        build: waves::resonance,
    },
    Entry { id: "pulse", title: "Flick a rope", topic: Topic::Waves, build: waves::pulse },
    Entry { id: "siren", title: "An ambulance goes by", topic: Topic::Waves, build: waves::siren },
    Entry { id: "speakers", title: "Find the quiet spot", topic: Topic::Waves, build: waves::speakers },
    Entry { id: "joined", title: "Thin rope, thick rope", topic: Topic::Waves, build: waves::joined },
    Entry { id: "harmonics", title: "Make a rope dance", topic: Topic::Waves, build: waves::harmonics },
    Entry { id: "pipe", title: "Slide a trombone", topic: Topic::Waves, build: waves::pipe },
    Entry { id: "bar", title: "Which bar melts ice first?", topic: Topic::Heat, build: crate::heat::bar },
    Entry { id: "gas", title: "Inside a bicycle pump", topic: Topic::Heat, build: crate::gas::piston },
    Entry { id: "mixing", title: "A smell spreads", topic: Topic::Heat, build: crate::gas::mixing },
    Entry { id: "engine", title: "Turn heat into work", topic: Topic::Heat, build: crate::heat::engine },
    Entry {
        id: "charges",
        title: "Lines you cannot see",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::charges),
    },
    Entry {
        id: "bubble",
        title: "Count lines with a bubble",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::bubble),
    },
    Entry {
        id: "cage",
        title: "A car under a storm cloud",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::cage),
    },
    Entry {
        id: "capacitor",
        title: "Pull charged plates apart",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::capacitor),
    },
    Entry {
        id: "bottle",
        title: "A trap like the Earth's",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::bottle),
    },
    Entry {
        id: "wires",
        title: "A compass near a wire",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::wires),
    },
    Entry {
        id: "falling-magnet",
        title: "A magnet that falls slowly",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::falling_magnet),
    },
    Entry {
        id: "magnet-and-coil",
        title: "Light a bulb with a magnet",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::magnet_and_coil),
    },
    Entry {
        id: "generator",
        title: "Spin a dynamo",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::generator),
    },
    Entry { id: "fish", title: "Where is the fish?", topic: Topic::Optics, build: optics::fish },
    Entry { id: "refraction", title: "Light meets glass", topic: Topic::Optics, build: optics::refraction },
    Entry { id: "fibre", title: "Light trapped in glass", topic: Topic::Optics, build: optics::fibre },
    Entry { id: "rainbow", title: "A rainbow from a raindrop", topic: Topic::Optics, build: optics::rainbow },
    Entry { id: "prism", title: "Colours from a prism", topic: Topic::Optics, build: optics::prism },
    Entry { id: "mirror", title: "Inside a torch", topic: Topic::Optics, build: optics::mirror },
    Entry { id: "camera", title: "Focus a camera", topic: Topic::Optics, build: optics::photo },
    Entry { id: "telescope", title: "A telescope", topic: Topic::Optics, build: optics::telescope },
    Entry {
        id: "antenna",
        title: "Find the best signal",
        topic: Topic::Light,
        build: || LightLab::boxed(presets::antenna),
    },
    Entry {
        id: "light-pushes",
        title: "Push with a flash of light",
        topic: Topic::Light,
        build: || LightLab::boxed(presets::light_pushes),
    },
    Entry { id: "one-slit", title: "Light through a gap", topic: Topic::Light, build: optics::one_slit },
    Entry { id: "two-slits", title: "Two slits", topic: Topic::Light, build: optics::two_slits },
    Entry { id: "dark-ring", title: "Draw a ring with slits", topic: Topic::Light, build: optics::dark_ring },
    Entry { id: "grating", title: "What is in the lamp?", topic: Topic::Light, build: optics::grating },
    Entry { id: "speckle", title: "Why laser light sparkles", topic: Topic::Light, build: optics::speckle },
    Entry { id: "blue-sky", title: "Why the sky is blue", topic: Topic::Light, build: optics::blue_sky },
    Entry { id: "two-arms", title: "Measure less than a wave", topic: Topic::Light, build: optics::two_arms },
    Entry { id: "ether", title: "The wind that was not there", topic: Topic::Light, build: optics::ether },
    Entry { id: "lens-waves", title: "Rays or waves?", topic: Topic::Light, build: optics::lens_waves },
    Entry { id: "headlights", title: "One light or two?", topic: Topic::Light, build: optics::headlights },
    Entry { id: "soap", title: "Colours of a soap film", topic: Topic::Light, build: optics::soap },
    Entry { id: "filters", title: "Polarising filters", topic: Topic::Light, build: optics::filters },
    Entry { id: "glare", title: "Sunglasses at a lake", topic: Topic::Light, build: optics::lake },
    Entry {
        id: "fast-charge",
        title: "A charge near light speed",
        topic: Topic::Relativity,
        build: || FieldLab::boxed(presets::fast_charge),
    },
    Entry {
        id: "interval",
        title: "What everyone agrees on",
        topic: Topic::Relativity,
        build: spacetime::interval,
    },
    Entry {
        id: "fast-sky",
        title: "The sky near light speed",
        topic: Topic::Relativity,
        build: spacetime::stars,
    },
    Entry { id: "muons", title: "A rain you cannot see", topic: Topic::Relativity, build: modern::muons },
    Entry {
        id: "why-fall",
        title: "Why does a ball fall?",
        topic: Topic::Relativity,
        build: spacetime::throw,
    },
    Entry {
        id: "straight",
        title: "Walk straight on a bent world",
        topic: Topic::Relativity,
        build: spacetime::straight,
    },
    Entry {
        id: "bent-space",
        title: "How a star bends space",
        topic: Topic::Relativity,
        build: spacetime::funnel,
    },
    Entry { id: "gps", title: "Why maps need Einstein", topic: Topic::Relativity, build: spacetime::gps },
    Entry {
        id: "black-hole",
        title: "Throw things past a black hole",
        topic: Topic::Relativity,
        build: spacetime::hole,
    },
    Entry {
        id: "dark-sky",
        title: "The sky behind a black hole",
        topic: Topic::Relativity,
        build: spacetime::sky,
    },
    Entry {
        id: "hole-picture",
        title: "What a black hole looks like",
        topic: Topic::Relativity,
        build: spacetime::disc,
    },
    Entry {
        id: "fall-in",
        title: "Fall into a black hole",
        topic: Topic::Relativity,
        build: spacetime::fall,
    },
    Entry {
        id: "ripples",
        title: "Two black holes collide",
        topic: Topic::Relativity,
        build: spacetime::ripples,
    },
    Entry { id: "glow", title: "Why hot things glow", topic: Topic::Quantum, build: modern::glow },
    Entry {
        id: "photoelectric",
        title: "Blue light does what red cannot",
        topic: Topic::Quantum,
        build: modern::metal,
    },
    Entry {
        id: "electrons",
        title: "One electron at a time",
        topic: Topic::Quantum,
        build: modern::electrons,
    },
    Entry { id: "trap", title: "Trap an electron", topic: Topic::Quantum, build: modern::trap },
    Entry {
        id: "tunnel",
        title: "Through a hill, not over it",
        topic: Topic::Quantum,
        build: modern::tunnel,
    },
    Entry { id: "atom", title: "Make hydrogen glow", topic: Topic::Quantum, build: modern::atom },
    Entry { id: "dots", title: "Colours by size", topic: Topic::Quantum, build: modern::dots },
    Entry {
        id: "compton",
        title: "Light bounces off electrons",
        topic: Topic::Quantum,
        build: modern::compton,
    },
    Entry { id: "squeeze", title: "Squeeze an electron", topic: Topic::Quantum, build: modern::squeeze },
    Entry { id: "corral", title: "Ripples in a ring of atoms", topic: Topic::Quantum, build: modern::corral },
    Entry {
        id: "molecule",
        title: "Two atoms share an electron",
        topic: Topic::Quantum,
        build: modern::molecule,
    },
    Entry { id: "metal", title: "From one atom to a metal", topic: Topic::Quantum, build: modern::band },
    Entry { id: "shells", title: "Why atoms have shells", topic: Topic::Quantum, build: modern::shells },
    Entry { id: "spin", title: "Magnets that sort atoms", topic: Topic::Quantum, build: modern::spin },
    Entry { id: "bell", title: "Two particles, one state", topic: Topic::Quantum, build: modern::bell },
    Entry { id: "laser", title: "One light becomes a thousand", topic: Topic::Quantum, build: modern::laser },
    Entry { id: "wood", title: "How old is old wood?", topic: Topic::Nuclei, build: nuclei::wood },
    Entry {
        id: "reactions",
        title: "What can turn into what?",
        topic: Topic::Nuclei,
        build: nuclei::reactions,
    },
    Entry { id: "chain", title: "Hold back a chain reaction", topic: Topic::Nuclei, build: nuclei::chain },
    Entry { id: "nucleus", title: "Build a nucleus", topic: Topic::Nuclei, build: nuclei::nucleus },
    Entry { id: "uranium", title: "How uranium becomes lead", topic: Topic::Nuclei, build: nuclei::uranium },
    Entry { id: "shields", title: "What can paper stop?", topic: Topic::Nuclei, build: nuclei::shields },
    Entry { id: "fusion", title: "Make a spark of the Sun", topic: Topic::Nuclei, build: nuclei::fusion },
    Entry { id: "quarks", title: "Pull a proton apart", topic: Topic::Nuclei, build: nuclei::quarks },
    Entry { id: "moon", title: "Why the Moon changes shape", topic: Topic::Astronomy, build: stars::moon },
    Entry { id: "seasons", title: "Why is summer warm?", topic: Topic::Astronomy, build: stars::seasons },
    Entry {
        id: "tides",
        title: "Why the sea rises twice a day",
        topic: Topic::Astronomy,
        build: stars::tides,
    },
    Entry { id: "star-distance", title: "How far is a star?", topic: Topic::Astronomy, build: stars::far },
    Entry {
        id: "starlight",
        title: "Read the light of a star",
        topic: Topic::Astronomy,
        build: stars::light,
    },
    Entry { id: "wink", title: "A planet makes its star blink", topic: Topic::Astronomy, build: stars::wink },
    Entry { id: "squeeze-star", title: "Squeeze the Sun", topic: Topic::Astronomy, build: stars::star },
    Entry { id: "cloud", title: "A cloud becomes a star", topic: Topic::Astronomy, build: stars::cloud },
    Entry { id: "star-lives", title: "Heavy stars die young", topic: Topic::Astronomy, build: stars::lives },
    Entry { id: "collapse", title: "Make a black hole", topic: Topic::Astronomy, build: stars::collapse },
    Entry { id: "galaxy", title: "Weigh what you cannot see", topic: Topic::Astronomy, build: stars::galaxy },
    Entry {
        id: "expanding",
        title: "Every galaxy moves away",
        topic: Topic::Astronomy,
        build: stars::expanding,
    },
    Entry {
        id: "one-space",
        title: "Drop a black hole on the planets",
        topic: Topic::Experimental,
        build: space::planets,
    },
    Entry {
        id: "dead-stars",
        title: "Two dead stars that turn their orbit",
        topic: Topic::Experimental,
        build: space::dead_stars,
    },
    Entry {
        id: "wide-planet",
        title: "A planet that spins itself wide",
        topic: Topic::Experimental,
        build: space::bulge,
    },
    Entry {
        id: "floating-balls",
        title: "Charged balls that float and bounce",
        topic: Topic::Experimental,
        build: space::floating,
    },
    Entry {
        id: "small-world",
        title: "Throw a rock round a small world",
        topic: Topic::Experimental,
        build: space::small_world,
    },
    Entry {
        id: "space-pool",
        title: "Pool with floating balls, in 2D",
        topic: Topic::Experimental,
        build: space::pool,
    },
    Entry {
        id: "figure-eight",
        title: "Three stars along an eight, in 2D",
        topic: Topic::Experimental,
        build: space::eight,
    },
    Entry {
        id: "into-the-stands",
        title: "Motion: a tennis ball into the stands",
        topic: Topic::Experimental,
        build: space::stands,
    },
    Entry {
        id: "flat-bend",
        title: "Forces: a car in a flat bend",
        topic: Topic::Experimental,
        build: space::bend,
    },
    Entry {
        id: "let-go",
        title: "Energy: let a pendulum go",
        topic: Topic::Experimental,
        build: space::swing,
    },
    Entry {
        id: "crossing",
        title: "Momentum: a car and a truck that crash",
        topic: Topic::Experimental,
        build: space::crash,
    },
    Entry {
        id: "lost-wheel",
        title: "Rotation: a lost wheel on Mars",
        topic: Topic::Experimental,
        build: space::wheel,
    },
    Entry {
        id: "space-station",
        title: "Gravity: once round with the space station",
        topic: Topic::Experimental,
        build: space::station,
    },
    Entry {
        id: "measure-gravity",
        title: "Oscillations: a pendulum measures gravity",
        topic: Topic::Experimental,
        build: space::measure,
    },
    Entry {
        id: "mercury",
        title: "Relativity: the oval of Mercury",
        topic: Topic::Experimental,
        build: space::mercury,
    },
    Entry {
        id: "orbit-clocks",
        title: "Relativity: clocks in orbit",
        topic: Topic::Experimental,
        build: space::clocks,
    },
    Entry {
        id: "past-the-sun",
        title: "Relativity: starlight past the Sun",
        topic: Topic::Experimental,
        build: space::starlight,
    },
];

pub fn find(id: &str) -> Option<&'static Entry> {
    LABS.iter().find(|e| e.id == id)
}

pub trait Lab {
    /// What to notice, in a sentence or two.
    fn about(&self) -> &str;
    /// The note whose formula goes with what is shown now, if that is another
    /// than the main one of the scene.
    fn note(&self) -> Option<&'static str> {
        None
    }

    // ---- the simulation

    /// Go on by one step. The same input must give the same bits.
    fn step(&mut self);
    /// Seconds in a step.
    fn step_size(&self) -> f64;
    fn step_number(&self) -> u64;
    /// Seconds since the start at a step, for a lab whose steps change in length, and
    /// the way back.
    fn time_of(&self, step: f64) -> f64 {
        step * self.step_size()
    }
    fn step_at(&self, time: f64) -> f64 {
        time / self.step_size()
    }
    /// The whole state. Rewinding goes back to a copy and steps on from it.
    fn copy(&self) -> Box<dyn Lab>;
    /// How many copies to keep for that. A lab whose state is large keeps fewer.
    fn saves(&self) -> usize {
        SAVES
    }
    /// Every law that is checked here, since the last change by hand.
    fn laws(&self, accuracy: f64) -> Vec<Verdict>;
    /// Numbers to follow over the run: name, value, unit. Always the same ones
    /// in the same order.
    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![]
    }

    // ---- how it is shown

    /// The middle of the view and its height, in metres, to begin with.
    fn view(&self) -> (V3, f64);
    /// Seconds of the simulation in a second of watching. If a control changes
    /// this, the clock follows.
    fn speed(&self) -> f64 {
        1.0
    }
    /// Whom everything is relative to.
    fn observer(&self) -> &str;
    /// Others to choose from, by name.
    fn observers(&self) -> Vec<String> {
        vec![]
    }
    /// One of those was chosen. This changes the view, not the simulation.
    fn look_from(&mut self, _index: usize) {}
    /// The picture. `camera` turns metres into points from the corner of `rect`.
    /// Something drawn on the graphics card goes in as a paint callback.
    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera);
    /// What to try first: where, in points from the corner of the view, and a few
    /// words. It is shown until the first change by hand.
    fn hint(&self, _camera: &Camera) -> Option<([f64; 2], &'static str)> {
        None
    }
    /// A lesson reached this step, and may want something shown.
    fn stage(&mut self, _step: &Step) {}

    // ---- what a person can do

    /// Things to drag into the scene, as icons with a name shown on hover.
    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![]
    }
    /// Names of groups of these and how many are in each, for a lab with so many
    /// that they only show when the bar is opened.
    fn groups(&self) -> Vec<(&'static str, usize)> {
        vec![]
    }
    /// Those that show while it is closed.
    fn pins(&self) -> Vec<usize> {
        (0..self.slots().len()).collect()
    }
    /// One was let go at this point of the view, or tapped, which means the
    /// middle.
    fn place(&mut self, _slot: usize, _at: [f64; 2], _camera: &Camera) -> Edit {
        Edit::None
    }
    /// Other controls in the bar at the bottom: icons, and few of them.
    fn controls(&mut self, _ui: &mut Ui) -> Edit {
        Edit::None
    }
    /// A list of effects with a switch for each, for the panel of that name.
    fn effects(&mut self, _ui: &mut Ui) -> Option<Edit> {
        None
    }
    fn has_effects(&self) -> bool {
        false
    }
    /// Everything in the scene and all that each thing is, for the panel of that name.
    fn objects(&mut self, _ui: &mut Ui) -> Option<Edit> {
        None
    }
    fn has_objects(&self) -> bool {
        false
    }
    /// A control asked for that panel. Asked once a frame.
    fn wants_objects(&mut self) -> bool {
        false
    }
    /// Take away what is picked, and make another one of it.
    fn remove(&mut self) -> Edit {
        Edit::None
    }
    fn make_another(&mut self) -> Edit {
        Edit::None
    }
    /// A question out of a book that the scene answers, for the panel of that name.
    fn question(&mut self, _ui: &mut Ui) -> Option<Edit> {
        None
    }
    fn has_question(&self) -> bool {
        false
    }
    /// Told before every frame whether time runs, for a lab in which a hand moves
    /// things through time.
    fn running(&mut self, _on: bool) {}
    /// Told before every frame how much of the last step to show, from 0 at its
    /// start to 1 at its end. So slow motion does not go in jumps, for a lab that
    /// can tell what lies between.
    fn between(&mut self, _part: f64) {}
    /// It cannot go on, and says why in the scene. Then time stops.
    fn stopped(&self) -> bool {
        false
    }
    /// It was told to begin again, so time should run. Asked once after a change.
    fn begins(&mut self) -> bool {
        false
    }
    /// Everything the pointer does, before anything else sees it: for a lab with
    /// a camera of its own. `Some` if it was used, and then nothing else happens.
    fn pointer(&mut self, _ui: &Ui, _response: &Response, _rect: Rect) -> Option<Edit> {
        None
    }
    /// The pointer went down, moved or came up. `None` if it holds nothing
    /// here, and then the view moves instead.
    fn touch(&mut self, _touch: Touch) -> Option<Edit> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    None,
    /// Something changed, and undo should come back to just before it.
    New,
    /// The latest change goes on, as while dragging.
    More,
}

/// A slider for `Lab::controls`. One undo takes back a whole drag of it.
pub fn slide(ui: &mut Ui, value: &mut f64, range: std::ops::RangeInclusive<f64>, unit: &str) -> Edit {
    slide_by(ui, value, range, unit, 1)
}

/// The same, with more or fewer decimals.
pub fn slide_by(
    ui: &mut Ui,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
    decimals: usize,
) -> Edit {
    let before = *value;
    let r = ui.add(egui::Slider::new(value, range).suffix(unit).max_decimals(decimals));
    // The slider rounds what it is given, and calls that a change.
    let least = 0.5 * fs_core::math::pow(10.0, -(decimals as f64));
    if (*value - before).abs() < least {
        *value = before;
        return Edit::None;
    }
    match (r.changed(), r.dragged() && !r.drag_started()) {
        (false, _) => Edit::None,
        (_, true) => Edit::More,
        _ => Edit::New,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub phase: Phase,
    /// Where, in metres.
    pub at: V3,
    /// How far off still counts as touching something, in metres.
    pub reach: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// Anything that runs and can be rewound.
pub trait Clock {
    fn playing(&self) -> bool;
    fn play(&mut self, on: bool);
    fn speed(&self) -> f64;
    fn set_speed(&mut self, speed: f64);
    fn usual_speed(&self) -> f64;
    fn step_size(&self) -> f64;
    fn step_number(&self) -> u64;
    fn first(&self) -> u64;
    /// The last step that has been simulated.
    fn head(&self) -> u64;
    fn edits(&self) -> &[u64];
    /// What the observer's clock shows, in seconds.
    fn time(&self) -> f64;
    /// The same at any step, and the step of a time.
    fn time_of(&self, step: f64) -> f64 {
        step * self.step_size()
    }
    fn step_at(&self, time: f64) -> f64 {
        time / self.step_size()
    }
    fn behind(&self) -> bool;
    fn step(&mut self);
    fn seek(&mut self, step: u64);
    fn play_until(&mut self, step: u64);
    fn can_undo(&self) -> bool;
    fn can_redo(&self) -> bool;
    fn undo(&mut self);
    fn redo(&mut self);
}

impl Clock for Session {
    fn playing(&self) -> bool {
        self.playing
    }
    fn play(&mut self, on: bool) {
        self.playing = on;
    }
    fn speed(&self) -> f64 {
        self.speed
    }
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }
    fn usual_speed(&self) -> f64 {
        self.scene().speed
    }
    fn step_size(&self) -> f64 {
        self.world().step_size()
    }
    fn step_number(&self) -> u64 {
        Session::step_number(self)
    }
    fn first(&self) -> u64 {
        Session::first(self)
    }
    fn head(&self) -> u64 {
        Session::head(self)
    }
    fn edits(&self) -> &[u64] {
        Session::edits(self)
    }
    fn time(&self) -> f64 {
        self.world().clock(self.books().observer())
    }
    fn behind(&self) -> bool {
        self.behind
    }
    fn step(&mut self) {
        Session::step(self);
    }
    fn seek(&mut self, step: u64) {
        Session::seek(self, step);
    }
    fn play_until(&mut self, step: u64) {
        Session::play_until(self, step);
    }
    fn can_undo(&self) -> bool {
        Session::can_undo(self)
    }
    fn can_redo(&self) -> bool {
        Session::can_redo(self)
    }
    fn undo(&mut self) {
        Session::undo(self);
    }
    fn redo(&mut self) {
        Session::redo(self);
    }
}

const SAVES: usize = 60;
const UNDOS: usize = 30;
const POINTS: usize = 2000;

/// A reading over the run: step numbers and values.
#[derive(Clone)]
pub struct Line {
    pub name: &'static str,
    pub unit: &'static str,
    pub points: Vec<(u64, f64)>,
}

struct State {
    lab: Box<dyn Lab>,
    saves: BTreeMap<u64, Rc<Box<dyn Lab>>>,
    /// Steps between saves.
    gap: u64,
    /// Steps between points of the readings.
    sparse: u64,
    lines: Vec<Line>,
    head: u64,
    edits: Vec<u64>,
}

impl Clone for State {
    fn clone(&self) -> Self {
        Self {
            lab: self.lab.copy(),
            saves: self.saves.clone(),
            gap: self.gap,
            sparse: self.sparse,
            lines: self.lines.clone(),
            head: self.head,
            edits: self.edits.clone(),
        }
    }
}

/// A lab with its past.
pub struct Bench {
    pub title: &'static str,
    now: State,
    undo: Vec<State>,
    redo: Vec<State>,
    playing: bool,
    speed: f64,
    first: u64,
    stop: Option<u64>,
    /// How much of the last step is shown, and more if steps are due. 1 is all.
    owed: f64,
    behind: bool,
    /// Someone has changed something by hand, so they know that they can.
    touched: bool,
    /// Which readings are drawn against another reading, not against time.
    pub against: BTreeMap<usize, usize>,
}

impl Bench {
    pub fn new(entry: &Entry) -> Self {
        let lab = (entry.build)();
        let (first, speed) = (lab.step_number(), lab.speed());
        let line = |(name, _, unit)| Line { name, unit, points: vec![] };
        let lines = lab.readings().into_iter().map(line).collect();
        let saves = BTreeMap::new();
        let mut now = State { lab, saves, gap: 16, sparse: 1, lines, head: first, edits: vec![] };
        now.remember(first);
        Self {
            title: entry.title,
            now,
            undo: vec![],
            redo: vec![],
            playing: false,
            speed,
            first,
            stop: None,
            owed: 1.0,
            behind: false,
            touched: false,
            against: BTreeMap::new(),
        }
    }

    pub fn lab(&self) -> &dyn Lab {
        &*self.now.lab
    }

    /// To draw it. Changes by hand go through `alter`.
    pub fn lab_mut(&mut self) -> &mut dyn Lab {
        &mut *self.now.lab
    }

    /// Set up what a step of a lesson shows. Rewinding to here finds it so.
    pub fn stage(&mut self, step: &Step) {
        let now = &mut self.now;
        now.lab.stage(step);
        let at = now.lab.step_number();
        now.saves.split_off(&at);
        now.saves.insert(at, Rc::new(now.lab.copy()));
    }

    /// The question of the step was answered: show what happens.
    pub fn answer(&mut self, step: &Step) {
        if !step.then.is_empty() {
            self.stage(&Step { show: step.then.clone(), ..Step::default() });
        }
    }

    pub fn lines(&self) -> &[Line] {
        &self.now.lines
    }

    /// Let a person change it. The old future is dropped, and undo brings it
    /// back. `busy` is false when nothing can have happened, which saves a copy.
    pub fn alter<T>(&mut self, busy: bool, change: impl FnOnce(&mut dyn Lab) -> (T, Edit)) -> T {
        let before = busy.then(|| self.now.clone());
        let usual = self.now.lab.speed();
        let (answer, edit) = change(&mut *self.now.lab);
        self.speed *= self.now.lab.speed() / usual;
        self.playing |= self.now.lab.begins();
        if edit == Edit::None {
            return answer;
        }
        self.touched = true;
        self.owed = 1.0;
        if edit == Edit::New
            && let Some(before) = before
        {
            self.undo.push(before);
            if self.undo.len() > UNDOS {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        let step = self.now.lab.step_number();
        let now = &mut self.now;
        now.saves.split_off(&step);
        now.lines.iter_mut().for_each(|l| l.points.retain(|p| p.0 < step));
        now.edits.retain(|&s| s < step);
        now.edits.push(step);
        now.head = step;
        now.remember(self.first);
        answer
    }

    /// As `Session::advance`.
    pub fn advance(&mut self, seconds: f64, mut enough: impl FnMut() -> bool) {
        self.behind = false;
        if !self.playing {
            return;
        }
        self.owed += seconds * self.speed / self.step_size();
        while self.owed > 1.0 {
            self.now.step(self.first);
            self.owed -= 1.0;
            if self.now.lab.stopped() {
                (self.playing, self.stop, self.owed) = (false, None, 1.0);
                return;
            }
            if self.stop.is_some_and(|s| self.step_number() >= s) {
                (self.playing, self.stop, self.owed) = (false, None, 1.0);
                return;
            }
            // A step of a large grid can take a while, so each one is timed.
            if self.owed > 1.0 && enough() {
                (self.behind, self.owed) = (true, 1.0);
            }
        }
    }
}

impl State {
    fn step(&mut self, first: u64) {
        self.lab.step();
        self.head = self.head.max(self.lab.step_number());
        self.remember(first);
    }

    fn remember(&mut self, first: u64) {
        let step = self.lab.step_number();
        if step.is_multiple_of(self.sparse) {
            for (line, (_, value, _)) in self.lines.iter_mut().zip(self.lab.readings()) {
                if value.is_finite() && line.points.last().is_none_or(|p| p.0 < step) {
                    line.points.push((step, value));
                }
            }
            if self.lines.iter().any(|l| l.points.len() > POINTS) {
                self.sparse *= 2;
                let sparse = self.sparse;
                self.lines.iter_mut().for_each(|l| l.points.retain(|p| p.0.is_multiple_of(sparse)));
            }
        }
        let start = self.edits.last().copied().unwrap_or(first);
        if (step == start || step.is_multiple_of(self.gap)) && !self.saves.contains_key(&step) {
            self.saves.insert(step, Rc::new(self.lab.copy()));
            // Changes by hand keep their saves, so only the others count and get thinned out.
            if self.saves.len() > self.lab.saves() + self.edits.len() {
                self.gap *= 2;
                let (gap, edits) = (self.gap, &self.edits);
                self.saves.retain(|s, _| s.is_multiple_of(gap) || *s == first || edits.contains(s));
            }
        }
    }
}

impl Clock for Bench {
    fn playing(&self) -> bool {
        self.playing
    }
    fn play(&mut self, on: bool) {
        self.playing = on;
        self.stop = None;
    }
    fn speed(&self) -> f64 {
        self.speed
    }
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }
    fn usual_speed(&self) -> f64 {
        self.now.lab.speed()
    }
    fn step_size(&self) -> f64 {
        self.now.lab.step_size()
    }
    fn step_number(&self) -> u64 {
        self.now.lab.step_number()
    }
    fn first(&self) -> u64 {
        self.first
    }
    fn head(&self) -> u64 {
        self.now.head
    }
    fn edits(&self) -> &[u64] {
        &self.now.edits
    }
    fn time(&self) -> f64 {
        self.time_of(self.step_number() as f64)
    }
    fn time_of(&self, step: f64) -> f64 {
        self.now.lab.time_of(step)
    }
    fn step_at(&self, time: f64) -> f64 {
        self.now.lab.step_at(time)
    }
    fn behind(&self) -> bool {
        self.behind
    }
    fn step(&mut self) {
        self.now.step(self.first);
        self.owed = 1.0;
    }
    fn seek(&mut self, step: u64) {
        let (step, here) = (step.max(self.first), self.step_number());
        let (&at, save) = self.now.saves.range(..=step).next_back().expect("the first step is always saved");
        if step < here || at > here {
            self.now.lab = save.copy();
        }
        while self.step_number() < step {
            self.now.step(self.first);
        }
        (self.owed, self.stop) = (1.0, None);
    }
    fn play_until(&mut self, step: u64) {
        (self.stop, self.playing) = (Some(step), true);
    }
    fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn undo(&mut self) {
        if let Some(old) = self.undo.pop() {
            self.speed *= old.lab.speed() / self.now.lab.speed();
            self.redo.push(std::mem::replace(&mut self.now, old));
            self.owed = 1.0;
        }
    }
    fn redo(&mut self) {
        if let Some(new) = self.redo.pop() {
            self.speed *= new.lab.speed() / self.now.lab.speed();
            self.undo.push(std::mem::replace(&mut self.now, new));
            self.owed = 1.0;
        }
    }
}

/// Words beside something in view, moved sideways so that none are cut off.
pub fn kept_in(words: Rect, view: Rect, of: Pos2) -> Rect {
    if !view.x_range().contains(of.x) || words.width() > view.width() {
        return words;
    }
    let shift = (view.left() - words.left()).max(0.0) - (words.right() - view.right()).max(0.0);
    words.translate(Vec2::new(shift, 0.0))
}

/// A ring that beats around the thing to try first, and what to do with it.
fn point_out(painter: &Painter, rect: Rect, at: Pos2, words: &str) {
    if !rect.contains(at) {
        return;
    }
    let beat = painter.ctx().input(|i| (i.time * 0.8).fract()) as f32;
    painter.circle_stroke(at, 14.0 + 20.0 * beat, Stroke::new(3.0, theme::GREEN.gamma_multiply(1.0 - beat)));
    painter.circle_stroke(at, 14.0, Stroke::new(2.0, theme::GREEN));
    let text = painter.layout(
        words.into(),
        egui::FontId::proportional(15.0),
        egui::Color32::WHITE,
        (rect.width() - 60.0).min(260.0),
    );
    let size = text.size() + Vec2::new(22.0, 12.0);
    let half = size.x / 2.0 + 8.0;
    let x = at.x.clamp(rect.left() + half, (rect.right() - half).max(rect.left() + half));
    // Above it, unless it would go under the cards in the upper corners. Then
    // below it, or a little to the side.
    let taken: Vec<Rect> = ["camera", "scenes", "rounds"]
        .into_iter()
        .filter_map(|id| painter.ctx().memory(|m| m.area_rect(egui::Id::unique(id))))
        .map(|r| r.expand(6.0))
        .collect();
    let mut asides = vec![x];
    for r in &taken {
        asides.extend([r.left() - size.x / 2.0, r.right() + size.x / 2.0]);
    }
    let mut best = (f32::INFINITY, true, Rect::NOTHING);
    for above in [true, false] {
        let y = at.y + (32.0 + size.y / 2.0) * if above { -1.0 } else { 1.0 };
        for &x in &asides {
            let card = Rect::from_center_size(Pos2::new(x, y), size);
            let hidden = |r: &Rect| {
                let both = r.intersect(card);
                if both.is_positive() { both.area() } else { 0.0 }
            };
            let out = card.area() - card.intersect(rect.shrink(4.0)).area();
            let cost = 100.0 * (taken.iter().map(hidden).sum::<f32>() + out)
                // Its beak should still point at the place.
                + 1000.0 * ((x - at.x).abs() - size.x / 2.0 + 8.0).max(0.0)
                + (x - asides[0]).abs()
                + if above { 0.0 } else { 40.0 };
            if cost < best.0 {
                best = (cost, above, card);
            }
        }
    }
    let (_, above, card) = best;
    let (edge, way) = if above { (card.bottom(), 1.0) } else { (card.top(), -1.0) };
    let foot = at.x.clamp(card.left() + 16.0, card.right() - 16.0);
    let beak = [Vec2::new(-8.0, -1.0), Vec2::new(8.0, -1.0), Vec2::new(0.0, 9.0)];
    let beak = beak.map(|v| Pos2::new(foot + v.x, edge + way * v.y)).to_vec();
    painter.add(egui::Shape::convex_polygon(beak, theme::GREEN, Stroke::NONE));
    painter.rect_filled(card, 10.0, theme::GREEN);
    painter.galley(card.min + Vec2::new(11.0, 6.0), text, egui::Color32::WHITE);
    painter.ctx().request_repaint();
}

impl Fishsticks {
    /// What runs now: a lab, or a world of bodies.
    pub fn clock(&mut self) -> &mut dyn Clock {
        match &mut self.lab {
            Some(bench) => bench,
            None => &mut self.session,
        }
    }

    pub fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        match &self.lab {
            Some(bench) => bench.lab().laws(accuracy),
            None => self.session.laws(accuracy),
        }
    }

    pub fn open_lab(&mut self, entry: &Entry) {
        let mut bench = Bench::new(entry);
        // It runs at once, so that whatever is touched answers.
        bench.play(true);
        self.session.playing = false;
        self.selected.clear();
        self.let_go();
        (self.about, self.drag, self.enlarged) = (false, None, None);
        if matches!(self.panel, Some(Panel::Object | Panel::Energy)) {
            self.panel = None;
        }
        // A scene with a question or about effects shows that from the start,
        // unless a lesson runs.
        let own = match bench.lab() {
            l if l.has_question() => Some(Panel::Question),
            l if l.has_effects() => Some(Panel::Effects),
            _ => None,
        };
        if own.is_some() && self.lesson.is_none() {
            self.fresh |= self.panel != own;
            self.panel = own;
        } else if matches!(self.panel, Some(Panel::Effects | Panel::Question)) {
            self.panel = None;
        }
        self.lab_open = false;
        self.camera.observer = fs_bodies::World::START.into();
        self.camera.sight = Default::default();
        let (centre, height) = bench.lab().view();
        self.frame(centre, height);
        self.lab = Some(bench);
    }

    /// The view of a lab, and its controls over the lower edge.
    pub fn show_lab(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.fit_view(rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::ink(theme::PAPER));
        let Some(mut bench) = self.lab.take() else { return };
        // A copy is made only when something may be about to change.
        let busy = ui.input(|i| i.pointer.any_down() || i.pointer.any_released() || !i.events.is_empty());
        let playing = bench.playing;
        bench.lab_mut().running(playing);
        let part = bench.owed;
        bench.lab_mut().between(part);
        let taken = bench.alter(busy, |l| {
            let answer = l.pointer(ui, &response, rect);
            (answer.is_some(), answer.unwrap_or(Edit::None))
        });
        if !taken {
            self.touch_lab(ui, rect, &response, &mut bench);
        }
        // A change by hand shows everything as it is now.
        let part = bench.owed;
        bench.lab_mut().between(part);
        bench.lab_mut().draw(&painter, rect, &self.camera);
        if !bench.touched
            && self.lesson.is_none()
            && !self.shooting()
            && !crate::plots::being_read(ui.ctx())
            && let Some((at, words)) = bench.lab().hint(&self.camera)
        {
            point_out(&painter, rect, rect.min + Vec2::new(at[0] as f32, at[1] as f32), words);
        }
        if self.shows_hotbar() {
            self.lab_bar(ui, rect, busy, &mut bench);
        }
        if bench.lab_mut().wants_objects() {
            self.panel = if self.panel == Some(Panel::Object) { None } else { Some(Panel::Object) };
        }
        self.lab = Some(bench);
        self.canvas = rect;
    }

    fn touch_lab(&mut self, ui: &Ui, rect: Rect, response: &Response, bench: &mut Bench) {
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        if let Some(p) = response.hover_pos() {
            self.wheel(ui, local(p));
        }
        let (press, at) = ui.input(|i| (i.pointer.press_origin(), response.interact_pointer_pos()));
        let tell = |phase, p: Pos2, bench: &mut Bench| {
            let touch = Touch { phase, at: self.camera.world_at(local(p)), reach: 14.0 / self.camera.scale };
            bench.alter(true, |l| {
                let answer = l.touch(touch);
                (answer.is_some(), answer.unwrap_or(Edit::None))
            })
        };
        if let Some(p) = press.filter(|_| response.drag_started() || response.clicked()).or(at) {
            if response.drag_started() || response.clicked() {
                self.holding = tell(Phase::Down, p, bench);
            }
            if self.holding && response.dragged() {
                tell(Phase::Move, at.unwrap_or(p), bench);
            }
            if self.holding && (response.drag_stopped() || response.clicked()) {
                tell(Phase::Up, at.unwrap_or(p), bench);
            }
        }
        if response.dragged() && !self.holding && !crate::plots::being_read(ui.ctx()) {
            let d = response.drag_delta();
            self.camera.pan(f64::from(d.x), f64::from(d.y));
        }
        if response.drag_stopped() || response.clicked() {
            self.holding = false;
        }
    }

    /// What can be dragged into the lab, and its other controls.
    fn lab_bar(&mut self, ui: &Ui, rect: Rect, busy: bool, bench: &mut Bench) {
        let slots = bench.lab().slots();
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        let mut put = None;
        let foot = Pos2::new(rect.center().x, rect.bottom() - 10.0);
        let bar = egui::Area::new(egui::Id::unique("lab")).pivot(Align2::CENTER_BOTTOM).fixed_pos(foot);
        let bar = bar.show(ui.ctx(), |ui| {
            ui.set_max_width(rect.width() - 20.0);
            let mut card = crate::panels::card().inner_margin(5).begin(ui);
            {
                let ui = &mut card.content_ui;
                let (groups, pins) = (bench.lab().groups(), bench.lab().pins());
                // Everything there is, in groups, or only what suits the scene.
                let rows: Vec<(&str, Vec<usize>)> = if self.lab_open && !groups.is_empty() {
                    let mut next = 0..;
                    groups.iter().map(|g| (g.0, next.by_ref().take(g.1).collect())).collect()
                } else {
                    vec![("", pins)]
                };
                let most = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
                let more = !groups.is_empty();
                for (k, (group, row)) in rows.iter().enumerate().filter(|r| !r.1.1.is_empty()) {
                    let labels = if group.is_empty() { 0.0 } else { 62.0 };
                    let all = most as f32 + f32::from(u8::from(more));
                    let side = ((rect.width() - 42.0 - labels) / all).clamp(28.0, 50.0);
                    let side = if self.lab_open { side.min(40.0) } else { side };
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.horizontal(|ui| {
                        if !group.is_empty() {
                            let (at, _) = ui.allocate_exact_size(Vec2::new(labels, side), Sense::hover());
                            let font = egui::FontId::proportional(11.5);
                            let from = at.left_center() + Vec2::new(6.0, 0.0);
                            ui.painter().text(from, Align2::LEFT_CENTER, group, font, theme::SOFT_INK);
                        }
                        for &i in row {
                            let (icon, name) = &slots[i];
                            let (at, slot) =
                                ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
                            slot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                            if slot.hovered() || self.lab_drag == Some(i) {
                                ui.painter().rect_filled(at.shrink(1.0), 9.0, theme::PICKED);
                            }
                            icon.paint(ui.painter(), at.shrink(side * 0.2), theme::INK, theme::YELLOW);
                            if slot.clicked() {
                                put = Some((i, local(rect.center())));
                            }
                            if slot.drag_started() {
                                self.lab_drag = Some(i);
                            }
                            slot.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(*name);
                        }
                        if more && k == 0 {
                            let gap = side * (most - row.len()) as f32;
                            ui.add_space(gap);
                            let (at, dots) = ui.allocate_exact_size(Vec2::splat(side), Sense::click());
                            let name = if self.lab_open { "Show less" } else { "Show everything" };
                            dots.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                            if dots.hovered() || self.lab_open {
                                ui.painter().rect_filled(at.shrink(1.0), 9.0, theme::PICKED);
                            }
                            for x in [-6.0, 0.0, 6.0] {
                                ui.painter().circle_filled(at.center() + Vec2::new(x, 0.0), 2.2, theme::INK);
                            }
                            if dots.on_hover_text(name).clicked() {
                                self.lab_open = !self.lab_open;
                            }
                        }
                    });
                }
                ui.spacing_mut().item_spacing.x = 6.0;
                if rect.width() < 500.0 {
                    ui.spacing_mut().slider_width = 55.0;
                }
                bench.alter(busy, |l| ((), l.controls(ui)));
            }
            // Some labs are all in the scene, and need no bar.
            if card.content_ui.min_rect().width() > 1.0 {
                card.end(ui);
            }
        });
        self.bar = bar.response.rect;
        if let Some(i) = self.lab_drag {
            let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
            let free = at.filter(|&p| rect.contains(p) && !self.bar.contains(p));
            if !down {
                self.lab_drag = None;
                put = free.map(|p| (i, local(p)));
            } else if let (Some(at), Some((icon, _))) = (at, slots.get(i)) {
                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("carried"));
                let painter = ui.ctx().layer_painter(layer);
                painter.circle(at, 20.0, theme::GREEN.gamma_multiply(0.2), Stroke::new(1.6, theme::GREEN));
                icon.paint(
                    &painter,
                    Rect::from_center_size(at, Vec2::splat(26.0)),
                    theme::INK,
                    theme::YELLOW,
                );
            }
        }
        if let Some((slot, at)) = put {
            bench.alter(true, |l| ((), l.place(slot, at, &self.camera)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_session::lessons;

    /// x doubles, less a little that depends on the step.
    #[derive(Clone)]
    struct Toy(u64, f64);

    impl Lab for Toy {
        fn about(&self) -> &str {
            ""
        }
        fn step(&mut self) {
            self.0 += 1;
            self.1 = (self.1 * 1.7 + 0.1 * self.0 as f64).fract();
        }
        fn step_size(&self) -> f64 {
            0.01
        }
        fn step_number(&self) -> u64 {
            self.0
        }
        fn copy(&self) -> Box<dyn Lab> {
            Box::new(self.clone())
        }
        fn laws(&self, _: f64) -> Vec<Verdict> {
            vec![]
        }
        fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
            vec![("x", self.1, "m")]
        }
        fn view(&self) -> (V3, f64) {
            (V3::ZERO, 1.0)
        }
        fn observer(&self) -> &str {
            "Table"
        }
        fn draw(&mut self, _: &Painter, _: Rect, _: &Camera) {}
        fn touch(&mut self, t: Touch) -> Option<Edit> {
            self.1 = t.at.x;
            Some(if t.phase == Phase::Down { Edit::New } else { Edit::More })
        }
    }

    fn bench() -> Bench {
        Bench::new(&Entry { id: "toy", title: "Toy", topic: Topic::Motion, build: || Box::new(Toy(0, 0.3)) })
    }

    fn x(b: &Bench) -> f64 {
        b.lab().readings()[0].1
    }

    fn poke(b: &mut Bench, phase: Phase, to: f64) {
        let touch = Touch { phase, at: V3::X * to, reach: 0.0 };
        b.alter(true, |l| ((), l.touch(touch).unwrap()));
    }

    #[test]
    fn rewinding_gives_the_same_bits() {
        let mut b = bench();
        b.seek(777);
        let middle = x(&b);
        b.seek(5000);
        let end = x(&b);
        b.seek(777);
        assert_eq!((x(&b), b.head()), (middle, 5000));
        b.seek(5000);
        assert_eq!(x(&b), end);
        assert!(b.now.saves.len() <= SAVES && b.lines()[0].points.len() <= POINTS);
    }

    #[test]
    fn one_undo_takes_back_a_whole_drag() {
        let mut b = bench();
        b.seek(300);
        b.seek(100);
        let old = x(&b);
        poke(&mut b, Phase::Down, 0.5);
        poke(&mut b, Phase::Move, 0.6);
        poke(&mut b, Phase::Move, 0.7);
        assert_eq!((x(&b), b.head(), b.edits()), (0.7, 100, &[100][..]));
        b.seek(200);
        b.seek(100);
        assert_eq!(x(&b), 0.7);
        b.undo();
        assert_eq!((x(&b), b.head(), b.can_undo()), (old, 300, false));
        b.redo();
        assert_eq!(x(&b), 0.7);
    }

    /// Every frame of a slow drag is a change at a step of its own.
    #[test]
    fn a_long_drag_can_be_rewound() {
        let mut b = bench();
        poke(&mut b, Phase::Down, 0.5);
        let mut seen = vec![];
        for i in 1..500 {
            b.seek(3 * i);
            poke(&mut b, Phase::Move, (i as f64 * 0.37).fract());
            seen.push((3 * i, x(&b)));
        }
        b.seek(9000);
        for (step, was) in seen {
            b.seek(step);
            assert_eq!(x(&b), was);
        }
    }

    /// Lessons about bodies are checked in `crates/session/tests/lessons.rs`.
    #[test]
    fn labs_agree_with_their_lessons() {
        for l in lessons() {
            if fs_scene::preset(&l.scene).is_some() {
                continue;
            }
            let entry = find(&l.scene).unwrap_or_else(|| panic!("{}: no scene called {}", l.title, l.scene));
            let mut b = Bench::new(entry);
            for s in &l.steps {
                b.stage(s);
                b.answer(s);
                if let Some(until) = s.until {
                    b.seek((until / b.step_size()).round() as u64);
                }
                let Some(id) = &s.law else { continue };
                let all = b.lab().laws(crate::panels::ACCURACY);
                let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{}: {id}", l.title));
                let right = if s.holds { fs_laws::State::Holds } else { fs_laws::State::FailsAsPredicted };
                assert_eq!(v.state(), right, "{}: {v:?}", l.title);
            }
        }
    }

    #[test]
    fn no_law_is_broken_in_any_lab() {
        for e in LABS {
            let mut b = Bench::new(e);
            for step in [1, 400] {
                b.seek(b.first() + step);
                for v in b.lab().laws(crate::panels::ACCURACY) {
                    assert_ne!(v.state(), fs_laws::State::Broken, "{} at step {step}: {v:?}", e.id);
                }
            }
        }
    }
}
