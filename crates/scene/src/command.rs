//! The command language. See docs/app/commands.md.
//!
//! A command either happens completely or changes nothing. What it echoes is
//! itself a command, with every value in full, that does the same thing.

use crate::Scene;
use crate::command_read::{Line, Out};
pub use crate::command_source::{Formula, View};
use crate::command_source::{Variables, show};
pub use crate::command_write::write_script;
use crate::{command_build as build, command_look as look};
use fs_bodies::World;
use fs_core::{Id, Observer, Spacetime, System, V3};
pub use fs_expr::{Dim, Error, Quantity, Value};
use fs_expr::{TokenKind, words};
use std::fmt;

/// What a command did, or asks the caller to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Nothing,
    /// The scene was replaced by an empty one.
    NewScene,
    /// The world was changed.
    World,
    /// Only what surrounds the world was changed: view, system, decoration.
    Look,
    Select(Option<Id>),
    /// Simulate this many steps. The scene has not been advanced.
    Run(u64),
    /// Go to this step.
    Seek(u64),
    Play,
    Pause,
    Undo,
    Redo,
    Plot {
        selected: Option<Id>,
        formula: Formula,
        text: String,
        /// What it is plotted against, if not time.
        against: Option<(Formula, String)>,
    },
    /// Show one law for this system and observer. The caller knows the laws.
    Law {
        id: String,
        system: System,
        observer: Observer,
    },
    /// What a loop did, in order.
    Many(Vec<Act>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// The command with every value and unit filled in, or an answer.
    pub echo: String,
    pub act: Act,
}

/// A command that has been read and checked, but not carried out.
pub(crate) struct Plan {
    pub echo: String,
    pub act: Act,
    pub apply: Box<dyn FnOnce(&mut Scene)>,
}

/// Every command: how it starts, how it is used, and what for.
pub const COMMANDS: &[(&str, &str, &str)] = &[
    ("scene", "scene \"title\" [galilean|minkowski] [-step 1 ms] [-c 10 m/s]", "Start an empty scene"),
    ("about", "about \"What to notice.\"", "Describe the scene"),
    ("topic", "topic motion", "Say which part of physics the scene belongs to"),
    (
        "create",
        "create ball [name] at (0, 2) m @ Ground [-v (3, 0) m/s @ Truck] -m 1 kg -r 0.2 m",
        "Add something",
    ),
    ("set", "set ball1 v = (3 m/s, 4 m/s) @ truck", "Change r, v, m, q, radius, angle or omega"),
    ("rename", "rename ball1 to \"Red ball\"", "Change a name"),
    ("anchor", "anchor ball1 to Ground", "Store a position relative to something else"),
    ("remove", "remove ball1", "Take away an object, or force 2"),
    (
        "gravity",
        "gravity [uniform (0, -9.8) m/s^2 from Ground]",
        "Gravity between all bodies, or a constant g",
    ),
    ("spring", "spring a to b -k 6 N/m [-rest 2 m]", "Connect with a spring"),
    ("rod", "rod a to b [-length 1.5 m]", "Keep a fixed distance"),
    ("pivot", "pivot a to b", "Keep two points together"),
    ("drag", "drag on ball1 in Ground -k 0.27 kg/m", "Resist motion through air or water"),
    ("field", "field @ Start -E (5, 0) V/m -B (0, 0, 2) T", "Uniform fields, as one observer measures them"),
    ("collisions", "collisions -bounce 0.8", "Let round bodies collide"),
    ("wall", "wall on Ground -normal (0, 1) -half 5 m -bounce 1", "A flat wall or mirror"),
    (
        "contact",
        "contact [a to b] -bounce 0.2 -stick 0.5 -slide 0.4",
        "Let solid things touch and rub, all of them or one pair",
    ),
    (
        "floor",
        "floor on Ground -normal (0, 1) -bounce 0 -stick 0.5 -slide 0.4",
        "Flat solid ground without end",
    ),
    ("settle", "settle", "Choose the solver's frame again, once a scene is built"),
    ("constant", "constant G = 1e-3 N m^2/kg^2", "Change a constant of nature here"),
    ("method", "method leapfrog", "How time steps are solved"),
    ("system", "system ball1, Earth", "Choose what is inside the system"),
    ("view", "view truck [-centre (0, 2) m] [-height 9 m]", "Anchor the camera"),
    ("observers", "observers Truck, Ground", "Offer these observers first"),
    ("trace", "trace ball1", "Draw paths"),
    ("decorate", "decorate tree at (5, 0) m @ Ground -height 4 m", "Draw something without physics"),
    (
        "look",
        "look \"All planets\" at Sun -height 9e12 m [-speed 3e7] [-trail 1e8 s]",
        "Offer another view as a button, with a speed that suits it",
    ),
    ("speed", "speed 0.5", "Simulated seconds per second"),
    ("lead", "lead 1 s", "How far the solver runs ahead of the screen"),
    ("select", "select ball1", "What v, p and the rest mean on their own"),
    ("show", "show K(system) @ ground", "Work out a formula"),
    ("vector", "vector p = m*v", "Draw a vector on every object"),
    ("arrow", "arrow ball1 v.x", "Draw a vector on one object"),
    ("plot", "plot K(system) @ ground", "Plot a number over time, or against another number"),
    ("law", "law \"Momentum is conserved\" system(ball1, Earth) @ ground", "Watch one law"),
    ("run", "run 10 s", "Simulate for a time, or for 500 steps"),
    ("seek", "seek 2 s", "Go to a moment"),
    ("play", "play", "Let time pass"),
    ("pause", "pause", "Stop time"),
    ("undo", "undo", "Take back the last change"),
    ("redo", "redo", "Do it again"),
    ("let", "let far = 2.4e11 m", "Name a value"),
    ("for", "for i in 1 to 5: create ball at (i, 0) m -m 1 kg -r 0.2 m", "Repeat a command"),
    ("state", "state ball1 -p (1, 2) kg m/s", "Exact solver values, written by saved files"),
];

