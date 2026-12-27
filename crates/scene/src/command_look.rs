//! Commands about how a scene is shown and what is measured in it.

use crate::command::{Act, Plan};
use crate::command_read::{Line, Out};
use crate::command_source::{Formula, View, describe, show, show_list, show_name, show_observer};
use crate::{Decor, DecorKind, Look, Scene};
use fs_bodies::World;
use fs_core::{Id, Observer, Spacetime, System, Topic, V3};
use fs_expr::{Data, Error, TokenKind};

fn look(echo: String, apply: impl FnOnce(&mut Scene) + 'static) -> Out<Plan> {
    Ok(Plan { echo, act: Act::Look, apply: Box::new(apply) })
}

fn ask(echo: String, act: Act) -> Out<Plan> {
    Ok(Plan { echo, act, apply: Box::new(|_| {}) })
}

pub(crate) const SPACETIMES: &[&str] = &["galilean", "minkowski"];

/// Start again with an empty world.
pub(crate) fn scene(line: &mut Line) -> Out<Plan> {
    let title = line.text("a title")?;
    let mut fast = false;
    if !line.words_done() {
        let (word, span) = line.word("galilean or minkowski")?;
        if !SPACETIMES.contains(&word.as_str()) {
            return Err(Error::unknown("spacetime", &word, SPACETIMES.iter().copied(), span));
        }
        fast = word == "minkowski";
    }
    line.read_settings()?;
    let mut c = fs_core::constants::NATURE.c;
    if let Some(f) = line.setting("c")? {
        if !fast {
            return Err(Error::new("In a Galilean scene c changes nothing. Use minkowski.", f.span()));
        }
        c = line.positive(f, "m/s")?;
    }
    let h = match line.setting("step")? {
        Some(f) => line.positive(f, "s")?,
        None => 1e-3,
    };
    // Scenes saved before topics had names carry a number here.
    line.setting("chapter")?;
    line.no_other_settings()?;
    let (kind, light) =
        if fast { ("minkowski", format!(" -c {}", show(c, "m/s"))) } else { ("galilean", String::new()) };
    let echo = format!("scene \"{title}\" {kind}{light} -step {}", show(h, "s"));
    let spacetime = if fast { Spacetime::Minkowski { c } } else { Spacetime::Galilean };
    Ok(Plan {
        echo,
        act: Act::NewScene,
        apply: Box::new(move |s| *s = Scene::new(&title, None, "", World::new(spacetime, h))),
    })
}

/// `topic motion`: where the scene is listed.
pub(crate) fn topic(line: &mut Line) -> Out<Plan> {
    let all = || Topic::ALL.map(Topic::word).join(", ");
    let (word, span) = line.word("a topic, such as motion")?;
    let topic = Topic::find(&word)
        .ok_or_else(|| Error::new(format!("There is no such topic. There are {}.", all()), span))?;
    line.words.finish()?;
    look(format!("topic {word}"), move |s| s.topic = Some(topic))
}

pub(crate) fn about(line: &mut Line) -> Out<Plan> {
    let text = line.text("a sentence or two")?;
    line.words.finish()?;
    look(format!("about \"{text}\""), move |s| s.about = text)
}

pub(crate) fn view(line: &mut Line) -> Out<Plan> {
    let observer = if line.words_done() { line.scene.view.clone() } else { line.observer()? };
    line.read_settings()?;
    let centre = match line.setting("centre")? {
        Some(f) => line.flat(f, "m")?,
        None => line.scene.centre,
    };
    let height = match line.setting("height")? {
        Some(f) => line.positive(f, "m")?,
        None => line.scene.height,
    };
    line.no_other_settings()?;
    let who = show_observer(&line.scene.world, &observer);
    look(format!("view {who} -centre {} -height {}", show(centre, "m"), show(height, "m")), move |s| {
        (s.view, s.centre, s.height) = (observer, centre, height);
    })
}

pub(crate) fn observers(line: &mut Line) -> Out<Plan> {
    let ids = line.objects()?;
    line.words.finish()?;
    look(format!("observers {}", show_list(&line.scene.world, &ids)), move |s| s.observers = ids)
}

pub(crate) fn trace(line: &mut Line) -> Out<Plan> {
    if line.words.take_word("nothing") {
        line.words.finish()?;
        return look("trace nothing".into(), |s| s.traced.clear());
    }
    let ids = line.objects()?;
    line.words.finish()?;
    look(format!("trace {}", show_list(&line.scene.world, &ids)), move |s| s.traced = ids)
}

pub(crate) fn system(line: &mut Line) -> Out<Plan> {
    if line.words.take_word("nothing") {
        line.words.finish()?;
        return look("system nothing".into(), |s| s.system = System::default());
    }
    let system = line.system()?;
    line.words.finish()?;
    look(format!("system {}", show_list(&line.scene.world, system.ids())), move |s| s.system = system)
}

