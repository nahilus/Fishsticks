//! From a scene to the script that makes it. Saved files and links are these
//! scripts, so a scene that is read back continues with the same bits.

use crate::Scene;
use crate::command::{Console, read_script};
use crate::command_build::{METHODS, show_grip, show_shape, show_surface};
use crate::command_look::{decor_line, look_line};
use crate::command_source::{CONSTANTS, show, show_list, show_name, show_observer, show_text};
use fs_bodies::{Drag, Force, Solid, World};
use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE};
use fs_core::{Id, Spacetime, V3, v3};
use std::collections::BTreeSet;

/// Write a scene as commands, with its world exactly as it is now. The result
/// has been read back and compared. It fails only if two things share a name
/// or a text holds a double quote, which no command can create.
pub fn write_script(scene: &Scene) -> Result<String, String> {
    let w = &scene.world;
    check_names(scene)?;
    let mut out = Writer { text: String::new(), scene: scene.clone(), console: Console::default() };
    out.heading(scene)?;
    out.things(w)?;
    for f in w.forces() {
        out.line(show_force(w, f))?;
    }
    for d in &scene.decor {
        out.line(decor_line(w, d))?;
    }
    out.look(scene)?;
    out.state(w)?;
    let same = read_script(&out.text).is_ok_and(|s| s.world.digest() == w.digest());
    if same {
        Ok(out.text)
    } else {
        Err("This scene holds something that commands cannot express yet.".into())
    }
}

fn check_names(scene: &Scene) -> Result<(), String> {
    let w = &scene.world;
    let mut seen = BTreeSet::new();
    for id in w.anchors() {
        let name = w.name(id);
        if name.trim().is_empty() || name.contains(|c: char| c == '"' || c.is_control()) {
            return Err(format!("The name {name:?} cannot be written in a file. Rename it first."));
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(format!("Two things are called {name}. Rename one first."));
        }
    }
    for text in [&scene.title, &scene.about].into_iter().chain(scene.looks.iter().map(|l| &l.name)) {
        if text.contains(|c: char| c == '"' || c.is_control()) {
            return Err(
                "The title, the description and the names of views cannot hold double quotes or line breaks."
                    .into(),
            );
        }
    }
    Ok(())
}

/// Writes commands and carries each out, to see what is still missing.
struct Writer {
    text: String,
    scene: Scene,
    console: Console,
}

impl Writer {
    fn line(&mut self, command: String) -> Result<(), String> {
        let done = self.console.execute(&mut self.scene, &command);
        done.map_err(|e| format!("This scene cannot be written: {} ({command})", e.message))?;
        self.text += &command;
        self.text.push('\n');
        Ok(())
    }

    fn heading(&mut self, scene: &Scene) -> Result<(), String> {
        let w = &scene.world;
        let kind = match w.spacetime() {
            Spacetime::Galilean => "galilean".into(),
            Spacetime::Minkowski { c } => format!("minkowski -c {}", show(c, "m/s")),
        };
        let step = show(w.step_size(), "s");
        self.line(format!("scene \"{}\" {kind} -step {step}", scene.title))?;
        if let Some(topic) = scene.topic {
            self.line(format!("topic {}", topic.word()))?;
        }
        if !scene.about.is_empty() {
            self.line(format!("about \"{}\"", scene.about))?;
        }
        for (name, unit, place) in CONSTANTS {
            let (here, usual) = (*place(&mut w.constants().clone()), *place(&mut NATURE.clone()));
            if here != usual && !(name == "c" && w.spacetime() != Spacetime::Galilean) {
                self.line(format!("constant {name} = {}", show(here, unit)))?;
            }
        }
        let method = METHODS.iter().find(|m| m.1 == w.method()).expect("every method has a name").0;
        if method != METHODS[0].0 {
            self.line(format!("method {method}"))?;
        }
        if w.name(World::START) != "Start" {
            self.line(format!("rename Start to {}", show_name(w, World::START)))?;
        }
        Ok(())
    }

