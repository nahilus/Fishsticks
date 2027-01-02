//! Commands that change the world. Each reads everything first and returns a
//! change that cannot fail, so a refused command alters nothing.

use crate::Scene;
use crate::command::{Act, Plan};
use crate::command_read::{Line, Out};
use crate::command_source::{CONSTANTS, show, show_name, show_observer, show_text};
use fs_bodies::{Drag, Force, Grip, GripParts, Medium, Method, NewBody, Solid, Surface, World};
use fs_core::math::cross_z;
use fs_core::spacetime::Event;
use fs_core::{Anchor, Id, Observer, Spacetime, V3};
use fs_expr::{Error, Formula, TokenKind};

fn change(echo: String, apply: impl FnOnce(&mut World) + 'static) -> Out<Plan> {
    Ok(Plan { echo, act: Act::World, apply: Box::new(move |s| apply(&mut s.world)) })
}

fn no(text: impl Into<String>, f: &Formula) -> Error {
    Error::new(text, f.span())
}

/// "At `r`, moving at `v`, for these observers", as the world stores it.
struct Start {
    anchor: Id,
    offset: V3,
    mover: Id,
    motion: V3,
}

/// How fast an observer moves in a Minkowski world's own frame. Its start
/// marker never moves there.
fn speed_of(w: &World, by: &Observer) -> V3 {
    w.velocity(by.anchor.clone()).by(World::START).value
}

fn velocity_from(w: &World, v: V3, by: &Observer) -> (Id, V3) {
    match (&by.anchor, w.spacetime()) {
        (Anchor::At(id), _) => (*id, v),
        // Store it from one member, by way of how that one moves for the centre.
        (Anchor::CentreOfMass(s), Spacetime::Galilean) => {
            let first = s.ids()[0];
            (first, v - w.velocity(first).by(by.clone()).value)
        }
        (_, fast) => (World::START, fast.relative_velocity(v, -speed_of(w, by))),
    }
}

/// `motion` is the thing's own velocity in a Minkowski world's frame.
fn position_from(w: &World, r: V3, by: &Observer, motion: V3) -> (Id, V3) {
    match (&by.anchor, w.spacetime()) {
        (Anchor::At(id), Spacetime::Galilean) => (*id, r),
        (Anchor::CentreOfMass(s), Spacetime::Galilean) => {
            let first = s.ids()[0];
            (first, r - w.position(first).by(by.clone()).value)
        }
        (anchor, fast) => {
            // "Now" for a moving observer is another moment for the solver.
            let v = speed_of(w, by);
            let mut offset = r;
            if v != V3::ZERO && r != V3::ZERO {
                let event = fast.change_observer(Event { t: 0.0, r }, -v);
                offset = event.r - motion * event.t;
            }
            match anchor {
                Anchor::At(id) => (*id, offset),
                centre => (World::START, w.position(centre.clone()).by(World::START).value + offset),
            }
        }
    }
}

impl Start {
    fn new(w: &World, (r, at): (V3, Observer), (v, by): (V3, Observer)) -> Self {
        let (mover, motion) = velocity_from(w, v, &by);
        let own = match w.spacetime() {
            Spacetime::Galilean => V3::ZERO,
            fast => fast.relative_velocity(motion, -speed_of(w, &mover.into())),
        };
        let (anchor, offset) = position_from(w, r, &at, own);
        Self { anchor, offset, mover, motion }
    }
}

fn slower_than_light(line: &Line, f: &Formula, v: V3) -> Out<()> {
    match line.scene.world.spacetime() {
        Spacetime::Minkowski { c } if v.length() >= c => {
            Err(no(format!("Nothing with mass reaches the speed of light, {} m/s.", show(c, "")), f))
        }
        _ => Ok(()),
    }
}

// ---- things ---------------------------------------------------------------

pub(crate) const KINDS: &[&str] =
    &["ball", "particle", "disk", "hoop", "box", "polygon", "plate", "observer", "point", "earth", "nothing"];