/// `look "All planets" at Sun -height 9e12 m -speed 3e7`: a button for a view.
pub(crate) fn offer(line: &mut Line) -> Out<Plan> {
    let name = line.text("a name for the button")?;
    line.words.take_word("at");
    let view = line.observer()?;
    line.read_settings()?;
    let height = line.positive(line.needed("height", "how much to show")?, "m")?;
    let speed = match line.setting("speed")? {
        Some(f) => line.positive(f, "")?,
        None => line.scene.speed,
    };
    let trail = line.setting("trail")?.map(|f| line.positive(f, "s")).transpose()?;
    line.no_other_settings()?;
    let new = Look { name, view, height, speed, trail };
    look(look_line(&line.scene.world, &new), move |s| {
        // The same name again replaces it.
        s.looks.retain(|l| l.name != new.name);
        s.looks.push(new);
    })
}

pub(crate) fn look_line(w: &World, l: &Look) -> String {
    let (height, speed) = (show(l.height, "m"), show(l.speed, ""));
    let trail = l.trail.map_or(String::new(), |t| format!(" -trail {}", show(t, "s")));
    format!("look \"{}\" at {} -height {height} -speed {speed}{trail}", l.name, show_observer(w, &l.view))
}

pub(crate) fn speed(line: &mut Line) -> Out<Plan> {
    let f = line.words.formula()?;
    line.words.finish()?;
    let speed = line.positive(&f, "")?;
    look(format!("speed {}", show(speed, "")), move |s| s.speed = speed)
}

pub(crate) fn lead(line: &mut Line) -> Out<Plan> {
    let f = line.words.formula()?;
    line.words.finish()?;
    let lead = line.amount(&f, "s")?;
    look(format!("lead {}", show(lead, "s")), move |s| s.lead = lead)
}

const DECOR: &[&str] = &["truck", "tree", "post"];

pub(crate) fn decorate(line: &mut Line) -> Out<Plan> {
    let (name, span) = line.word("tree, post or truck")?;
    line.words.take_word("at");
    let place = line.words.formula()?;
    line.read_settings()?;
    let (at, anchor) = line.placed_on(&place, "m")?;
    let height = line.amount(line.needed("height", "its height")?, "m")?;
    let kind = match name.as_str() {
        "truck" => {
            DecorKind::Truck { length: line.positive(line.needed("length", "its length")?, "m")?, height }
        }
        "tree" => DecorKind::Tree { height },
        "post" => DecorKind::Post { height },
        _ => return Err(Error::unknown("decoration", &name, DECOR.iter().copied(), span)),
    };
    line.no_other_settings()?;
    look(show_decor(&line.scene.world, anchor, at, kind), move |s| s.decorate(anchor, at, kind))
}

pub(crate) fn show_decor(w: &World, anchor: Id, at: V3, kind: DecorKind) -> String {
    let (name, length, height) = match kind {
        DecorKind::Truck { length, height } => ("truck", format!(" -length {}", show(length, "m")), height),
        DecorKind::Tree { height } => ("tree", String::new(), height),
        DecorKind::Post { height } => ("post", String::new(), height),
    };
    let place = format!("{} @ {}", show(at, "m"), show_name(w, anchor));
    format!("decorate {name} at {place}{length} -height {}", show(height, "m"))
}

pub(crate) fn decor_line(w: &World, d: &Decor) -> String {
    show_decor(w, d.anchor, d.at, d.kind)
}

// ---- time -----------------------------------------------------------------

/// About three hours of work for a small scene. More is surely a slip.
const MOST_STEPS: f64 = 1e10;

fn steps(line: &Line, f: &fs_expr::Formula) -> Out<u64> {
    let time = line.amount(f, "s")?;
    let steps = (time / line.scene.world.step_size()).round();
    if steps > MOST_STEPS {
        let text =
            format!("This takes {steps:e} steps of {} s, which is too many.", line.scene.world.step_size());
        return Err(Error::new(text, f.span()));
    }
    Ok(steps as u64)
}

pub(crate) fn run(line: &mut Line) -> Out<Plan> {
    let f = line.words.formula()?;
    if line.words.take_word("steps") {
        line.words.finish()?;
        let n =
            line.number_if(&f, "", |x| x == x.trunc() && (0.0..=MOST_STEPS).contains(&x), "a whole number")?;
        return ask(format!("run {n} steps"), Act::Run(n as u64));
    }
    line.words.finish()?;
    let n = steps(line, &f)?;
    ask(format!("run {n} steps"), Act::Run(n))
}

pub(crate) fn seek(line: &mut Line) -> Out<Plan> {
    let f = line.words.formula()?;
    line.words.finish()?;
    let n = steps(line, &f)?;
    ask(format!("seek {}", show(n as f64 * line.scene.world.step_size(), "s")), Act::Seek(n))
}

pub(crate) fn button(line: &mut Line, name: &str, act: Act) -> Out<Plan> {
    line.words.finish()?;
    ask(name.into(), act)
}