    /// Everything in the order it was made, since that order gives the ids.
    fn things(&mut self, w: &World) -> Result<(), String> {
        let there: BTreeSet<Id> = w.anchors().collect();
        let places = w.places() as u32;
        let mut n = 1;
        while n < places {
            let id = Id(n);
            n += 1;
            if !there.contains(&id) {
                self.line("create nothing".into())?;
            } else if is_earth(w, id) && there.contains(&Id(n)) && is_ground(w, id, Id(n)) {
                self.line("create earth".into())?;
                n += 1;
            } else {
                self.line(create(w, id))?;
            }
        }
        // An anchor may have been made later than what is now stored from it.
        for &id in &there {
            if let Some(parent) = w.parent(id)
                && self.scene.world.parent(id) != Some(parent)
            {
                self.line(format!("anchor {} to {}", show_name(w, id), show_name(w, parent)))?;
            }
        }
        Ok(())
    }

    fn look(&mut self, scene: &Scene) -> Result<(), String> {
        let w = &scene.world;
        let there: BTreeSet<Id> = w.anchors().collect();
        let list = |ids: &[Id]| {
            let ids: Vec<Id> = ids.iter().copied().filter(|id| there.contains(id)).collect();
            (!ids.is_empty()).then(|| show_list(w, &ids))
        };
        let (centre, height) = (show(scene.centre, "m"), show(scene.height, "m"));
        self.line(format!("view {} -centre {centre} -height {height}", show_observer(w, &scene.view)))?;
        if let Some(ids) = list(&scene.observers) {
            self.line(format!("observers {ids}"))?;
        }
        if let Some(ids) = list(&scene.traced) {
            self.line(format!("trace {ids}"))?;
        }
        self.line(format!("system {}", list(scene.system.ids()).unwrap_or("nothing".into())))?;
        self.line(format!("speed {}", show(scene.speed, "")))?;
        if scene.lead != 0.0 {
            self.line(format!("lead {}", show(scene.lead, "s")))?;
        }
        for l in &scene.looks {
            self.line(look_line(w, l))?;
        }
        // Only what is drawn, since the app keeps the rest.
        let keys: Vec<&str> = scene.arrows.iter().map(|a| a.0.as_str()).collect();
        let mut vectors = scene.vectors.needed(&keys);
        vectors.forget_missing(w);
        for v in vectors.in_order() {
            self.line(format!("vector {}", v.definition(w)))?;
        }
        for (key, id) in scene.arrows.iter().filter(|a| there.contains(&a.1)) {
            if let Some(v) = vectors.at(key).and_then(|i| vectors.iter().nth(i)) {
                self.line(format!("arrow {} {}", show_name(w, *id), v.label(w)))?;
            }
        }
        Ok(())
    }

    /// Where rounding or time has moved the world from what the commands above
    /// make, write the stored values themselves.
    fn state(&mut self, w: &World) -> Result<(), String> {
        for id in w.anchors() {
            let (here, made) = (w.exact(id), self.scene.world.exact(id));
            let mut text = format!("state {}", show_name(w, id));
            let start = text.len();
            for (name, unit, a, b) in [
                ("offset", "m", here.offset, made.offset),
                ("v", "m/s", here.velocity, made.velocity),
                ("p", "kg m/s", here.momentum, made.momentum),
            ] {
                if a.to_array().map(f64::to_bits) != b.to_array().map(f64::to_bits) {
                    text += &format!(" -{name} {}", show(a, unit));
                }
            }
            for (name, unit, a, b) in [
                ("spin", "kg m^2/s", here.spin, made.spin),
                ("angle", "rad", here.angle, made.angle),
                ("heat", "J", here.heat, made.heat),
                ("clock", "s", here.proper, made.proper),
            ] {
                if a.to_bits() != b.to_bits() {
                    text += &format!(" -{name} {}", show(a, unit));
                }
            }
            if text.len() > start {
                self.line(text)?;
            }
        }
        for g in w.exact_grips() {
            self.line(show_grip(w, &g.parts()))?;
        }
        if w.step_number() > 0 {
            self.line(format!("state steps {}", w.step_number()))?;
        }
        Ok(())
    }
}

fn is_earth(w: &World, id: Id) -> bool {
    w.name(id) == "Earth"
        && w.is_body(id)
        && w.mass(id) == EARTH_MASS
        && *w.solid(id) == Solid::Sphere { radius: EARTH_RADIUS }
        && w.charge(id) == 0.0
}