pub(crate) fn create(line: &mut Line) -> Out<Plan> {
    let (kind, span) = line.word("what to create")?;
    let everything = line.scene.system == line.scene.world.everything();
    let mut plan = match kind.as_str() {
        "ball" | "particle" | "disk" | "hoop" | "box" | "polygon" | "plate" => body(line, &kind)?,
        "observer" => observer(line)?,
        "point" => point(line)?,
        "earth" => {
            line.read_settings()?;
            line.no_other_settings()?;
            let w = &line.scene.world;
            if w.find("Earth").or(w.find("Ground")).is_some() {
                return Err(Error::new("This scene already has an Earth or a Ground.", span));
            }
            change("create earth".into(), |w| {
                w.add_earth();
            })?
        }
        // The place of something removed, so that a saved scene keeps its order.
        "nothing" => {
            line.read_settings()?;
            line.no_other_settings()?;
            change("create nothing".into(), |w| {
                w.add_gone();
            })?
        }
        _ => return Err(Error::unknown("thing to create", &kind, KINDS.iter().copied(), span)),
    };
    if everything {
        // A system that holds every body goes on doing so.
        let apply = plan.apply;
        plan.apply = Box::new(move |s: &mut Scene| {
            apply(s);
            s.system = s.world.everything();
        });
    }
    Ok(plan)
}

/// `[name] [at] place`
fn name_and_place(line: &mut Line, kind: &str) -> Out<(String, Formula)> {
    let named = match line.words.peek().map(|t| &t.kind) {
        Some(TokenKind::Text(_)) => true,
        Some(TokenKind::Word(w)) => w != "at" && w != "here",
        _ => false,
    };
    let name = if named {
        line.new_name()?
    } else {
        let free = |n: &String| line.scene.world.find(n).is_none();
        (1..).map(|i| format!("{kind}{i}")).find(free).expect("some number is free")
    };
    line.words.take_word("at");
    if line.words_done() {
        return Err(Error::new("Say where, as in at (0, 2) m @ Start.", line.words.here()));
    }
    Ok((name, line.words.formula()?))
}

fn body(line: &mut Line, kind: &str) -> Out<Plan> {
    let (name, place) = name_and_place(line, kind)?;
    line.read_settings()?;
    let w = &line.scene.world;
    let at = line.placed(&place, "m")?;
    let (solid, shape) = solid(line, kind)?;
    let mass_given = line.needed("m", "its mass")?;
    let mass = line.amount(mass_given, "kg")?;
    let mut echo = format!("create {kind} {} at {} @ {}", show_text(&name), show(at.0, "m"), by(w, &at.1));
    let velocity = line.setting("v")?;
    let momentum = line.setting("p")?;

    let start = if mass > 0.0 {
        if let Some(p) = momentum {
            return Err(no("Momentum is only for things without mass. Give its velocity with -v.", p));
        }
        let v = match velocity {
            Some(f) => {
                let v = line.placed(f, "m/s")?;
                slower_than_light(line, f, v.0)?;
                v
            }
            None => (V3::ZERO, at.1.clone()),
        };
        echo += &format!(" -v {} @ {}", show(v.0, "m/s"), by(w, &v.1));
        Start::new(w, at, v)
    } else {
        let fast = w.spacetime();
        if fast == Spacetime::Galilean {
            return Err(no(
                "Without mass it moves at the speed of light, which needs a Minkowski scene.",
                mass_given,
            ));
        }
        if let Some(v) = velocity {
            return Err(no("Without mass its speed is always c. Give its momentum with -p.", v));
        }
        let f = line.needed("p", "its momentum, since it has no mass,")?;
        let (p, from) = line.placed(f, "kg m/s")?;
        if p == V3::ZERO {
            return Err(no("Without mass or momentum there is nothing there.", f));
        }
        echo += &format!(" -p {} @ {}", show(p, "kg m/s"), by(w, &from));
        // The world takes this momentum as it is in its own frame.
        let own = fast.relative_momentum(p, 0.0, -speed_of(w, &from));
        let (anchor, offset) = position_from(w, at.0, &at.1, fast.velocity(own, 0.0));
        Start { anchor, offset, mover: anchor, motion: own }
    };
    echo += &format!(" -m {}{shape}", show(mass, "kg"));
    let mut new = NewBody::new(&name, mass, solid);
    if let Some(f) = line.setting("q")? {
        new = new.charge(line.number(f, "C")?);
        echo += &format!(" -q {}", show(new.charge, "C"));
    }
    if let Some(f) = line.setting("angle")? {
        new = new.angle(line.number(f, "rad")?);
        echo += &format!(" -angle {}", show(new.angle, "rad"));
    }
    if let Some(f) = line.setting("omega")? {
        new = new.omega(line.number(f, "rad/s")?);
        if new.omega != 0.0 && new.solid.inertia(mass) == 0.0 {
            return Err(no("A point cannot spin.", f));
        }
        echo += &format!(" -omega {}", show(new.omega, "rad/s"));
    }
    line.no_other_settings()?;
    change(echo, move |w| {
        if start.anchor == start.mover {
            w.add(new, start.anchor, start.offset, start.motion);
        } else {
            let id = w.add(new, start.anchor, start.offset, V3::ZERO);
            w.set_velocity(id, start.mover, start.motion);
        }
    })
}

