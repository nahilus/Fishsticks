//! Running a scene: play, step, rewind, edit and undo.
//! See docs/engine/time-and-replay.md and docs/app/timeline.md.

mod lesson;
mod note;
mod plot;

pub use lesson::{Lesson, Step, Unit, course, lesson, lessons};
pub use note::{Note, note, notes};
pub use plot::{Along, Measure, Plot, Point};

use fs_bodies::{Books, History, World};
use fs_core::{Observer, System};
use fs_laws::Verdict;
use fs_scene::Scene;
use std::collections::BTreeMap;
use std::sync::Arc;

const SAVES: usize = 200;
const TRACE: usize = 3000;
/// Most steps to go through again when the system or the observer changes.
const REREAD: u64 = 30_000;

struct Save {
    world: World,
    books: Books,
}

/// Everything undo has to bring back.
#[derive(Clone)]
struct State {
    scene: Scene,
    world: World,
    /// Runs ahead by the scene's lead and writes the history.
    ahead: Option<World>,
    books: Books,
    history: History,
    saves: BTreeMap<u64, Arc<Save>>,
    gap: u64,
    plots: Vec<Plot>,
    /// Where the run begins. A saved scene may have run before.
    first: u64,
    head: u64,
    edits: Vec<u64>,
}

pub struct Session {
    now: State,
    undo: Vec<State>,
    redo: Vec<State>,
    pub playing: bool,
    pub speed: f64,
    /// Stop playing here.
    stop: Option<u64>,
    /// Fraction of a step still owed to the screen.
    owed: f64,
    /// The machine could not keep up with the chosen speed.
    pub behind: bool,
}

impl Session {
    pub fn new(scene: Scene) -> Self {
        let mut world = scene.world.clone();
        world.feel();
        let scene_start = world.step_number();
        let books = Books::open(&world, scene.system.clone(), scene.view.clone());
        let speed = scene.speed;
        let ahead = (scene.lead > 0.0).then(|| world.clone());
        let mut now = State {
            ahead,
            world,
            books,
            scene,
            history: History::new(TRACE),
            saves: BTreeMap::new(),
            gap: 16,
            plots: vec![],
            first: scene_start,
            head: scene_start,
            edits: vec![],
        };
        now.remember();
        Self { now, undo: vec![], redo: vec![], playing: false, speed, stop: None, owed: 0.0, behind: false }
    }

    pub fn world(&self) -> &World {
        &self.now.world
    }

    pub fn scene(&self) -> &Scene {
        &self.now.scene
    }

    pub fn books(&self) -> &Books {
        &self.now.books
    }

    pub fn history(&self) -> &History {
        &self.now.history
    }

    pub fn step_number(&self) -> u64 {
        self.now.world.step_number()
    }

    /// The last step that has been simulated.
    pub fn head(&self) -> u64 {
        self.now.head
    }

    /// The step the run begins with.
    pub fn first(&self) -> u64 {
        self.now.first
    }

    pub fn edits(&self) -> &[u64] {
        &self.now.edits
    }

