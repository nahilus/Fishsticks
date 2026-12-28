//! The chamber: one simulation for all scenes with nuclei and particles. It holds
//! atoms and sources that decay, things that fly, matter in their way, and bags of
//! quarks. A list says what happens when two meet. See docs/engine/nuclei.md.
//!
//! Lengths are in metres, times in seconds, energies in MeV, momenta in MeV/c.

use crate::decay::{mean_life, ways};
use crate::hill;
use crate::matter::{SLOW, Stuff, VACUUM, WATER};
use crate::particle::{Particle, find};
use crate::quarks::{Bag, Flavour, SNAP, contents};
use crate::reaction::{Flying, Reaction, UNITS, Wrong, fly_apart, lay_flat, total};
use fs_core::constants::NATURE;
use fs_core::math::{Sum, TAU, atan2, cos, expm1, ln, log1p, sin, turn};
use fs_core::{Random, V3, v3};
use std::collections::VecDeque;

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Old nuclei grow tired.
    Memory,
    /// The chance of a decay in a step is a little too high.
    Hasty,
    /// Matter takes less light than it should.
    Thin,
    /// Matter slows charges less than it should.
    Smooth,
    /// The hill between nuclei is easier to get through.
    Low,
    /// What charges lose in matter is forgotten.
    Forgetful,
}

/// What nature counts, added up over many things.
#[derive(Clone, Copy, Debug, Default)]
pub struct Book {
    pub energy: Sum,
    pub charge: i64,
    pub baryon: i64,
    pub lepton: [i64; 2],
}

impl Book {
    fn add(&mut self, what: &Particle, energy: f64) {
        self.energy.add(energy);
        self.charge += i64::from(what.charge);
        self.baryon += i64::from(what.baryon);
        self.lepton[0] += i64::from(what.lepton[0]);
        self.lepton[1] += i64::from(what.lepton[1]);
    }

    /// Charge, baryon number and the two lepton numbers.
    pub fn counts(&self) -> [i64; 4] {
        [self.charge, self.baryon, self.lepton[0], self.lepton[1]]
    }
}

/// A nucleus that stays where it is.
#[derive(Clone, Copy, Debug)]
pub struct Atom {
    pub what: &'static Particle,
    pub r: V3,
    /// The step in which it was made.
    pub born: u64,
    /// It was here, and just so, at the last change by hand.
    first: bool,
    /// The step from which it can be hit.
    ready: u64,
    rate: f64,
}

/// A lump of many atoms, far more than ever decay here.
#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub what: &'static Particle,
    pub r: V3,
    /// Decays in a second that send their main ray out.
    pub often: f64,
    /// Rays go to the right within this angle of it, in radians, and the holder of
    /// the lump swallows the others. All ways are open at π.
    pub spread: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Flyer {
    pub what: &'static Particle,
    pub r: V3,
    pub p: V3,
    /// Which track it draws.
    track: u64,
    /// Where and how it began, for the law about matter that light goes through.
    from: V3,
    counted: bool,
    /// How much matter it can still go through before it is taken, counted so
    /// that e^(−depth) of all get further.
    depth: f64,
    /// Seconds on its own clock until it decays.
    life: f64,
    /// Matter that it has been in since it entered, with its energy then.
    entered: Option<(&'static Stuff, f64, f64)>,
}

impl Flyer {
    pub fn flying(&self) -> Flying {
        Flying { what: self.what, p: self.p }
    }
}

/// Where something flew.
#[derive(Clone, Debug)]
pub struct Track {
    pub id: u64,
    pub what: &'static Particle,
    pub points: Vec<V3>,
    /// The step in which it ended.
    pub ended: Option<u64>,
}

/// A block of matter, with sides along x and y.
#[derive(Clone, Copy, Debug)]
pub struct Slab {
    pub stuff: &'static Stuff,
    pub at: V3,
    pub half: [f64; 2],
    /// A thin sheet is drawn thicker than it is. It is so many times thinner in
    /// truth.
    pub thinner: f64,
}

impl Slab {
    pub fn holds(&self, r: V3) -> bool {
        (r.x - self.at.x).abs() < self.half[0] && (r.y - self.at.y).abs() < self.half[1]
    }

    /// Its real thickness along x.
    pub fn thick(&self) -> f64 {
        2.0 * self.half[0] / self.thinner
    }
}

/// Something that happened.
#[derive(Clone, Debug)]
pub struct Event {
    pub reaction: Reaction,
    pub r: V3,
    pub step: u64,
    pub came: Vec<Flying>,
    pub out: Vec<Flying>,
}

/// Chances added up, to compare with what came.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub came: u64,
    pub chance: Sum,
    /// Mean square of the scatter that chance gives.
    pub scatter: Sum,
}

impl Tally {
    fn add(&mut self, came: bool, chance: f64) {
        self.came += u64::from(came);
        self.chance.add(chance);
        self.scatter.add(chance * (1.0 - chance));
    }
}

/// How far a charge got in one kind of matter: energies on the way in and out, and
/// the metres.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub what: &'static Particle,
    pub stuff: &'static Stuff,
    pub energy: [f64; 2],
    pub length: f64,
}

/// Counts what flies into it: alpha, beta, gamma and others. No neutrinos.
#[derive(Clone, Copy, Debug)]
pub struct Counter {
    pub at: V3,
    pub half: [f64; 2],
    pub counts: [u64; 4],
    /// The step of the latest.
    pub latest: Option<u64>,
}

/// Where in `Counter::counts` it goes.
pub fn kind(what: &Particle) -> usize {
    match what.id {
        "alpha" => 0,
        "electron" | "positron" => 1,
        "photon" => 2,
        _ => 3,
    }
}