fn by(w: &World, observer: &Observer) -> String {
    show_observer(w, observer)
}

fn solid(line: &Line, kind: &str) -> Out<(Solid, String)> {
    let radius = || line.positive(line.needed("r", "its radius")?, "m");
    Ok(match kind {
        "particle" => (Solid::Point, String::new()),
        "box" => {
            let width = line.positive(line.needed("width", "its width")?, "m")?;
            let height = line.positive(line.needed("height", "its height")?, "m")?;
            let echo = format!(" -width {} -height {}", show(width, "m"), show(height, "m"));
            (Solid::rectangle(width, height), echo)
        }
        "polygon" => {
            let sides = line.needed("sides", "how many sides it has")?;
            let n = line.whole(sides)?;
            if !(3..=100).contains(&n) {
                return Err(no("A polygon has 3 to 100 sides here.", sides));
            }
            let r = radius()?;
            (Solid::regular(n as usize, r), format!(" -sides {n} -r {}", show(r, "m")))
        }
        "plate" => {
            let given = line.setting_list("corners").unwrap_or_default();
            let corners = given.iter().map(|f| line.flat(f, "m")).collect::<Out<Vec<_>>>()?;
            let solid = plate(corners).ok_or_else(|| {
                let text = "Give at least three -corners, in order around a shape with no dents.";
                Error::new(text, line.verb())
            })?;
            let shape = show_shape(&solid);
            (solid, shape)
        }
        _ => {
            let radius = radius()?;
            let solid = match kind {
                "ball" => Solid::Sphere { radius },
                "disk" => Solid::Disk { radius },
                _ => Solid::Hoop { radius },
            };
            (solid, format!(" -r {}", show(radius, "m")))
        }
    })
}

/// A plate from corners in order. Corners already measured from the centre of
/// mass are kept to the last bit.
fn plate(corners: Vec<V3>) -> Option<Solid> {
    let n = corners.len();
    let turn = |i: usize| {
        let (a, b, c) = (corners[i], corners[(i + 1) % n], corners[(i + 2) % n]);
        cross_z(b - a, c - b)
    };
    if n < 3 || !((0..n).all(|i| turn(i) > 0.0) || (0..n).all(|i| turn(i) < 0.0)) {
        return None;
    }
    // Turning the same way at each corner also fits a star, which goes round twice.
    let around: f64 = (0..n)
        .map(|i| {
            let (a, b, c) = (corners[i], corners[(i + 1) % n], corners[(i + 2) % n]);
            fs_core::math::atan2(cross_z(b - a, c - b), (b - a).dot(c - b))
        })
        .sum();
    if around.abs() > 1.5 * fs_core::math::TAU {
        return None;
    }
    let moved = Solid::plate(corners.clone());
    let Solid::Plate { corners: centred } = &moved else { return None };
    let size = moved.reach();
    let same = turn(0) > 0.0 && centred.iter().zip(&corners).all(|(a, b)| (*a - *b).length() < 1e-12 * size);
    Some(if same { Solid::Plate { corners } } else { moved })
}

/// The settings that give this shape.
pub(crate) fn show_shape(solid: &Solid) -> String {
    match solid {
        Solid::Point => String::new(),
        Solid::Sphere { radius } | Solid::Disk { radius } | Solid::Hoop { radius } => {
            format!(" -r {}", show(*radius, "m"))
        }
        Solid::Plate { corners } => {
            let corners: Vec<String> = corners.iter().map(|&c| show(c, "m")).collect();
            format!(" -corners {}", corners.join(", "))
        }
    }
}

fn observer(line: &mut Line) -> Out<Plan> {
    let (name, place) = name_and_place(line, "observer")?;
    line.read_settings()?;
    let w = &line.scene.world;
    let at = line.placed(&place, "m")?;
    let v = match line.setting("v")? {
        Some(f) => {
            let v = line.placed(f, "m/s")?;
            slower_than_light(line, f, v.0)?;
            v
        }
        None => (V3::ZERO, at.1.clone()),
    };
    line.no_other_settings()?;
    let echo = format!(
        "create observer {} at {} @ {} -v {} @ {}",
        show_text(&name),
        show(at.0, "m"),
        by(w, &at.1),
        show(v.0, "m/s"),
        by(w, &v.1)
    );
    let start = Start::new(w, at, v);
    change(echo, move |w| {
        if start.anchor == start.mover {
            w.add_free(&name, start.anchor, start.offset, start.motion);
        } else {
            let id = w.add_free(&name, start.anchor, start.offset, V3::ZERO);
            w.set_velocity(id, start.mover, start.motion);
        }
    })
}