    /// Check every law for the chosen system and observer since the books opened.
    pub fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        fs_laws::check(&self.now.books, accuracy)
    }

    /// Let `seconds` of real time pass. `enough` is asked after every few steps
    /// whether the frame's time is used up.
    pub fn advance(&mut self, seconds: f64, mut enough: impl FnMut() -> bool) {
        self.behind = false;
        if !self.playing {
            return;
        }
        self.owed += seconds * self.speed / self.now.world.step_size();
        while self.owed >= 1.0 {
            self.step();
            self.owed -= 1.0;
            if self.stop.is_some_and(|s| self.step_number() >= s) {
                self.playing = false;
                self.stop = None;
                self.owed = 0.0;
                return;
            }
            if self.step_number().is_multiple_of(8) && enough() {
                self.behind = self.owed >= 1.0;
                self.owed = 0.0;
            }
        }
    }

    pub fn play_until(&mut self, step: u64) {
        self.stop = Some(step);
        self.playing = true;
    }

    pub fn step(&mut self) {
        self.now.step();
    }

    pub fn step_back(&mut self) {
        self.seek(self.step_number().saturating_sub(1));
    }

    /// Go to any moment. Later than the head, it is simulated.
    pub fn seek(&mut self, step: u64) {
        self.now.seek(step);
        self.owed = 0.0;
        self.stop = None;
    }

    /// Choose what the laws are checked for. The books are kept again from the
    /// last edit, so the answer covers the whole interval. After a long run they
    /// go back only as far as takes a moment, and say so by their step count.
    pub fn watch(&mut self, system: System, observer: Observer) {
        if *self.now.books.system() == system && *self.now.books.observer() == observer {
            return;
        }
        let here = self.step_number();
        let start = self.now.edits.last().copied().unwrap_or(self.now.first);
        let far = here.saturating_sub(REREAD).max(start);
        let saves = &self.now.saves;
        let near = saves.range(far..=here).next().or(saves.range(..=here).next_back());
        let from = near.map_or(start, |s| *s.0);
        let mut older = std::mem::take(&mut self.now.saves);
        let world = older[&from].world.clone();
        older.retain(|&step, _| step < from);
        // The worlds before that are still good, their books are not.
        for save in older.values_mut() {
            let books = Books::open(&save.world, system.clone(), observer.clone());
            *save = Arc::new(Save { world: save.world.clone(), books });
        }
        self.now.saves = older;
        self.now.books = Books::open(&world, system, observer);
        self.now.world = world;
        self.now.remember();
        let head = self.now.head;
        self.now.seek(here);
        self.now.head = head;
    }

    /// Change the world by hand. The old future is dropped, and undo brings it
    /// back. The change comes from outside, so the books start again.
    pub fn edit(&mut self, change: impl FnOnce(&mut World)) {
        self.keep_for_undo();
        self.now.alter(change);
    }

    /// Continue the latest edit, as while dragging, without a new undo entry.
    pub fn adjust(&mut self, change: impl FnOnce(&mut World)) {
        self.now.alter(change);
    }

    /// Change how the scene is shown or described, not the world.
    pub fn restyle(&mut self, change: impl FnOnce(&mut Scene)) {
        change(&mut self.now.scene);
    }

    pub fn keep_for_undo(&mut self) {
        self.undo.push(self.now.clone());
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn plots(&self) -> &[Plot] {
        &self.now.plots
    }

    pub fn add_plot(&mut self, plot: Plot) {
        let plot = self.filled(plot);
        self.now.plots.push(plot);
    }

    /// Put something else along the foot of a plot, or time.
    pub fn plot_against(&mut self, index: usize, along: Option<Along>) {
        let plot = self.now.plots[index].clone().against(along);
        self.now.plots[index] = self.filled(plot);
    }

    fn filled(&self, mut plot: Plot) -> Plot {
        let start = self.now.edits.last().copied().unwrap_or(self.now.first);
        let mut world = self.now.saves[&start].world.clone();
        plot.record(&world);
        while world.step_number() < self.now.head {
            world.step();
            plot.record(&world);
        }
        plot
    }

    pub fn remove_plot(&mut self, index: usize) {
        self.now.plots.remove(index);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(old) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.now, old));
        }
    }

    pub fn redo(&mut self) {
        if let Some(new) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.now, new));
        }
    }
}

impl State {
    fn step(&mut self) {
        self.world.step();
        self.books.enter(&self.world);
        self.head = self.head.max(self.world.step_number());
        self.remember();
    }

    fn remember(&mut self) {
        self.history.record(&self.world);
        for p in &mut self.plots {
            p.record(&self.world);
        }
        if let Some(ahead) = &mut self.ahead {
            let lead = (self.scene.lead / ahead.step_size()).ceil() as u64;
            while ahead.step_number() < self.world.step_number() + lead {
                ahead.step();
                self.history.record(ahead);
            }
        }
        let step = self.world.step_number();
        let start = self.edits.last().copied().unwrap_or(self.first);
        if (step == start || step.is_multiple_of(self.gap)) && !self.saves.contains_key(&step) {
            let save = Save { world: self.world.clone(), books: self.books.clone() };
            self.saves.insert(step, Arc::new(save));
            // Changes by hand keep their saves, so only the others count and get thinned out.
            if self.saves.len() > SAVES + self.edits.len() {
                self.gap *= 2;
                let (gap, first, edits) = (self.gap, self.first, &self.edits);
                self.saves.retain(|s, _| s.is_multiple_of(gap) || *s == first || edits.contains(s));
            }
        }
    }