/// Most commands one `for` may carry out, loops inside it included.
const MOST_REPEATS: usize = 2000;
/// Most loops inside one another.
const MOST_NESTED: usize = 8;

struct Budget {
    commands: usize,
    loops: usize,
}

/// What a person at the command line has set up around the scene.
#[derive(Clone, Debug, Default)]
pub struct Console {
    pub selected: Option<Id>,
    /// The pointer, relative to the camera.
    pub here: Option<V3>,
    variables: Variables,
}

impl Console {
    /// Carry out one command. On an error nothing has changed.
    pub fn execute(&mut self, scene: &mut Scene, text: &str) -> Result<Reply, Error> {
        let mut left = Budget { commands: MOST_REPEATS, loops: MOST_NESTED };
        self.one(scene, text, &mut left)
    }

    fn one(&mut self, scene: &mut Scene, text: &str, left: &mut Budget) -> Out<Reply> {
        let tokens = words(text, true)?;
        let Some(first) = tokens.first() else {
            return Ok(Reply { echo: String::new(), act: Act::Nothing });
        };
        let verb = match &first.kind {
            TokenKind::Word(w) => w.to_lowercase(),
            _ => return Err(Error::new("A command starts with a word, such as create.", first.span.clone())),
        };
        if verb == "for" {
            let deeper = left.loops.checked_sub(1);
            left.loops =
                deeper.ok_or_else(|| Error::new("Too many loops inside one another.", first.span.clone()))?;
            let done = self.repeat(scene, text, left);
            left.loops += 1;
            return done;
        }
        let mut line = Line::new(text, scene, &self.variables, self.selected, self.here)?;
        line.words.advance();
        if verb == "let" {
            let (name, value) = assign(&mut line)?;
            let echo = format!("let {name} = {value}");
            self.variables.insert(name, value);
            return Ok(Reply { echo, act: Act::Nothing });
        }
        let l = &mut line;
        let plan = match verb.as_str() {
            "scene" => look::scene(l),
            "about" => look::about(l),
            "create" => build::create(l),
            "set" => build::set(l),
            "rename" => build::rename(l),
            "anchor" => build::anchor(l),
            "remove" => build::remove(l),
            "gravity" => build::gravity(l),
            "spring" => build::spring(l),
            "rod" => build::rod(l),
            "pivot" => build::pivot(l),
            "drag" => build::drag(l),
            "field" => build::field(l),
            "collisions" => build::collisions(l),
            "wall" => build::wall(l),
            "contact" => build::contact(l),
            "floor" => build::floor(l),
            "settle" => build::settle(l),
            "constant" => build::constant(l),
            "method" => build::method(l),
            "state" => build::state(l),
            "system" => look::system(l),
            "view" => look::view(l),
            "observers" => look::observers(l),
            "trace" => look::trace(l),
            "decorate" => look::decorate(l),
            "look" => look::offer(l),
            "speed" => look::speed(l),
            "lead" => look::lead(l),
            "select" => look::select(l),
            "show" => look::show_value(l, text),
            "arrow" => look::vector(l, text, true),
            "vector" => look::vector(l, text, false),
            "plot" => look::plot(l, text),
            "law" => look::law(l),
            "topic" => look::topic(l),
            "run" => look::run(l),
            "seek" => look::seek(l),
            "play" => look::button(l, "play", Act::Play),
            "pause" => look::button(l, "pause", Act::Pause),
            "undo" => look::button(l, "undo", Act::Undo),
            "redo" => look::button(l, "redo", Act::Redo),
            _ => Err(Error::unknown("command", &verb, COMMANDS.iter().map(|c| c.0), line.verb())),
        }?;
        (plan.apply)(scene);
        match &plan.act {
            Act::Select(id) => self.selected = *id,
            Act::NewScene => self.selected = None,
            _ => {}
        }
        self.selected = self.selected.filter(|id| scene.world.anchors().any(|a| a == *id));
        Ok(Reply { echo: plan.echo, act: plan.act })
    }