fn point(line: &mut Line) -> Out<Plan> {
    let name = line.new_name()?;
    if !line.words.take_word("on") {
        return Err(Error::new("Say which body it is fixed to, as in on Earth.", line.words.here()));
    }
    let body = line.body()?;
    line.words.take_word("at");
    let place = line.words.formula()?;
    line.read_settings()?;
    line.no_other_settings()?;
    let local = line.flat(&place, "m")?;
    if place.clone().split_observer().1.is_some() {
        return Err(no("A point on a body is always given in the body's own axes. Leave out the @.", &place));
    }
    let on = show_name(&line.scene.world, body);
    change(format!("create point {} on {on} at {}", show_text(&name), show(local, "m")), move |w| {
        w.add_marker(&name, body, local);
    })
}

const SETTABLE: &[&str] = &["r", "v", "m", "q", "radius", "angle", "omega"];

pub(crate) fn set(line: &mut Line) -> Out<Plan> {
    let span = line.words.here();
    let id = line.object()?;
    let (what, what_span) = line.word("what to set, such as v")?;
    line.words.expect('=', "before the new value")?;
    let f = line.words.formula()?;
    line.words.finish()?;
    let w = &line.scene.world;
    let name = show_name(w, id);
    let is_body = w.is_body(id);
    let on_body = w.owner(id).is_some() && !is_body;
    let echo = |text: String| format!("set {name} {what} = {text}");
    match what.as_str() {
        "r" | "v" if on_body => {
            Err(Error::new("This point is fixed to its body and moves only with it.", span))
        }
        "r" | "v" if id == World::START => {
            Err(Error::new("Start is what other things are first placed from, so it stays.", span))
        }
        "r" => {
            let (r, at) = line.placed(&f, "m")?;
            let own = match w.spacetime() {
                Spacetime::Galilean => V3::ZERO,
                _ => speed_of(w, &id.into()),
            };
            let (anchor, offset) = position_from(w, r, &at, own);
            let text = echo(format!("{} @ {}", show(r, "m"), by(w, &at)));
            change(text, move |w| w.place(id, anchor, offset))
        }
        "v" => {
            if is_body && w.mass(id) == 0.0 {
                return Err(no("Without mass its speed is always c.", &f));
            }
            let (v, at) = line.placed(&f, "m/s")?;
            slower_than_light(line, &f, v)?;
            let (mover, motion) = velocity_from(w, v, &at);
            let text = echo(format!("{} @ {}", show(v, "m/s"), by(w, &at)));
            change(text, move |w| w.set_velocity(id, mover, motion))
        }
        _ if !SETTABLE.contains(&what.as_str()) => {
            Err(Error::unknown("property to set", &what, SETTABLE.iter().copied(), what_span))
        }
        _ if !is_body => Err(Error::new("Only a body has this.", span)),
        "m" => {
            if w.mass(id) == 0.0 {
                return Err(no("Light cannot be given mass.", &f));
            }
            let mass = line.positive(&f, "kg")?;
            let solid = w.solid(id).clone();
            change(echo(show(mass, "kg")), move |w| w.reshape(id, mass, solid))
        }
        "radius" => {
            let radius = line.positive(&f, "m")?;
            let solid = match w.solid(id) {
                Solid::Sphere { .. } => Solid::Sphere { radius },
                Solid::Disk { .. } => Solid::Disk { radius },
                Solid::Hoop { .. } => Solid::Hoop { radius },
                _ => return Err(Error::new("Only round things have a radius.", span)),
            };
            let mass = w.mass(id);
            if mass == 0.0 {
                return Err(Error::new("Something without mass has no size here.", span));
            }
            change(echo(show(radius, "m")), move |w| w.reshape(id, mass, solid))
        }
        "q" => {
            let q = line.number(&f, "C")?;
            change(echo(show(q, "C")), move |w| w.set_charge(id, q))
        }
        "angle" => {
            let angle = line.number(&f, "rad")?;
            let omega = w.angular_velocity(id).by(World::START).value;
            change(echo(show(angle, "rad")), move |w| w.set_angle(id, angle, omega))
        }
        _ => {
            let omega = line.number(&f, "rad/s")?;
            if omega != 0.0 && w.inertia(id) == 0.0 {
                return Err(no("A point cannot spin.", &f));
            }
            let angle = w.angle(id).by(World::START).value;
            change(echo(show(omega, "rad/s")), move |w| w.set_angle(id, angle, omega))
        }
    }
}