fn is_ground(w: &World, earth: Id, id: Id) -> bool {
    w.name(id) == "Ground" && w.owner(id) == Some(earth) && w.exact(id).offset == v3(0.0, EARTH_RADIUS, 0.0)
}

fn create(w: &World, id: Id) -> String {
    let name = show_text(w.name(id));
    let exact = w.exact(id);
    let parent = w.parent(id).unwrap_or(World::START);
    if !w.is_body(id) && w.owner(id).is_some() {
        return format!("create point {name} on {} at {}", show_name(w, parent), show(exact.offset, "m"));
    }
    let anchor = if parent < id { parent } else { World::START };
    let by = show_name(w, anchor);
    let at = show(flat(w.position(id).by(anchor).value), "m");
    let motion = show(flat(w.velocity(id).by(anchor).value), "m/s");
    if !w.is_body(id) {
        return format!("create observer {name} at {at} @ {by} -v {motion} @ {by}");
    }
    let solid = w.solid(id);
    let kind = match solid {
        Solid::Point => "particle",
        Solid::Sphere { .. } => "ball",
        Solid::Disk { .. } => "disk",
        Solid::Hoop { .. } => "hoop",
        Solid::Plate { .. } => "plate",
    };
    let mass = w.mass(id);
    let moving = if mass > 0.0 {
        format!("-v {motion}")
    } else {
        format!("-p {}", show(flat(w.momentum(id).by(anchor).value), "kg m/s"))
    };
    let mut text = format!("create {kind} {name} at {at} @ {by} {moving} @ {by} -m {}", show(mass, "kg"));
    text += &show_shape(solid);
    let omega = w.angular_velocity(id).by(World::START).value;
    for (name, unit, x) in
        [("q", "C", w.charge(id)), ("angle", "rad", exact.angle), ("omega", "rad/s", omega)]
    {
        if x.to_bits() != 0 {
            text += &format!(" -{name} {}", show(x, unit));
        }
    }
    text
}

/// Without the sign of a zero, which the state lines keep where it matters.
fn flat(v: V3) -> V3 {
    v + V3::ZERO
}

fn show_force(w: &World, force: &Force) -> String {
    let name = |id: Id| show_name(w, id);
    match force {
        Force::Gravity => "gravity".into(),
        Force::UniformGravity { source, g } => {
            format!("gravity uniform {} from {}", show(*g, "m/s^2"), name(*source))
        }
        Force::Spring { a, b, k, rest } => {
            format!("spring {} to {} -k {} -rest {}", name(*a), name(*b), show(*k, "N/m"), show(*rest, "m"))
        }
        Force::Drag { on, medium, law } => {
            let how = match law {
                Drag::Linear { b } => format!("-b {}", show(*b, "kg/s")),
                Drag::Quadratic { k } => format!("-k {}", show(*k, "kg/m")),
            };
            format!("drag on {} in {} {how}", name(*on), name(medium.anchor))
        }
        Force::Rod { a, b, length } => {
            format!("rod {} to {} -length {}", name(*a), name(*b), show(*length, "m"))
        }
        Force::Pivot { a, b } => format!("pivot {} to {}", name(*a), name(*b)),
        Force::Field { anchor, e, b } => {
            format!("field @ {} -E {} -B {}", name(*anchor), show(*e, "V/m"), show(*b, "T"))
        }
        Force::Collisions { bounce } => format!("collisions -bounce {}", show(*bounce, "")),
        Force::Wall { anchor, normal, half, bounce } => format!(
            "wall on {} -normal {} -half {} -bounce {}",
            name(*anchor),
            show(*normal, ""),
            show(*half, "m"),
            show(*bounce, "")
        ),
        Force::Contact { between, surface } => {
            let pair = between.map_or(String::new(), |(a, b)| format!(" {} to {}", name(a), name(b)));
            format!("contact{pair} {}", show_surface(surface))
        }
        Force::Floor { anchor, normal, surface } => {
            format!("floor on {} -normal {} {}", name(*anchor), show(*normal, ""), show_surface(surface))
        }
    }
}