    /// `for i in 1 to 5: command`, or `for y in -10, 10: command`.
    fn repeat(&mut self, scene: &mut Scene, text: &str, left: &mut Budget) -> Out<Reply> {
        let mut line = Line::new(text, scene, &self.variables, self.selected, self.here)?;
        line.words.advance();
        let name = variable_name(&mut line)?;
        if !line.words.take_word("in") {
            return Err(Error::new("Expected in, as in for i in 1 to 5:", line.words.here()));
        }
        let first = line.words.formula()?;
        let mut values = vec![];
        if line.words.take_word("to") {
            let last = line.words.formula()?;
            for i in line.whole(&first)?..=line.whole(&last)? {
                values.push(Value::number(i as f64, fs_expr::Dim::NONE));
                if values.len() > left.commands {
                    let text = format!("A loop may carry out {MOST_REPEATS} commands at most.");
                    return Err(Error::new(text, first.span().start..last.span().end));
                }
            }
        } else {
            values.push(first.eval(&line.names)?.value);
            while line.words.take(',') {
                values.push(line.words.formula()?.eval(&line.names)?.value);
            }
        }
        let colon = line.words.here();
        line.words.expect(':', "before the command to repeat")?;
        let start = colon.end;
        // Later rounds can fail after earlier ones have changed something.
        let (old_scene, old_console) = (scene.clone(), self.clone());
        let mut replies = vec![];
        for v in values {
            let round = left.commands.checked_sub(1).ok_or_else(|| {
                Error::new(format!("A loop may carry out {MOST_REPEATS} commands at most."), 0..start)
            });
            let done = round.and_then(|n| {
                left.commands = n;
                self.variables.insert(name.clone(), v);
                self.one(scene, &text[start..], left).map_err(|e| {
                    let message = format!("{} (with {name} = {v})", e.message);
                    Error::new(message, e.span.start + start..e.span.end + start)
                })
            });
            match done {
                Ok(r) => replies.push(r),
                Err(e) => {
                    (*scene, *self) = (old_scene, old_console);
                    return Err(e);
                }
            }
        }
        match old_console.variables.get(&name) {
            Some(v) => self.variables.insert(name, *v),
            None => self.variables.remove(&name),
        };
        let echo: Vec<String> = replies.iter().map(|r| r.echo.clone()).collect();
        Ok(Reply { echo: echo.join("\n"), act: Act::Many(replies.into_iter().map(|r| r.act).collect()) })
    }
}