pub(crate) fn anchor(line: &mut Line) -> Out<Plan> {
    let span = line.words.here();
    let child = line.object()?;
    line.words.take_word("to");
    let parent = line.object()?;
    line.words.finish()?;
    let w = &line.scene.world;
    if child == World::START || (w.owner(child).is_some() && !w.is_body(child)) {
        return Err(Error::new("This cannot be given another anchor.", span));
    }
    let mut up = Some(parent);
    while let Some(id) = up {
        if id == child {
            return Err(Error::new("An anchor cannot depend on itself.", span));
        }
        up = w.parent(id);
    }
    change(format!("anchor {} to {}", show_name(w, child), show_name(w, parent)), move |w| {
        w.set_parent(child, parent);
    })
}

pub(crate) fn rename(line: &mut Line) -> Out<Plan> {
    let id = line.object()?;
    line.words.take_word("to");
    let name = line.new_name()?;
    line.words.finish()?;
    let echo = format!("rename {} to {}", show_name(&line.scene.world, id), show_text(&name));
    change(echo, move |w| w.rename(id, &name))
}

pub(crate) fn remove(line: &mut Line) -> Out<Plan> {
    if line.words.take_word("force") {
        let f = line.words.formula()?;
        line.words.finish()?;
        let (n, count) = (line.whole(&f)?, line.scene.world.forces().len());
        if n < 1 || n as usize > count {
            return Err(no(format!("This scene has {count} forces, counted from 1."), &f));
        }
        return change(format!("remove force {n}"), move |w| {
            w.remove_force(n as usize - 1);
        });
    }
    let span = line.words.here();
    let id = line.object()?;
    line.words.finish()?;
    if id == World::START {
        return Err(Error::new("Start is what other things are first placed from, so it stays.", span));
    }
    let echo = format!("remove {}", show_name(&line.scene.world, id));
    Ok(Plan {
        echo,
        act: Act::World,
        apply: Box::new(move |s| {
            s.world.remove(id);
            forget_removed(s);
        }),
    })
}

/// Drop what the scene still says about things that are gone.
fn forget_removed(s: &mut Scene) {
    let left: Vec<Id> = s.world.anchors().collect();
    let there = |id: &Id| left.binary_search(id).is_ok();
    s.observers.retain(there);
    s.traced.retain(there);
    s.decor.retain(|d| there(&d.anchor));
    s.system = fs_core::System::new(s.system.ids().iter().copied().filter(there));
    let seen = |o: &Observer| match &o.anchor {
        Anchor::At(id) => there(id),
        Anchor::CentreOfMass(all) => all.ids().iter().all(there),
    };
    s.looks.retain(|l| seen(&l.view));
    s.vectors.forget_missing(&s.world);
    s.arrows.retain(|a| there(&a.1));
    if !seen(&s.view) {
        s.view = World::START.into();
        s.centre = V3::ZERO;
    }
}

// ---- forces ---------------------------------------------------------------

fn add_force(line: &Line, force: Force, echo: String) -> Out<Plan> {
    line.no_other_settings()?;
    let w = &line.scene.world;
    if w.spacetime() != Spacetime::Galilean && !force.allowed_in_minkowski() {
        let text = format!(
            "{} acts instantly at a distance, so it cannot exist in Minkowski spacetime.",
            force.name()
        );
        return Err(Error::new(text, line.verb()));
    }
    let twice = match force {
        Force::Gravity => w.forces().iter().any(|f| matches!(f, Force::Gravity)),
        Force::Collisions { .. } => w.forces().iter().any(|f| matches!(f, Force::Collisions { .. })),
        _ => false,
    };
    if twice {
        let text = format!(
            "This scene already has {}. A second one would count twice.",
            force.name().to_lowercase()
        );
        return Err(Error::new(text, line.verb()));
    }
    change(echo, move |w| {
        w.add_force(force);
    })
}

pub(crate) fn gravity(line: &mut Line) -> Out<Plan> {
    if !line.words.take_word("uniform") {
        line.read_settings()?;
        return add_force(line, Force::Gravity, "gravity".into());
    }
    let f = line.words.formula()?;
    if !line.words.take_word("from") {
        return Err(Error::new("Say what makes this field, as in from Ground.", line.words.here()));
    }
    let source = line.object()?;
    line.read_settings()?;
    let g = line.flat(&f, "m/s^2")?;
    let echo = format!("gravity uniform {} from {}", show(g, "m/s^2"), show_name(&line.scene.world, source));
    add_force(line, Force::UniformGravity { source, g }, echo)
}