#[derive(Clone, Debug)]
pub struct Chamber {
    /// Half its width and height. What gets further is gone.
    pub half: [f64; 2],
    /// What fills it.
    pub fill: &'static Stuff,
    /// Magnetic field, out of the picture, in tesla.
    pub field: f64,
    pub atoms: Vec<Atom>,
    pub sources: Vec<Source>,
    pub slabs: Vec<Slab>,
    pub bags: Vec<Bag>,
    pub counter: Option<Counter>,
    /// What happens when a thing that flies meets one that rests. The first is the
    /// one that flies.
    pub rules: Vec<Reaction>,
    /// How near is a hit, in metres.
    pub reach: f64,
    /// A nucleus that was hit is replaced by a fresh one after so many steps.
    pub rest: Option<u64>,
    /// New atoms take the place of those that decay, as in something that eats.
    pub fed: bool,
    /// Atoms wait for `wait` to decay, instead of doing it as time goes by.
    pub calm: bool,
    /// Nuclei are free: what is left after a decay flies off with its kick.
    /// Otherwise it stays, and the kick warms what is around it.
    pub loose: bool,
    /// Nuclei push each other away. Then `rules` need them to touch.
    pub push: bool,
    flyers: Vec<Flyer>,
    tracks: Vec<Track>,
    events: VecDeque<Event>,
    /// Energy that matter took, as heat. It is part of `kept`.
    pub heat: Sum,
    /// What was put in, went out over the edge, or stays in matter.
    pub put: Book,
    pub gone: Book,
    pub kept: Book,
    /// Of all that happened: motion that was set free, and what the masses say.
    pub freed: Sum,
    pub q: Sum,
    pub happened: u64,
    /// Since the last change by hand: decays of atoms younger and older than a
    /// half-life, decays of sources, light that matter took, and hills climbed.
    pub by_age: [Tally; 2],
    pub lumps: Tally,
    pub light: Tally,
    pub hills: Tally,
    /// Waits, and their sum in units of the mean each should have.
    pub waits: (u64, Sum),
    /// Seconds that `wait` let go by.
    pub calendar: f64,
    pub path: Option<Path>,
    /// How near the latest two that pushed each other came.
    pub nearest: Option<f64>,
    nearing: bool,
    /// Whether what flies leaves tracks.
    pub draws: bool,
    /// Steps for which an ended track is kept.
    pub fade: u64,
    pub random: Random,
    step: f64,
    steps: u64,
    marked: u64,
    /// Kinds of atoms at the last change by hand, with how many there were.
    first: Vec<(&'static Particle, usize)>,
    names: u64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

impl Chamber {
    pub fn new(half: [f64; 2], step: f64, seed: u64) -> Self {
        Self {
            half,
            fill: &VACUUM,
            field: 0.0,
            atoms: vec![],
            sources: vec![],
            slabs: vec![],
            bags: vec![],
            counter: None,
            rules: vec![],
            reach: 0.0,
            rest: None,
            fed: false,
            calm: false,
            loose: false,
            push: false,
            flyers: vec![],
            tracks: vec![],
            events: VecDeque::new(),
            heat: Sum::default(),
            put: Book::default(),
            gone: Book::default(),
            kept: Book::default(),
            freed: Sum::default(),
            q: Sum::default(),
            happened: 0,
            by_age: Default::default(),
            lumps: Tally::default(),
            light: Tally::default(),
            hills: Tally::default(),
            waits: Default::default(),
            calendar: 0.0,
            path: None,
            nearest: None,
            nearing: false,
            draws: true,
            fade: 100,
            random: Random::new(seed),
            step,
            steps: 0,
            marked: 0,
            first: vec![],
            names: 0,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    #[cfg(feature = "sabotage")]
    fn has(&self, bug: Sabotage) -> bool {
        self.sabotage == Some(bug)
    }

    // ---- putting things in

    /// Something was changed by hand: chances are counted anew from here.
    pub fn mark(&mut self) {
        self.marked = self.steps;
        self.by_age = Default::default();
        self.lumps = Tally::default();
        self.light = Tally::default();
        self.hills = Tally::default();
        self.waits = Default::default();
        self.path = None;
        self.flyers.iter_mut().for_each(|f| (f.counted, f.entered) = (false, None));
        self.first.clear();
        for a in &mut self.atoms {
            a.first = true;
            match self.first.iter_mut().find(|f| f.0.id == a.what.id) {
                Some(f) => f.1 += 1,
                None => self.first.push((a.what, 1)),
            }
        }
    }

    /// Begin at this step instead of the first, in the place of another chamber.
    pub fn begin_at(&mut self, step: u64) {
        self.steps = step;
        for a in &mut self.atoms {
            (a.born, a.ready) = (step, step);
        }
        self.marked = step;
    }

    pub fn add_atom(&mut self, what: &'static Particle, r: V3) {
        self.put.add(what, what.mass);
        self.atoms.push(self.atom(what, r));
    }

    fn atom(&self, what: &'static Particle, r: V3) -> Atom {
        Atom { what, r, born: self.steps, first: false, ready: self.steps, rate: 1.0 / mean_life(what) }
    }

    /// Take one out.
    pub fn take_atom(&mut self, i: usize) -> Atom {
        let a = self.atoms.remove(i);
        self.gone.add(a.what, a.what.mass);
        a
    }

    /// Change what an atom is, by hand.
    pub fn swap_atom(&mut self, i: usize, what: &'static Particle) {
        let r = self.atoms[i].r;
        self.gone.add(self.atoms[i].what, self.atoms[i].what.mass);
        self.put.add(what, what.mass);
        self.atoms[i] = self.atom(what, r);
    }

    /// Add a proton or a neutron to atom `i`, which makes it this. What it gains by
    /// that leaves as light. If it gains nothing, the hand has to press it in. Gives
    /// the energy set free, in MeV.
    pub fn join(&mut self, i: usize, one: &'static Particle, new: &'static Particle) -> f64 {
        let a = self.atoms[i];
        let light = find("photon").expect("listed");
        let reaction = Reaction { before: vec![one, a.what], after: vec![new, light] };
        let q = reaction.q();
        if q <= 0.0 {
            self.swap_atom(i, new);
            return q;
        }
        self.put.add(one, one.mass);
        self.change_atom(i, reaction);
        q
    }

    /// Throw something in.
    pub fn shoot(&mut self, what: &'static Particle, r: V3, p: V3) {
        let push = self.potential_with(what, r);
        self.put.add(what, UNITS.energy(p, what.mass) + push);
        self.fly(what, r, p);
    }

    pub fn add_bag(&mut self, what: &'static Particle, at: V3) -> bool {
        let Some(bag) = Bag::new(what, at, V3::ZERO, self.steps, &mut self.random) else { return false };
        self.put.add(what, bag.energy());
        self.bags.push(bag);
        true
    }

    /// Take out all that flies, and all tracks.
    pub fn clear(&mut self) {
        let push = self.potential();
        self.gone.energy.add(push);
        for f in std::mem::take(&mut self.flyers) {
            self.gone.add(f.what, f.flying().energy());
        }
        for b in std::mem::take(&mut self.bags) {
            self.gone.add(b.what, b.energy());
        }
        self.tracks.clear();
        self.events.clear();
        self.nearest = None;
    }

    fn fly(&mut self, what: &'static Particle, r: V3, p: V3) {
        self.names += 1;
        let track = self.names;
        if self.draws {
            self.tracks.push(Track { id: track, what, points: vec![r], ended: None });
        }
        let luck = |random: &mut Random| -log1p(-random.range(0.0, 1.0));
        let depth = luck(&mut self.random);
        let life = luck(&mut self.random) * mean_life(what);
        let counted = what.id == "photon";
        self.flyers.push(Flyer { what, r, p, track, from: r, counted, depth, life, entered: None });
    }

    // ---- what is there

    pub fn flyers(&self) -> &[Flyer] {
        &self.flyers
    }

    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn events(&self) -> impl DoubleEndedIterator<Item = &Event> {
        self.events.iter()
    }

    pub fn step_size(&self) -> f64 {
        self.step
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    pub fn is_ready(&self, i: usize) -> bool {
        self.atoms[i].ready <= self.steps
    }

    /// Those of the first atoms that are still there, by kind: how many there were,
    /// how many are left, and the chance to decay in a second.
    pub fn originals(&self) -> Vec<(&'static Particle, usize, usize, f64)> {
        let left = |what: &Particle| self.atoms.iter().filter(|a| a.first && a.what.id == what.id).count();
        self.first.iter().map(|&(what, n)| (what, n, left(what), 1.0 / mean_life(what))).collect()
    }

    /// Seconds since the last change by hand.
    pub fn since(&self) -> f64 {
        (self.steps - self.marked) as f64 * self.step
    }

    /// The block at this place, or what fills the chamber.
    fn stuff(&self, r: V3) -> (&'static Stuff, f64) {
        self.slabs.iter().rev().find(|s| s.holds(r)).map_or((self.fill, 1.0), |s| (s.stuff, s.thinner))
    }

    /// How deep light of this energy goes in on a straight way from here to the
    /// edge: e^(−depth) of it gets through.
    pub fn depth(&self, from: V3, way: V3, energy: f64) -> f64 {
        let flat = way / v3(way.x, way.y, 0.0).length();
        // All places where a side is crossed.
        let mut cuts = vec![0.0, self.edge(from, flat)];
        for s in &self.slabs {
            for sign in [-1.0, 1.0] {
                cuts.push((s.at.x + sign * s.half[0] - from.x) / flat.x);
                cuts.push((s.at.y + sign * s.half[1] - from.y) / flat.y);
            }
        }
        let end = cuts[1];
        cuts.retain(|c| (0.0..=end).contains(c));
        cuts.sort_by(f64::total_cmp);
        let part = |w: &[f64]| {
            let (stuff, thinner) = self.stuff(from + flat * (0.5 * (w[0] + w[1])));
            stuff.fade(energy) / thinner * (w[1] - w[0]) * flat.length()
        };
        cuts.windows(2).map(part).sum()
    }

    /// The way to the edge.
    fn edge(&self, r: V3, way: V3) -> f64 {
        let one = |r: f64, w: f64, half: f64| {
            if w == 0.0 { f64::INFINITY } else { ((half * w.signum() - r) / w).max(0.0) }
        };
        one(r.x, way.x, self.half[0]).min(one(r.y, way.y, self.half[1]))
    }

    /// All that is in it now.
    pub fn now(&self) -> Book {
        let mut out = Book::default();
        self.atoms.iter().for_each(|a| out.add(a.what, a.what.mass));
        self.flyers.iter().for_each(|f| out.add(f.what, f.flying().energy()));
        self.bags.iter().for_each(|b| out.add(b.what, b.energy()));
        out.energy.add(self.potential());
        out
    }

    /// Energy, charge, baryon number and lepton numbers that are unaccounted for.
    pub fn off(&self) -> (f64, [i64; 4]) {
        let now = self.now();
        let [a, b, c, d] = [&self.put, &now, &self.gone, &self.kept].map(Book::counts);
        let mut energy = now.energy;
        energy.add(self.gone.energy.get());
        energy.add(self.kept.energy.get());
        energy.add(-self.put.energy.get());
        (energy.get(), [0, 1, 2, 3].map(|i| b[i] + c[i] + d[i] - a[i]))
    }

    // ---- time goes by

    pub fn step(&mut self) {
        self.steps += 1;
        self.decay_atoms();
        self.decay_sources();
        if self.push {
            self.push_apart();
        } else {
            for mut f in std::mem::take(&mut self.flyers) {
                if self.go(&mut f, self.step) {
                    self.flyers.push(f);
                } else {
                    self.end_track(f.track);
                }
            }
        }
        self.step_bags();
        let (now, fade) = (self.steps, self.fade);
        self.tracks.retain(|t| t.ended.is_none_or(|e| now - e < fade));
        while self.events.len() > 1 && self.events.front().is_some_and(|e| now - e.step > fade) {
            self.events.pop_front();
        }
    }

    fn end_track(&mut self, id: u64) {
        let now = self.steps;
        if let Some(t) = self.tracks.iter_mut().find(|t| t.id == id) {
            t.ended = Some(now);
        }
    }

    fn decay_atoms(&mut self) {
        if self.calm {
            return;
        }
        // From the last on, since some may leave.
        for i in (0..self.atoms.len()).rev() {
            let a = self.atoms[i];
            if a.rate == 0.0 {
                continue;
            }
            // Exact for a constant chance, however long the step.
            let fair = -expm1(-a.rate * self.step);
            let age = (self.steps - a.born) as f64 * self.step;
            let old = age * a.rate > std::f64::consts::LN_2;
            let chance = fair;
            #[cfg(feature = "sabotage")]
            let chance = match self.sabotage {
                Some(Sabotage::Memory) if old => 1.5 * chance,
                Some(Sabotage::Hasty) => 1.1 * chance,
                _ => chance,
            };
            let goes = self.random.range(0.0, 1.0) < chance;
            self.by_age[usize::from(old)].add(goes, fair);
            if goes {
                self.decay_atom(i);
            }
        }
    }

    /// Let atom `i` decay now.
    pub fn decay_atom(&mut self, i: usize) {
        if let Some(reaction) = self.pick_way(self.atoms[i].what) {
            self.change_atom(i, reaction);
        }
    }

    /// Let this happen to atom `i` now. False if it cannot.
    pub fn change_atom(&mut self, i: usize, reaction: Reaction) -> bool {
        let a = self.atoms[i];
        // An electron of its own that it may need.
        for e in reaction.before.iter().filter(|e| e.id == "electron") {
            self.put.add(e, e.mass);
        }
        let came: Vec<Flying> = reaction.before.iter().map(|&what| Flying { what, p: V3::ZERO }).collect();
        let Some(out) = self.happen(reaction, a.r, came) else { return false };
        if self.loose {
            self.atoms.remove(i);
            out.iter().for_each(|f| self.fly(f.what, a.r, f.p));
            return true;
        }
        // The nucleus that is left stays, and its kick goes into what is around it.
        self.keep_kick(&out[0]);
        self.atoms[i] = self.atom(out[0].what, a.r);
        for f in &out[1..] {
            self.fly(f.what, a.r, f.p);
        }
        if self.fed {
            let old = self.atoms[i].what;
            self.kept.add(old, old.mass);
            self.put.add(a.what, a.what.mass);
            self.atoms[i] = Atom { first: a.first, ..self.atom(a.what, a.r) };
        }
        true
    }

    fn keep_kick(&mut self, f: &Flying) {
        self.kept.energy.add(f.kinetic());
        self.heat.add(f.kinetic());
    }

    fn pick_way(&mut self, what: &'static Particle) -> Option<Reaction> {
        let mut luck = self.random.range(0.0, 1.0);
        let mut all = ways(what);
        let i = all.iter().position(|(share, _)| {
            luck -= share;
            luck < 0.0
        });
        let i = i.unwrap_or(all.len().checked_sub(1)?);
        Some(all.swap_remove(i).1)
    }

    /// Pieces for these that came. Their momenta lie in the picture if they can.
    fn happen(&mut self, reaction: Reaction, r: V3, came: Vec<Flying>) -> Option<Vec<Flying>> {
        let (p, e) = total(&came);
        let mut out = reaction.happen_with(p, e, &mut self.random)?;
        lay_flat(&mut out, &mut self.random);
        self.note(reaction, r, came, out.clone());
        Some(out)
    }

    fn note(&mut self, reaction: Reaction, r: V3, came: Vec<Flying>, out: Vec<Flying>) {
        self.happened += 1;
        self.q.add(reaction.q());
        out.iter().for_each(|f| self.freed.add(f.kinetic()));
        came.iter().for_each(|f| self.freed.add(-f.kinetic()));
        self.events.push_back(Event { reaction, r, step: self.steps, came, out });
        if self.events.len() > 64 {
            self.events.pop_front();
        }
    }

    fn decay_sources(&mut self) {
        for i in 0..self.sources.len() {
            let s = self.sources[i];
            let chance = (s.often * self.step).min(1.0);
            let goes = self.random.range(0.0, 1.0) < chance;
            self.lumps.add(goes, chance);
            if !goes {
                continue;
            }
            let Some(reaction) = self.pick_way(s.what) else { continue };
            reaction.before.iter().for_each(|e| self.put.add(e, e.mass));
            let came = reaction.before.iter().map(|&what| Flying { what, p: V3::ZERO }).collect();
            let Some(mut out) = self.happen(reaction, s.r, came) else { continue };
            // All ways round are as likely. Show one that gets out of the holder.
            let is = atan2(out[1].p.y, out[1].p.x);
            let round = self.random.range(-s.spread, s.spread) - is;
            out.iter_mut().for_each(|f| f.p = turn(f.p, round));
            // What is left stays in the lump.
            self.kept.add(out[0].what, out[0].energy());
            self.heat.add(out[0].kinetic());
            out[1..].iter().for_each(|f| self.fly(f.what, s.r, f.p));
        }
    }

    /// Nothing happens until the next atom decays, and then it does. Gives the
    /// seconds that went by.
    pub fn wait(&mut self) -> Option<f64> {
        let rates: f64 = self.atoms.iter().map(|a| a.rate).sum();
        if rates == 0.0 {
            return None;
        }
        let long = -log1p(-self.random.range(0.0, 1.0));
        let mut luck = self.random.range(0.0, rates);
        let i = self.atoms.iter().position(|a| {
            luck -= a.rate;
            luck < 0.0
        });
        self.decay_atom(i.or_else(|| self.atoms.iter().rposition(|a| a.rate > 0.0))?);
        self.waits.0 += 1;
        self.waits.1.add(long);
        self.calendar += long / rates;
        Some(long / rates)
    }

    // ---- flying

    /// Move on for so long. False if it is no longer there.
    fn go(&mut self, f: &mut Flyer, time: f64) -> bool {
        let mut left = time;
        for _ in 0..20_000 {
            if left <= 0.0 {
                return true;
            }
            let (stuff, thinner) = self.stuff(f.r);
            let kinetic = f.flying().kinetic();
            let v = UNITS.velocity(f.p, f.what.mass);
            let speed = v.length() * NATURE.c;
            if stuff.slows && f.what.id == "neutron" && speed > 1.01 * SLOW {
                self.slow_down(f, kinetic);
                continue;
            }
            let way = f.p.normalize();
            // The next thing that changes: the end of the time, a side of a block,
            // the edge, or a share of its energy.
            let flat = v3(way.x, way.y, 0.0).length().max(1e-9);
            let mut far = (left * speed).min(self.next_side(f.r, way));
            let edge = self.edge(f.r, way);
            let loss = if f.what.charge != 0 && stuff.density > 0.0 {
                let Some(loss) = stuff.loss(f.what, kinetic) else {
                    self.finish_path(f, kinetic);
                    return self.stop(f, kinetic);
                };
                #[cfg(feature = "sabotage")]
                let loss = if self.has(Sabotage::Smooth) { 0.7 * loss } else { loss };
                far = far.min(0.03 * kinetic * thinner / loss);
                loss / thinner
            } else {
                0.0
            };
            // Full circles in a field are cut in arcs.
            let curl = -299.792_458 * f64::from(f.what.charge) * self.field / f.p.length();
            far = far.min(0.12 / curl.abs());
            let taken = match f.what.id {
                "photon" => stuff.fade(kinetic) / thinner,
                "neutron" => stuff.swallow(speed) / thinner,
                _ => 0.0,
            };
            #[cfg(feature = "sabotage")]
            let taken = if self.has(Sabotage::Thin) { 0.7 * taken } else { taken };
            let own = UNITS.clock_rate(f.p, f.what.mass);
            let ends = [f.depth / taken, if own > 0.0 { f.life / own * speed } else { f64::INFINITY }, edge];
            let first = ends.iter().copied().fold(far, f64::min);
            // An arc is as long as `first`, and the straight line below it shorter.
            let angle = curl * first;
            let chord = if angle.abs() < 1e-6 { 1.0 } else { sin(0.5 * angle) / (0.5 * angle) };
            let next = f.r + turn(way, 0.5 * angle) * (first * chord);
            if let Some(gone) = self.meet(f, next) {
                return !gone;
            }
            self.count(f, next);
            f.r = next;
            f.p = turn(f.p, angle);
            self.draw(f, angle != 0.0 || loss > 0.0);
            f.depth -= taken * first;
            f.life -= own * first / speed;
            left -= first / speed;
            if loss > 0.0 {
                self.brake(f, stuff, kinetic, loss, first, thinner);
            }
            if first == ends[2] && edge <= far {
                self.finish_path(f, f.flying().kinetic());
                self.finish_light(f, false);
                self.gone.add(f.what, f.flying().energy());
                return false;
            }
            if first == ends[0] && taken > 0.0 {
                self.finish_light(f, true);
                self.kept.add(f.what, f.flying().energy());
                self.heat.add(kinetic);
                return false;
            }
            if first == ends[1] {
                self.decay_flyer(f);
                return false;
            }
            // Just over a side, so that the next stretch is in the next block.
            if flat > 0.0 && far < left * speed {
                f.r += way * (1e-9 * self.half[0]);
            }
        }
        true
    }

    /// The way to the next side of a block.
    fn next_side(&self, r: V3, way: V3) -> f64 {
        let mut best = f64::INFINITY;
        for s in &self.slabs {
            for sign in [-1.0, 1.0] {
                for (at, w, r) in
                    [(s.at.x + sign * s.half[0], way.x, r.x), (s.at.y + sign * s.half[1], way.y, r.y)]
                {
                    let far = (at - r) / w;
                    if far > 1e-12 * self.half[0] && far < best {
                        best = far;
                    }
                }
            }
        }
        best
    }

    /// Water is full of protons that weigh as much as a neutron. After a few hits
    /// it is as slow as they are, and has forgotten where it came from.
    fn slow_down(&mut self, f: &mut Flyer, kinetic: f64) {
        let b = SLOW / NATURE.c;
        let angle = self.random.range(0.0, TAU);
        f.p = v3(cos(angle), sin(angle), 0.0) * (f.what.mass * b / (1.0 - b * b).sqrt());
        let lost = kinetic - f.flying().kinetic();
        self.kept.energy.add(lost);
        self.heat.add(lost);
    }

    /// Lose energy to electrons, and turn a little at the nuclei.
    fn brake(
        &mut self,
        f: &mut Flyer,
        stuff: &'static Stuff,
        kinetic: f64,
        loss: f64,
        far: f64,
        thinner: f64,
    ) {
        // Once more at the middle, for an error of third order.
        let half = kinetic - 0.5 * loss * far;
        let slope = stuff.loss(f.what, half).map_or(loss, |l| {
            #[cfg(feature = "sabotage")]
            let l = if self.has(Sabotage::Smooth) { 0.7 * l } else { l };
            l / thinner
        });
        let after = (kinetic - slope * far).max(0.0);
        #[cfg(feature = "sabotage")]
        let forget = self.has(Sabotage::Forgetful);
        #[cfg(not(feature = "sabotage"))]
        let forget = false;
        if !forget {
            self.kept.energy.add(slope * far);
        }
        self.heat.add(slope * far);
        let m = f.what.mass;
        let old = f.p;
        f.p = old.normalize() * (after * (after + 2.0 * m)).sqrt();
        match &mut f.entered {
            Some((s, _, length)) if std::ptr::eq(*s, stuff) => *length += far / thinner,
            _ => {
                self.finish_path(f, kinetic);
                f.entered = Some((stuff, kinetic, far / thinner));
            }
        }
        let pushed = old.length_squared() / UNITS.energy(old, m);
        let spread = (stuff.bend(f.what.charge, pushed) * far / thinner).sqrt();
        // Box and Muller: two even numbers make one on a bell curve.
        let [a, b] = [0, 1].map(|_| self.random.range(0.0, 1.0));
        f.p = turn(f.p, spread * (-2.0 * ln(1.0 - a)).sqrt() * cos(TAU * b));
    }

    fn finish_path(&mut self, f: &mut Flyer, now: f64) {
        if let Some((stuff, before, length)) = f.entered.take() {
            self.path = Some(Path { what: f.what, stuff, energy: [before, now], length });
        }
    }

    fn finish_light(&mut self, f: &Flyer, taken: bool) {
        if f.counted && f.what.id == "photon" {
            let deep = self.depth(f.from, f.p, f.flying().energy());
            self.light.add(taken, -expm1(-deep));
        }
    }

    /// It has come to rest in matter. A positron finds an electron, and both turn
    /// into light.
    fn stop(&mut self, f: &mut Flyer, kinetic: f64) -> bool {
        self.kept.energy.add(kinetic);
        self.heat.add(kinetic);
        if f.what.id != "positron" {
            self.kept.add(f.what, f.what.mass);
            return false;
        }
        let electron = find("electron").expect("listed");
        self.put.add(electron, electron.mass);
        let reaction = Reaction::of(&["positron", "electron"], &["photon", "photon"]);
        let came = reaction.before.iter().map(|&what| Flying { what, p: V3::ZERO }).collect();
        for g in self.happen(reaction, f.r, came).expect("it gives energy") {
            self.fly(g.what, f.r, g.p);
        }
        false
    }

    fn decay_flyer(&mut self, f: &Flyer) {
        let reaction = self.pick_way(f.what);
        let out =
            reaction.filter(|r| r.before.len() == 1).and_then(|r| self.happen(r, f.r, vec![f.flying()]));
        match out {
            Some(out) => out.iter().for_each(|g| self.fly(g.what, f.r, g.p)),
            // It would need an electron, and there is none out here.
            None => self.fly(f.what, f.r, f.p),
        }
    }

    /// Does it meet an atom on this stretch? `Some(true)` if it is used up.
    fn meet(&mut self, f: &mut Flyer, next: V3) -> Option<bool> {
        let k = self.rules.iter().position(|r| r.before.len() > 1 && r.before[0].id == f.what.id)?;
        let way = next - f.r;
        let size = way.length_squared().max(1e-300);
        let target = self.rules[k].before[1];
        let near = |a: &Atom| {
            let to = a.r - f.r;
            let along = (to.dot(way) / size).clamp(0.0, 1.0);
            (along > 0.0 && (to - way * along).length_squared() < self.reach * self.reach).then_some(along)
        };
        let hit = (0..self.atoms.len())
            .filter_map(|i| Some((near(&self.atoms[i])?, i)))
            .filter(|&(_, i)| self.atoms[i].what.id == target.id && self.is_ready(i))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (along, i) = hit?;
        f.r += way * along;
        self.draw(f, false);
        let a = self.atoms[i];
        let came = vec![f.flying(), Flying { what: a.what, p: V3::ZERO }];
        let Some(out) = self.happen(self.rules[k].clone(), a.r, came) else {
            // Too slow for it. They pass each other.
            f.r = next;
            return Some(false);
        };
        if let Some(rest) = self.rest {
            // A fresh one comes in its place, after a while.
            self.put.add(a.what, a.what.mass);
            self.atoms[i] = Atom { ready: self.steps + rest, ..self.atom(a.what, a.r) };
        } else {
            self.atoms.remove(i);
        }
        let around = self.stuff(a.r).0;
        for g in out {
            if g.what.baryon > 4 && around.density > 0.0 {
                // Heavy pieces get less than a hair's breadth.
                self.kept.add(g.what, g.energy());
                self.heat.add(g.kinetic());
            } else {
                self.fly(g.what, a.r, g.p);
            }
        }
        Some(true)
    }

    fn count(&mut self, f: &Flyer, next: V3) {
        let Some(c) = &mut self.counter else { return };
        // Neutrinos go through it, as through everything.
        if f.what.charge == 0 && f.what.lepton != [0, 0] {
            return;
        }
        let block = Slab { stuff: &VACUUM, at: c.at, half: c.half, thinner: 1.0 };
        // Long stretches may go right through it.
        let parts = 16;
        let inside = |k: i32| block.holds(f.r + (next - f.r) * (f64::from(k) / f64::from(parts)));
        if !inside(0) && (1..=parts).any(inside) {
            c.counts[kind(f.what)] += 1;
            c.latest = Some(self.steps);
        }
    }

    fn draw(&mut self, f: &Flyer, bent: bool) {
        let short = 0.004 * self.half[0];
        let Some(t) = self.tracks.iter_mut().rev().find(|t| t.id == f.track) else { return };
        let n = t.points.len();
        // On a straight way the last point moves on. On a bent one, points are
        // set some way apart.
        if n > 1 && (!bent || (t.points[n - 1] - t.points[n - 2]).length() < short) {
            t.points[n - 1] = f.r;
        } else if n < 3000 {
            t.points.push(f.r);
        }
    }

    // ---- nuclei that push each other away

    fn potential(&self) -> f64 {
        if !self.push {
            return 0.0;
        }
        let mut sum = 0.0;
        for (i, a) in self.flyers.iter().enumerate() {
            for b in &self.flyers[..i] {
                sum += hill::height(a.what, b.what, (a.r - b.r).length());
            }
        }
        sum
    }

    fn potential_with(&self, what: &Particle, r: V3) -> f64 {
        let one = |b: &Flyer| hill::height(what, b.what, (r - b.r).length());
        if self.push { self.flyers.iter().map(one).sum() } else { 0.0 }
    }

    fn push_apart(&mut self) {
        let forces = |all: &[Flyer]| -> Vec<V3> {
            let one = |(i, a): (usize, &Flyer)| {
                let others = all.iter().enumerate().filter(|&(k, _)| k != i);
                let push = |(_, b): (usize, &Flyer)| {
                    let d = a.r - b.r;
                    let push = hill::height(a.what, b.what, d.length());
                    if push == 0.0 { V3::ZERO } else { d * (push / d.length_squared()) }
                };
                others.map(push).fold(V3::ZERO, |sum, f| sum + f)
            };
            all.iter().enumerate().map(one).collect()
        };
        let light = self.step * NATURE.c;
        let mut all = std::mem::take(&mut self.flyers);
        const PARTS: usize = 8;
        let small = light / PARTS as f64;
        let mut push = forces(&all);
        for _ in 0..PARTS {
            all.iter_mut().zip(&push).for_each(|(f, &a)| f.p += a * (0.5 * small));
            all.iter_mut().for_each(|f| f.r += UNITS.velocity(f.p, f.what.mass) * small);
            push = forces(&all);
            all.iter_mut().zip(&push).for_each(|(f, &a)| f.p += a * (0.5 * small));
        }
        self.flyers = all;
        for f in self.flyers.clone() {
            self.draw(&f, true);
        }
        self.try_to_touch();
        // Out over the edge, with what the others gave it.
        while let Some(i) = self.flyers.iter().position(|f| self.edge(f.r, f.p) == 0.0) {
            let f = self.flyers.remove(i);
            let push = self.potential_with(f.what, f.r);
            self.gone.add(f.what, f.flying().energy() + push);
            self.end_track(f.track);
        }
    }

    /// At the moment when two are nearest, they get through what is left of the
    /// hill, or they do not.
    fn try_to_touch(&mut self) {
        let Some(k) = self.rules.iter().position(|r| r.before.len() == 2) else { return };
        let find = |what: &Particle| self.flyers.iter().position(|f| f.what.id == what.id);
        let pair = self.rules[k].before.iter().map(|w| find(w)).collect::<Option<Vec<_>>>();
        let Some(&[i, j]) = pair.as_deref() else { return };
        let (a, b) = (self.flyers[i], self.flyers[j]);
        let apart = a.r - b.r;
        let v = UNITS.velocity(a.p, a.what.mass) - UNITS.velocity(b.p, b.what.mass);
        let nearing = apart.dot(v) < 0.0;
        let turned = self.nearing && !nearing;
        self.nearing = nearing;
        if !turned {
            return;
        }
        let near = apart.length();
        self.nearest = Some(near);
        let spin = apart.cross(v).length() * hill::reduced(a.what, b.what);
        let fair = hill::through(a.what, b.what, near, spin);
        let chance = fair;
        #[cfg(feature = "sabotage")]
        let chance = if self.has(Sabotage::Low) { 1.5 * chance } else { chance };
        let goes = self.random.range(0.0, 1.0) < chance;
        self.hills.add(goes, fair);
        if !goes {
            return;
        }
        let came = [a.flying(), b.flying()];
        let (p, e) = total(&came);
        // What the hill took from their motion comes back.
        let e = e + hill::height(a.what, b.what, near);
        let reaction = self.rules[k].clone();
        let Some(mut out) = reaction.happen_with(p, e, &mut self.random) else { return };
        lay_flat(&mut out, &mut self.random);
        // They came with more speed than they have on top of the hill.
        let far = crate::reaction::from_far(came, p, e);
        self.flyers.retain(|f| f.track != a.track && f.track != b.track);
        self.end_track(a.track);
        self.end_track(b.track);
        let r = (a.r * a.what.mass + b.r * b.what.mass) / (a.what.mass + b.what.mass);
        out.iter().for_each(|f| self.fly(f.what, r, f.p));
        self.note(reaction, r, far, out);
    }

    /// Many more tries with two that come at each other head on, each with this
    /// energy as seen by their middle. Only the chance is asked.
    pub fn many(&mut self, energy: f64, times: u64) -> u64 {
        let Some(r) = self.rules.first() else { return 0 };
        let (a, b) = (r.before[0], r.before[1]);
        let near = hill::height(a, b, 1.0) / energy;
        let fair = hill::through(a, b, near, 0.0);
        let chance = fair;
        #[cfg(feature = "sabotage")]
        let chance = if self.has(Sabotage::Low) { 1.5 * chance } else { chance };
        let before = self.hills.came;
        for _ in 0..times {
            let goes = self.random.range(0.0, 1.0) < chance;
            self.hills.add(goes, fair);
        }
        self.hills.came - before
    }

    // ---- quarks

    fn step_bags(&mut self) {
        let light = self.step * NATURE.c;
        for b in &mut self.bags {
            b.step(light);
        }
        let mut i = 0;
        while i < self.bags.len() {
            let b = &self.bags[i];
            if self.edge(b.at, b.p) == 0.0 {
                let b = self.bags.remove(i);
                self.gone.add(b.what, b.energy());
                continue;
            }
            // Only the strong force is quick enough to be seen at work here.
            let rate = 1.0 / mean_life(b.what);
            if rate > 1e20 && b.held.is_none() {
                let chance = -expm1(-rate * self.step);
                if self.random.range(0.0, 1.0) < chance {
                    let reaction = self.pick_way(b.what);
                    self.change_bag(i, reaction.expect("it is not stable"));
                    continue;
                }
            }
            i += 1;
        }
    }

    /// A bag becomes other things.
    fn change_bag(&mut self, i: usize, reaction: Reaction) {
        let b = self.bags.remove(i);
        let Some(out) = self.happen(reaction, b.at, vec![Flying { what: b.what, p: b.p }]) else { return };
        self.launch(&out, b.at);
    }

    fn launch(&mut self, out: &[Flying], at: V3) {
        for f in out {
            if contents(f.what).is_some() {
                let away = f.p.normalize_or(V3::ZERO) * 3e-16;
                let bag = Bag::new(f.what, at + away, f.p, self.steps, &mut self.random);
                self.bags.extend(bag);
            } else {
                self.fly(f.what, at, f.p);
            }
        }
    }

    /// A hand takes hold of a quark.
    pub fn hold(&mut self, bag: usize, quark: usize) {
        let b = &mut self.bags[bag];
        let before = b.energy();
        b.p = V3::ZERO;
        let stopped = b.energy() - before;
        let work = stopped + b.hold(quark);
        self.put.energy.add(work);
    }

    /// It pulls it to this place. True if the string snaps: then a new pair ties up
    /// the ends, and the hand has a particle of its own.
    pub fn pull(&mut self, bag: usize, to: V3) -> bool {
        let b = &mut self.bags[bag];
        let mut to = to - b.at;
        to = to.normalize_or(V3::X) * to.length().min(1.0001 * SNAP);
        let work = b.pull(to);
        self.put.energy.add(work);
        if b.length() < SNAP {
            return false;
        }
        // The strange one is heavier, and appears about a third as often.
        let new = match self.random.range(0.0, 2.3) {
            x if x < 1.0 => Flavour::Up,
            x if x < 2.0 => Flavour::Down,
            _ => Flavour::Strange,
        };
        let b = self.bags[bag].clone();
        let two = [new, Flavour::Up].into_iter().filter_map(|f| b.torn(f));
        let enough = |t: &[&'static Particle; 2]| t[0].mass + t[1].mass < b.energy();
        let Some(two) = two.into_iter().find(enough) else { return false };
        let out = fly_apart(&two, V3::ZERO, b.energy(), &mut self.random).expect("enough energy");
        self.bags.remove(bag);
        let way = to.normalize();
        for (f, side) in out.iter().zip([-1.0, 1.0]) {
            let at = b.at + if side > 0.0 { to * 0.8 } else { V3::ZERO };
            let p = way * (side * f.p.length());
            self.bags.extend(Bag::new(f.what, at, p, self.steps, &mut self.random));
        }
        true
    }

    /// The hand leads the quark back to where it took it, and lets go.
    pub fn let_go(&mut self) {
        let work: f64 = self.bags.iter_mut().map(Bag::let_go).sum();
        self.put.energy.add(work);
    }

    /// Turn a quark into its other kind, as in beta decay, if nature lets it.
    pub fn turn_quark(&mut self, bag: usize, quark: usize) -> Result<(), Vec<Wrong>> {
        let b = &self.bags[bag];
        let mut kinds: Vec<_> = b.quarks.iter().map(|q| q.quark).collect();
        kinds[quark] = kinds[quark].turned();
        let Some(new) = crate::quarks::made_of(&kinds) else { return Err(vec![]) };
        let light =
            if new.charge > b.what.charge { ["electron", "antineutrino"] } else { ["positron", "neutrino"] };
        let after = [Some(new), find(light[0]), find(light[1])].into_iter().flatten().collect();
        let reaction = Reaction { before: vec![b.what], after };
        let wrong = reaction.wrong();
        if wrong.is_empty() {
            self.change_bag(bag, reaction);
            Ok(())
        } else {
            Err(wrong)
        }
    }
}

/// Slow neutrons in water with pins of uranium-235, `size` across and up, set a
/// certain way apart. Each hit splits a nucleus. Splits are far more likely here
/// than in real fuel, which has room for many more misses.
pub fn reactor(size: [usize; 2], apart: f64, step: f64, seed: u64) -> Chamber {
    let half = size.map(|n| 0.5 * n as f64 * apart);
    let mut c = Chamber::new(half, step, seed);
    c.fill = &WATER;
    c.reach = 0.12 * apart;
    c.rest = Some(60);
    c.draws = false;
    c.fade = 40;
    let heavy = find("uranium-235").expect("listed");
    let split = ["barium-141", "krypton-92", "neutron", "neutron", "neutron"];
    c.rules.push(Reaction::of(&["neutron", "uranium-235"], &split));
    c.calm = true;
    for i in 0..size[0] * size[1] {
        let [x, y] = [i % size[0], i / size[0]];
        let r = v3((x as f64 + 0.5) * apart - half[0], (y as f64 + 0.5) * apart - half[1], 0.0);
        c.add_atom(heavy, r);
    }
    c.mark();
    c
}