fn variable_name(line: &mut Line) -> Out<String> {
    let (name, span) = line.word("a name for the value")?;
    if fs_expr::is_reserved(&name) {
        return Err(Error::new(format!("{name} already has a meaning in formulas."), span));
    }
    Ok(name)
}

fn assign(line: &mut Line) -> Out<(String, Value)> {
    let name = variable_name(line)?;
    line.words.expect('=', "before the value")?;
    let f = line.words.formula()?;
    line.words.finish()?;
    let value = f.eval(&line.names)?.value;
    if !value.is_finite() {
        return Err(Error::new("This has no finite value.", f.span()));
    }
    Ok((name, value))
}

// ---- scripts --------------------------------------------------------------

/// A mistake in a script. Lines are counted from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub line: usize,
    pub error: Error,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Line {}: {}", self.line, self.error)
    }
}

impl std::error::Error for ScriptError {}

/// What a script made.
#[derive(Clone, Debug)]
pub struct Played {
    pub scene: Scene,
    /// Plots and laws it asked for, and whether to play.
    pub acts: Vec<Act>,
    /// Every command with its values filled in. Playing it gives the same scene.
    pub echo: String,
}

/// Steps a script may simulate, so that opening a file cannot hang the app.
const MOST_SCRIPT_STEPS: u64 = 1_000_000;

/// Build a scene from commands, one on each line. A line that ends in `\` goes
/// on in the next. Unlike a console, a script carries out `run` itself.
pub fn play_script(text: &str) -> Result<Played, ScriptError> {
    let world = World::new(Spacetime::Galilean, 1e-3);
    let mut out =
        Played { scene: Scene::new("Untitled", None, "", world), acts: vec![], echo: String::new() };
    let mut console = Console::default();
    let mut steps = MOST_SCRIPT_STEPS;
    let mut lines = text.lines().enumerate();
    while let Some((number, first)) = lines.next() {
        let at = |error| ScriptError { line: number + 1, error };
        let mut whole = first.to_string();
        while let Some(more) = whole.strip_suffix('\\') {
            let next = lines.next().map_or("", |l| l.1).trim_start();
            whole = format!("{more}{next}");
        }
        let reply = console.execute(&mut out.scene, &whole).map_err(at)?;
        if !reply.echo.is_empty() {
            out.echo += &reply.echo;
            out.echo.push('\n');
        }
        out.perform(reply.act, &mut steps).map_err(|m| at(Error::new(m, 0..whole.len())))?;
    }
    Ok(out)
}

/// The scene a script makes.
pub fn read_script(text: &str) -> Result<Scene, ScriptError> {
    play_script(text).map(|p| p.scene)
}

impl Played {
    fn perform(&mut self, act: Act, steps: &mut u64) -> Result<(), String> {
        match act {
            Act::Nothing | Act::World | Act::Look | Act::Select(_) => {}
            Act::NewScene => self.acts.clear(),
            Act::Run(n) => {
                *steps = steps.checked_sub(n).ok_or_else(|| {
                    format!("A script may simulate {} steps at most.", show(MOST_SCRIPT_STEPS as f64, ""))
                })?;
                self.scene.world.run(n);
            }
            Act::Seek(_) | Act::Undo | Act::Redo => {
                return Err("A script only goes forward, so this has nothing to go back to.".into());
            }
            Act::Many(all) => all.into_iter().try_for_each(|a| self.perform(a, steps))?,
            Act::Play | Act::Pause | Act::Plot { .. } | Act::Law { .. } => {
                self.acts.push(act);
            }
        }
        Ok(())
    }
}