// ---- measuring ------------------------------------------------------------

pub(crate) fn select(line: &mut Line) -> Out<Plan> {
    if line.words.take_word("nothing") {
        line.words.finish()?;
        return ask("select nothing".into(), Act::Select(None));
    }
    let id = line.object()?;
    line.words.finish()?;
    ask(format!("select {}", show_name(&line.scene.world, id)), Act::Select(Some(id)))
}

pub(crate) fn show_value(line: &mut Line, text: &str) -> Out<Plan> {
    let f = line.words.formula()?;
    line.words.finish()?;
    let answer = line.scene.vectors.expand(f.clone())?.eval(&line.names)?;
    let echo = format!("{} = {}", text[f.span()].trim(), describe(&answer, &line.scene.world));
    ask(echo, Act::Nothing)
}

/// Read a formula for a plot, to be evaluated later, and try it now.
fn later(line: &mut Line, selected: Option<Id>, text: &str) -> Out<(Formula, String)> {
    let start = line.words.here();
    let f = line.words.formula()?;
    let source = text[f.span()].trim().to_string();
    let whole = line.scene.vectors.expand(f)?;
    let formula = Formula::check(whole, &line.scene.world, line.names.variables)?;
    let scene = line.scene;
    let now =
        formula.value(&View { world: &scene.world, system: &scene.system, observer: &scene.view, selected });
    if let Data::Vector(_) = now?.data {
        let text = "A plot shows a number. Take a component, as in v.x, or the size, as in abs(v).";
        return Err(Error::new(text, start));
    }
    Ok((formula, source))
}

/// `vector p = m*v` defines one. `arrow ball1 p` draws it on an object, and
/// `arrow ball1 p = m*v` does both.
pub(crate) fn vector(line: &mut Line, text: &str, draw: bool) -> Out<Plan> {
    let on = if draw { Some(line.object()?) } else { None };
    let start = line.words.here().start;
    let given = crate::vector::rest(text, start)?;
    let mut vectors = line.scene.vectors.clone();
    let world = &line.scene.world;
    // The same name again replaces it.
    let old = vectors.find(given, world);
    if old.is_none() || !draw || given.contains('=') {
        let shift = |e: Error| Error::new(e.message, e.span.start + start..e.span.end + start);
        vectors.define_with(given, old, &line.names.view, line.names.variables, true).map_err(shift)?;
    }
    let new = old.map_or(vectors.iter().last(), |i| vectors.iter().nth(i)).expect("just found or defined");
    let (key, definition) = (new.key().to_owned(), new.definition(world));
    let echo = match on {
        Some(id) => format!("arrow {} {definition}", show_name(world, id)),
        None => format!("vector {definition}"),
    };
    look(echo, move |s| {
        s.vectors = vectors;
        if let Some(id) = on
            && !s.arrows.contains(&(key.clone(), id))
        {
            s.arrows.push((key, id));
        }
    })
}

/// `plot K(ball)` over time, or `plot K(ball) against y(ball)`.
pub(crate) fn plot(line: &mut Line, text: &str) -> Out<Plan> {
    let selected = line.names.view.selected;
    let (formula, source) = later(line, selected, text)?;
    let mut echo = format!("plot {source}");
    let mut against = None;
    if line.words.take_word("against") {
        let along = later(line, selected, text)?;
        echo += &format!(" against {}", along.1);
        against = Some(along);
    }
    line.words.finish()?;
    ask(echo, Act::Plot { selected, formula, text: source, against })
}

/// `law "Momentum is conserved" ball, Earth @ Ground`, or the code of the law,
/// `MOM-2`. Whether the law exists is for the caller, since laws are defined in
/// terms of scenes and not the other way round.
pub(crate) fn law(line: &mut Line) -> Out<Plan> {
    let (id, shown) = if let Some(TokenKind::Text(name)) = line.words.peek().map(|t| &t.kind) {
        let name = name.clone();
        line.words.advance();
        (name.clone(), format!("\"{name}\""))
    } else {
        let (group, _) = line.word("the name of a law in quotes")?;
        line.words.expect('-', "as in MOM-2")?;
        let span = line.words.here();
        let id = match line.words.advance().map(|t| t.kind) {
            Some(TokenKind::Number(n, _)) if n == n.trunc() => format!("{}-{n}", group.to_uppercase()),
            _ => return Err(Error::new("Expected the number of the law, as in MOM-2.", span)),
        };
        (id.clone(), id)
    };
    let named = line.words.peek().is_some() && !line.words.is_symbol('@');
    let system = if named { line.system()? } else { line.scene.system.clone() };
    let observer: Observer = if line.words.take('@') { line.observer()? } else { line.scene.view.clone() };
    line.words.finish()?;
    let w = &line.scene.world;
    let echo = format!("law {shown} {} @ {}", show_list(w, system.ids()), show_observer(w, &observer));
    ask(echo, Act::Law { id, system, observer })
}