/// The two ends of a spring, rod or pivot.
fn ends(line: &mut Line) -> Out<(Id, Id, String)> {
    let start = line.words.here();
    let a = line.object()?;
    line.words.take_word("to");
    let b = line.object()?;
    line.read_settings()?;
    let w = &line.scene.world;
    match (w.owner(a), w.owner(b)) {
        (None, None) => Err(Error::new("Neither end belongs to a body, so nothing could move.", start)),
        (a, b) if a == b => Err(Error::new("Both ends are on the same body.", start)),
        _ => Ok((a, b, format!("{} to {}", show_name(w, a), show_name(w, b)))),
    }
}

/// How far apart two anchors are now.
fn distance(w: &World, a: Id, b: Id) -> f64 {
    w.position(a).by(b).value.length()
}

pub(crate) fn spring(line: &mut Line) -> Out<Plan> {
    let (a, b, ends) = ends(line)?;
    let k = line.positive(line.needed("k", "its stiffness")?, "N/m")?;
    let rest = match line.setting("rest")? {
        Some(f) => line.amount(f, "m")?,
        None => distance(&line.scene.world, a, b),
    };
    let echo = format!("spring {ends} -k {} -rest {}", show(k, "N/m"), show(rest, "m"));
    add_force(line, Force::Spring { a, b, k, rest }, echo)
}

pub(crate) fn rod(line: &mut Line) -> Out<Plan> {
    let (a, b, ends) = ends(line)?;
    let length = match line.setting("length")? {
        Some(f) => line.positive(f, "m")?,
        None => distance(&line.scene.world, a, b),
    };
    if length == 0.0 {
        return Err(Error::new("The ends are at the same place. Use pivot instead.", line.verb()));
    }
    add_force(line, Force::Rod { a, b, length }, format!("rod {ends} -length {}", show(length, "m")))
}

pub(crate) fn pivot(line: &mut Line) -> Out<Plan> {
    let (a, b, ends) = ends(line)?;
    add_force(line, Force::Pivot { a, b }, format!("pivot {ends}"))
}

pub(crate) fn drag(line: &mut Line) -> Out<Plan> {
    line.words.take_word("on");
    let start = line.words.here();
    let on = line.body()?;
    if !line.words.take_word("in") {
        return Err(Error::new("Say what carries the air or water, as in in River.", line.words.here()));
    }
    let anchor = line.object()?;
    line.read_settings()?;
    let w = &line.scene.world;
    if w.owner(anchor) == Some(on) {
        return Err(Error::new("A body cannot be slowed by something it carries.", start));
    }
    let (law, how) = match (line.setting("b")?, line.setting("k")?) {
        (Some(f), None) => {
            let b = line.amount(f, "kg/s")?;
            (Drag::Linear { b }, format!("-b {}", show(b, "kg/s")))
        }
        (None, Some(f)) => {
            let k = line.amount(f, "kg/m")?;
            (Drag::Quadratic { k }, format!("-k {}", show(k, "kg/m")))
        }
        _ => {
            let text = "Give either -b, for a force b v, or -k, for a force k v².";
            return Err(Error::new(text, line.verb()));
        }
    };
    let echo = format!("drag on {} in {} {how}", show_name(w, on), show_name(w, anchor));
    add_force(line, Force::Drag { on, medium: Medium { anchor }, law }, echo)
}

pub(crate) fn field(line: &mut Line) -> Out<Plan> {
    line.words.expect('@', "and who measures the field, as in field @ Start")?;
    let anchor = line.object()?;
    line.read_settings()?;
    let mut echo = format!("field @ {}", show_name(&line.scene.world, anchor));
    let (mut e, mut b) = (V3::ZERO, V3::ZERO);
    let (given_e, given_b) = (line.setting("E")?, line.setting("B")?);
    if given_e.is_none() && given_b.is_none() {
        return Err(Error::new("Give -E, -B or both.", line.verb()));
    }
    if let Some(f) = given_e {
        e = line.flat(f, "V/m")?;
        echo += &format!(" -E {}", show(e, "V/m"));
    }
    if let Some(f) = given_b {
        b = line.vector(f, "T")?;
        if b.x != 0.0 || b.y != 0.0 {
            let text = "Scenes are flat for now, so B points out of the page, as in (0, 0, 2) T.";
            return Err(no(text, f));
        }
        echo += &format!(" -B {}", show(b, "T"));
    }
    add_force(line, Force::Field { anchor, e, b }, echo)
}