    fn seek(&mut self, step: u64) {
        let step = step.max(self.first);
        let here = self.world.step_number();
        let (&at, save) = self.saves.range(..=step).next_back().expect("the first step is always saved");
        if step < here || at > here {
            self.world = save.world.clone();
            self.books = save.books.clone();
        }
        while self.world.step_number() < step {
            self.step();
        }
    }

    fn alter(&mut self, change: impl FnOnce(&mut World)) {
        let step = self.world.step_number();
        change(&mut self.world);
        self.world.feel();
        let still = |id: &fs_core::Id| self.world.is_body(*id);
        let system = System::new(self.books.system().ids().iter().copied().filter(still));
        self.books = Books::open(&self.world, system, self.books.observer().clone());
        self.saves.split_off(&step);
        self.history.cut(step.wrapping_sub(1));
        for p in &mut self.plots {
            p.cut(step);
        }
        if step == self.first {
            self.history = History::new(TRACE);
        }
        self.ahead = self.ahead.is_some().then(|| self.world.clone());
        self.head = step;
        self.edits.retain(|&s| s < step);
        self.edits.push(step);
        self.remember();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_scene::preset;

    fn session(id: &str) -> Session {
        Session::new((preset(id).unwrap().build)())
    }

    #[test]
    fn seeking_gives_the_same_bits_as_running() {
        let mut s = session("orbit");
        s.seek(1000);
        let end = s.world().digest();
        s.seek(137);
        let middle = s.world().digest();
        s.seek(1000);
        assert_eq!(s.world().digest(), end);
        s.seek(137);
        assert_eq!(s.world().digest(), middle);
        assert_eq!(s.head(), 1000);
    }

    #[test]
    fn what_rests_is_held_before_the_first_step() {
        let s = session("truck");
        let w = s.world();
        let (truck, ground) = (w.find("Truck").unwrap(), w.find("Ground").unwrap());
        assert!(w.acceleration(truck).by(ground).value.length() < 1e-2);
        assert!(!w.contacts().is_empty());
    }

    #[test]
    fn an_edit_drops_the_future_and_undo_restores_it() {
        let mut s = session("spring");
        s.seek(500);
        s.seek(200);
        let old = s.world().digest();
        s.edit(|w| w.boost(fs_core::v3(1.0, 0.0, 0.0)));
        assert_eq!(s.head(), 200);
        s.undo();
        assert_eq!((s.head(), s.world().digest()), (500, old));
        s.redo();
        assert_eq!(s.head(), 200);
    }

    #[test]
    fn a_plot_added_late_matches_one_added_early() {
        let height = || {
            let measure = |w: &World| Some(w.position(w.find("Ball")?).by(w.find("Ground")?).value.y);
            Plot::new("height", "m", Arc::new(measure))
        };
        let mut s = session("drop");
        s.add_plot(height());
        s.seek(700);
        s.seek(200);
        s.add_plot(height());
        assert_eq!(s.plots()[0].points(), s.plots()[1].points());
        assert_eq!(s.plots()[0].points().len(), 701);
    }

    #[test]
    fn a_plot_against_another_quantity_pairs_the_same_moments() {
        let part = |x: bool| -> Measure {
            Arc::new(move |w: &World| {
                let r = w.position(w.find("Ball")?).by(w.find("Ground")?).value;
                Some(if x { r.x } else { r.y })
            })
        };
        let mut s = session("truck");
        s.add_plot(Plot::new("y", "m", part(false)));
        s.seek(900);
        let along = Along { name: "x".into(), unit: "m".into(), measure: part(true) };
        s.plot_against(0, Some(along.clone()));
        s.seek(1000);
        let points = s.plots()[0].points().to_vec();
        assert_eq!(points.len(), 1001);
        for p in [points[0], points[500], points[950]] {
            s.seek(p.step);
            assert_eq!((Some(p.along), Some(p.value)), (part(true)(s.world()), part(false)(s.world())));
        }
        s.plot_against(0, None);
        assert_eq!(s.plots()[0].points()[500].along, 500.0 * s.world().step_size());
        assert_eq!(s.plots()[0].points()[500].value, points[500].value);
    }

    #[test]
    fn changing_the_watched_system_keeps_the_interval() {
        let mut s = session("drop");
        s.seek(300);
        let ball = s.world().find("Ball").unwrap();
        s.watch(System::new([ball]), Observer::at(World::START));
        assert_eq!((s.step_number(), s.books().steps(), s.head()), (300, 300, 300));
        assert!(s.books().momentum.get().length() > 1.0);
    }

    #[test]
    fn after_a_long_run_the_books_go_back_only_so_far() {
        let mut s = session("orbit");
        s.seek(3 * REREAD);
        let end = s.world().digest();
        let gold = s.world().find("Gold").unwrap();
        s.watch(System::new([gold]), Observer::at(World::START));
        assert_eq!((s.step_number(), s.world().digest()), (3 * REREAD, end));
        assert!((1..=REREAD).contains(&s.books().steps()));
        // Earlier moments can still be reached, and are kept for the new system.
        s.seek(1000);
        assert_eq!(s.books().system(), &System::new([gold]));
        s.seek(3 * REREAD);
        assert_eq!(s.world().digest(), end);
        assert!(s.laws(1e-3).iter().all(|v| v.state() != fs_laws::State::Broken));
    }
    #[test]
    fn sparse_paths_stay_round() {
        // After thirty years a sample is kept every few days or weeks.
        let mut s = session("solar-system");
        s.seek(30 * 4383);
        let (sun, mercury) = (s.world().find("Sun").unwrap(), s.world().find("Mercury").unwrap());
        let path = s.history().path(s.world(), mercury, &sun.into(), s.step_number());
        let far: Vec<f64> = path.iter().filter_map(|p| p.1).map(|r| r.length()).collect();
        assert!(far.len() > s.history().len());
        let (low, high) = far.iter().fold((f64::MAX, 0.0f64), |(a, b), &r| (a.min(r), b.max(r)));
        // Its real nearest and farthest: 46.0 and 69.8 million kilometres.
        assert!(low > 45.5e9 && high < 70.3e9, "{low:e} to {high:e}");
    }
    #[test]
    fn a_scene_saved_mid_run_goes_on_from_there() {
        let mut scene = (fs_scene::preset("spring").unwrap().build)();
        scene.world.run(777);
        let mut s = Session::new(scene);
        assert_eq!((s.first(), s.head(), s.step_number()), (777, 777, 777));
        s.seek(9000);
        s.seek(0);
        assert_eq!((s.step_number(), s.head(), s.books().steps()), (777, 9000, 0));
        s.seek(1200);
        let red = s.world().find("Red").unwrap();
        s.watch(System::new([red]), Observer::at(World::START));
        assert_eq!((s.step_number(), s.books().steps()), (1200, 423));
        s.seek(777);
        s.edit(|w| w.rename(red, "Rot"));
        s.step_back();
        assert_eq!(s.step_number(), 777);
        s.undo();
        assert_eq!((s.head(), s.world().name(red)), (9000, "Red"));
    }

    #[test]
    fn no_law_is_broken_in_any_preset() {
        for p in fs_scene::PRESETS {
            let mut s = Session::new((p.build)());
            for step in [1, 1500] {
                s.seek(step);
                for v in s.laws(1e-3) {
                    assert_ne!(v.state(), fs_laws::State::Broken, "{} at step {step}: {v:?}", p.id);
                }
            }
        }
    }
}