fn bounce(line: &Line) -> Out<(f64, String)> {
    let f = line.needed("bounce", "how much speed is kept, from 0 to 1,")?;
    let bounce = line.number_if(f, "", |x| (0.0..=1.0).contains(&x), "from 0 to 1")?;
    Ok((bounce, format!("-bounce {}", show(bounce, ""))))
}

pub(crate) fn collisions(line: &mut Line) -> Out<Plan> {
    line.read_settings()?;
    let (bounce, how) = bounce(line)?;
    add_force(line, Force::Collisions { bounce }, format!("collisions {how}"))
}

pub(crate) fn wall(line: &mut Line) -> Out<Plan> {
    line.words.take_word("on");
    let anchor = line.object()?;
    line.read_settings()?;
    let normal = facing(line)?;
    let half = line.positive(line.needed("half", "how far it reaches to each side")?, "m")?;
    let (bounce, how) = bounce(line)?;
    let on = show_name(&line.scene.world, anchor);
    let echo = format!("wall on {on} -normal {} -half {} {how}", show(normal, ""), show(half, "m"));
    add_force(line, Force::Wall { anchor, normal, half, bounce }, echo)
}

/// The direction a flat surface faces, one long.
fn facing(line: &Line) -> Out<V3> {
    let f = line.needed("normal", "which way it faces")?;
    let normal = line.flat(f, "")?;
    let size = normal.length();
    if size == 0.0 {
        return Err(no("This points nowhere.", f));
    }
    Ok(if (size - 1.0).abs() > 1e-12 { normal / size } else { normal })
}

fn surface(line: &Line) -> Out<Surface> {
    let bounce = bounce(line)?.0;
    let stick = line.amount(line.needed("stick", "the coefficient of static friction, 0 if smooth,")?, "")?;
    let slide =
        line.amount(line.needed("slide", "the coefficient of kinetic friction, 0 if smooth,")?, "")?;
    Ok(Surface { bounce, stick, slide })
}

/// The settings that give this surface.
pub(crate) fn show_surface(s: &Surface) -> String {
    format!("-bounce {} -stick {} -slide {}", show(s.bounce, ""), show(s.stick, ""), show(s.slide, ""))
}

pub(crate) fn contact(line: &mut Line) -> Out<Plan> {
    let start = line.words.here();
    let mut echo = String::from("contact");
    let mut between = None;
    if !line.words_done() {
        let a = line.body()?;
        line.words.take_word("to");
        let b = line.body()?;
        if a == b {
            return Err(Error::new("A body cannot touch itself.", start));
        }
        let w = &line.scene.world;
        echo += &format!(" {} to {}", show_name(w, a), show_name(w, b));
        between = Some((a, b));
    }
    line.read_settings()?;
    let surface = surface(line)?;
    let pair = |p: Option<(Id, Id)>| p.map(|(a, b)| (a.min(b), a.max(b)));
    let same =
        |f: &Force| matches!(f, Force::Contact { between: other, .. } if pair(*other) == pair(between));
    if line.scene.world.forces().iter().any(same) {
        let text = "This contact is already in the scene. Remove it first to change it.";
        return Err(Error::new(text, line.verb()));
    }
    echo += &format!(" {}", show_surface(&surface));
    add_force(line, Force::Contact { between, surface }, echo)
}

pub(crate) fn floor(line: &mut Line) -> Out<Plan> {
    line.words.take_word("on");
    let anchor = line.object()?;
    line.read_settings()?;
    let (normal, surface) = (facing(line)?, surface(line)?);
    let on = show_name(&line.scene.world, anchor);
    let echo = format!("floor on {on} -normal {} {}", show(normal, ""), show_surface(&surface));
    add_force(line, Force::Floor { anchor, normal, surface }, echo)
}

// ---- the world as a whole -------------------------------------------------

pub(crate) fn settle(line: &mut Line) -> Out<Plan> {
    line.words.finish()?;
    change("settle".into(), World::settle)
}

pub(crate) fn constant(line: &mut Line) -> Out<Plan> {
    let (name, span) = line.word("a constant of nature")?;
    let Some(&(name, unit, place)) = CONSTANTS.iter().find(|c| c.0 == name) else {
        return Err(Error::unknown("constant", &name, CONSTANTS.iter().map(|c| c.0), span));
    };
    if name == "c" && line.scene.world.spacetime() != Spacetime::Galilean {
        let text = "In Minkowski spacetime c is part of the scene: scene \"…\" minkowski -c 10 m/s.";
        return Err(Error::new(text, span));
    }
    line.words.expect('=', "before the new value")?;
    let f = line.words.formula()?;
    line.words.finish()?;
    let x = if name == "G" { line.amount(&f, unit)? } else { line.positive(&f, unit)? };
    change(format!("constant {name} = {}", show(x, unit)), move |w| *place(w.constants_mut()) = x)
}

pub(crate) const METHODS: &[(&str, Method)] =
    &[("leapfrog", Method::Leapfrog), ("euler", Method::Euler), ("rungekutta", Method::RungeKutta)];

pub(crate) fn method(line: &mut Line) -> Out<Plan> {
    let (name, span) = line.word("a method")?;
    line.words.finish()?;
    let Some(&(name, method)) = METHODS.iter().find(|m| m.0 == name) else {
        return Err(Error::unknown("method", &name, METHODS.iter().map(|m| m.0), span));
    };
    change(format!("method {name}"), move |w| w.set_method(method))
}

/// The private values that a saved scene needs to continue bit for bit. They
/// belong to the solver's own frame, so they are not measurements.
pub(crate) fn state(line: &mut Line) -> Out<Plan> {
    if line.words.take_word("steps") {
        let span = line.words.here();
        let f = line.words.formula()?;
        line.words.finish()?;
        let x = line.amount(&f, "")?;
        if x != x.trunc() || x > 9e15 {
            return Err(Error::new("This must be a whole number of steps.", span));
        }
        return change(format!("state steps {x}"), move |w| w.set_step_number(x as u64));
    }
    if line.words.take_word("grip") {
        return grip(line);
    }
    let id = line.object()?;
    line.read_settings()?;
    let mut exact = line.scene.world.exact(id);
    let mut echo = format!("state {}", show_name(&line.scene.world, id));
    let vectors: [(_, _, &mut V3); 3] = [
        ("offset", "m", &mut exact.offset),
        ("v", "m/s", &mut exact.velocity),
        ("p", "kg m/s", &mut exact.momentum),
    ];
    for (name, unit, place) in vectors {
        if let Some(f) = line.setting(name)? {
            *place = line.vector(f, unit)?;
            echo += &format!(" -{name} {}", show(*place, unit));
        }
    }
    let numbers: [(_, _, &mut f64); 4] = [
        ("spin", "kg m^2/s", &mut exact.spin),
        ("angle", "rad", &mut exact.angle),
        ("heat", "J", &mut exact.heat),
        ("clock", "s", &mut exact.proper),
    ];
    for (name, unit, place) in numbers {
        if let Some(f) = line.setting(name)? {
            *place = line.number(f, unit)?;
            echo += &format!(" -{name} {}", show(*place, unit));
        }
    }
    line.no_other_settings()?;
    change(echo, move |w| w.set_exact(id, exact))
}

/// `state grip Box to Earth -force 2 -point 0 -press 4.9 N -rub 0 N`: how hard
/// a lasting contact pressed, from which the solver starts its next step.
fn grip(line: &mut Line) -> Out<Plan> {
    let a = line.body()?;
    let b = if line.words.take_word("to") { Some(line.body()?) } else { None };
    line.read_settings()?;
    let w = &line.scene.world;
    let given = line.needed("force", "which force it belongs to")?;
    let force = line.whole(given)?;
    let cause = usize::try_from(force - 1)
        .ok()
        .filter(|&i| matches!(w.forces().get(i), Some(Force::Contact { .. } | Force::Floor { .. })));
    let cause = cause.ok_or_else(|| no("This is not the number of a contact or floor.", given))?;
    let given = line.needed("point", "which point of the pair touches")?;
    let number = u32::try_from(line.whole(given)?).map_err(|_| no("This must be 0 or more.", given))?;
    let normal = line.number(line.needed("press", "how hard it presses")?, "N")?;
    let along = line.number(line.needed("rub", "the friction")?, "N")?;
    line.no_other_settings()?;
    let place = |id: Id| w.body_ids().position(|b| b == id).expect("checked to be a body");
    let parts = GripParts { cause, a: place(a), b: b.map(place), number, normal, along };
    let echo = show_grip(w, &parts);
    change(echo, move |w| {
        let mut all = w.exact_grips().to_vec();
        all.push(Grip::from_parts(parts));
        w.set_exact_grips(all);
    })
}

pub(crate) fn show_grip(w: &World, g: &GripParts) -> String {
    let name = |i: usize| show_name(w, w.body_ids().nth(i).expect("a grip is between bodies"));
    let to = g.b.map_or(String::new(), |b| format!(" to {}", name(b)));
    format!(
        "state grip {}{to} -force {} -point {} -press {} -rub {}",
        name(g.a),
        g.cause + 1,
        g.number,
        show(g.normal, "N"),
        show(g.along, "N")
    )
}
