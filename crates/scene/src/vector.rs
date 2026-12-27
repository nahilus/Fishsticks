//! Vectors a person defines by formula, such as `v.x` or `p = m*v`, to be drawn
//! as arrows. See docs/app/measuring.md.

use crate::command::View;
use crate::command_source::{Names, Variables, show_name};
use fs_bodies::World;
use fs_core::math::turn;
use fs_core::{Anchor, Axes, Id, Observer, V3};
use fs_expr::{Error, Formula, Function, Quantity, Source, TokenKind, Value, words};

/// Most vectors a scene holds, so that one from a stranger's file stays quick.
const MOST: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Vector {
    /// What stands before the `=`, if anything.
    name: Option<String>,
    /// The formula as it was typed. `formula` holds places in it.
    text: String,
    /// Objects have been found in it. Other vectors are still names.
    formula: Formula,
    /// Only for this object. Otherwise for every object, or for what the
    /// formula names.
    pub on: Option<Id>,
    pub shown: bool,
    /// Which colour it has. Vectors in one scene differ while there are enough.
    pub colour: usize,
}

/// An arrow at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Along the axes of whoever is looking.
    pub value: Value,
    /// Where it starts.
    pub from: Anchor,
}

/// Every vector of a scene. Each may use the names of the others.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vectors(Vec<Vector>);

impl Vector {
    /// What to write beside its arrow.
    pub fn label(&self, world: &World) -> String {
        self.name.clone().unwrap_or_else(|| self.source(world))
    }

    /// The formula, with every object by the name it has now.
    fn source(&self, world: &World) -> String {
        self.formula.reworded(&self.text, &|id| show_name(world, id), &|_| None)
    }

    /// The whole definition, which can be typed again.
    pub fn definition(&self, world: &World) -> String {
        let source = self.source(world);
        self.name.as_ref().map_or(source.clone(), |n| format!("{n} = {source}"))
    }

    pub fn command(&self, world: &World) -> String {
        match self.on {
            Some(id) => format!("arrow {} {}", show_name(world, id), self.definition(world)),
            None => format!("vector {}", self.definition(world)),
        }
    }
}

/// A name, and where it stands.
type Label = (String, std::ops::Range<usize>);

/// The name before an `=`, if there is one, and where the formula starts.
fn split(text: &str) -> Result<(Option<Label>, usize), Error> {
    let mut quoted = false;
    let sign = text.char_indices().find(|&(_, c)| {
        quoted ^= c == '"';
        c == '=' && !quoted
    });
    let Some((at, _)) = sign else { return Ok((None, 0)) };
    let tokens = words(&text[..at], false)?;
    let span = tokens.first().map_or(0..at, |t| t.span.start..tokens[tokens.len() - 1].span.end);
    let word = |i: usize| tokens.get(i).and_then(|t| t.word());
    let part =
        tokens.len() == 3 && tokens[1].is('.') && word(2).is_some_and(|w| ["x", "y", "z"].contains(&w));
    let Some(name) = word(0).filter(|_| tokens.len() == 1 || part) else {
        let text = "Before the = goes a name for the vector: one word, such as p.";
        return Err(Error::new(text, span));
    };
    let taken = fs_expr::RESERVED.contains(&name) || Function::from_symbol(name).is_some();
    if taken {
        return Err(Error::new(format!("{name} already has a meaning in formulas."), span));
    }
    let name = if part { format!("{name}.{}", word(2).unwrap_or_default()) } else { name.to_owned() };
    Ok((Some((name, span)), at + 1))
}

impl Vectors {
    pub fn iter(&self) -> std::slice::Iter<'_, Vector> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut Vector> {
        self.0.get_mut(i)
    }

    /// The one that this text would define again.
    pub(crate) fn find(&self, text: &str, on: Option<Id>, world: &World) -> Option<usize> {
        let label = split(text).ok()?.0.map_or(text.trim().to_owned(), |n| n.0);
        self.0.iter().position(|v| v.on == on && v.label(world) == label)
    }

    /// Add `p = m*v` or just `v.x`, or put it in the place of number `old`. A
    /// mistake changes nothing.
    pub fn define(
        &mut self,
        text: &str,
        on: Option<Id>,
        old: Option<usize>,
        view: &View,
    ) -> Result<(), Error> {
        self.define_with(text, on, old, view, &Variables::new())
    }

    pub(crate) fn define_with(
        &mut self,
        text: &str,
        on: Option<Id>,
        old: Option<usize>,
        view: &View,
        variables: &Variables,
    ) -> Result<(), Error> {
        let (name, start) = split(text)?;
        let shift = |e: Error| Error::new(e.message, e.span.start + start..e.span.end + start);
        let all = Names { view: *view, variables, here: None };
        // A value named with let is written out, since the name is soon gone.
        let read = |text: &str| Formula::parse(text)?.bind_objects(&all);
        let typed = &text[start..];
        let mut formula = read(typed).map_err(shift)?;
        let mut source = typed[formula.span()].to_owned();
        let known = |n: &str| self.0.iter().any(|v| v.name.as_deref() == Some(n));
        let object = |id| show_name(view.world, id);
        let value = |n: &str| variables.get(n).filter(|_| !known(n)).map(|v| format!("({v})"));
        let whole = formula.reworded(typed, &object, &value);
        if !variables.is_empty() && whole != formula.reworded(typed, &object, &|_| None) {
            (source, formula) = (whole.trim().to_owned(), read(&whole).map_err(shift)?);
        }
        // Places are counted from the start of the text that is kept.
        let formula = if formula.span().start == 0 { formula } else { read(&source).map_err(shift)? };

        let new = Vector {
            name: name.as_ref().map(|n| n.0.clone()),
            text: source,
            formula,
            on,
            shown: true,
            colour: 0,
        };
        let mut next = self.clone();
        let same = |v: &Vector| v.on == on && v.label(view.world) == new.label(view.world);
        if let Some(i) = self.0.iter().position(same).filter(|&i| old != Some(i)) {
            let what = self.0[i].label(view.world);
            return Err(Error::new(format!("There is already a vector called {what}."), 0..text.len()));
        }
        let i = match old.filter(|&i| i < next.0.len()) {
            Some(i) => {
                next.0[i] = Vector { colour: self.0[i].colour, ..new };
                i
            }
            None if self.0.len() == MOST => {
                return Err(Error::new(format!("A scene holds {MOST} vectors at most."), 0..text.len()));
            }
            None => {
                let free = (0..).find(|c| self.0.iter().all(|v| v.colour != *c)).unwrap_or(0);
                next.0.push(Vector { colour: free, ..new });
                next.0.len() - 1
            }
        };
        let value = next.check(i, view).map_err(shift)?;
        // `p` must not be the name of something that is no momentum.
        if let (Some((name, span)), Some(value)) = (name, value) {
            let word = name.split('.').next().unwrap_or(&name);
            if let Some(q) = Quantity::from_symbol(word).filter(|q| q.dim() != value.dim) {
                let text = format!(
                    "{word} stands for {} in formulas, and this is {}. Choose another name.",
                    q.dim().describe(),
                    value.dim.describe()
                );
                return Err(Error::new(text, span));
            }
        }
        next.others_still_work(self, i, view, text.len())?;
        *self = next;
        Ok(())
    }

    /// Take one away, unless another is made from it.
    pub fn remove(&mut self, i: usize, view: &View) -> Result<(), Error> {
        let mut next = self.clone();
        next.0.remove(i);
        next.others_still_work(self, usize::MAX, view, 0)?;
        *self = next;
        Ok(())
    }

    fn others_still_work(&self, before: &Self, changed: usize, view: &View, end: usize) -> Result<(), Error> {
        for (i, v) in self.0.iter().enumerate().filter(|v| v.0 != changed) {
            let was = before.0.iter().position(|o| o == v);
            let worked = was.is_some_and(|was| before.check(was, view).is_ok());
            if let (true, Err(e)) = (worked, self.check(i, view)) {
                let text =
                    format!("{} is made from this, and would no longer work: {}", v.label(view.world), e);
                return Err(Error::new(text, 0..end));
            }
        }
        Ok(())
    }

    /// Forget those about objects that are gone.
    pub fn forget_missing(&mut self, world: &World) {
        let (system, observer) = (world.everything(), World::START.into());
        let view = View { world, system: &system, observer: &observer, selected: None };
        loop {
            let names = Names { view, variables: &Variables::new(), here: None };
            let there = |i: usize| {
                let on = self.0[i].on.is_none_or(|id| names.exists(id));
                on && self
                    .whole(i)
                    .and_then(|f| f.bind(&names))
                    .is_ok_and(|f| f.objects().iter().all(|&id| names.exists(id)))
            };
            let Some(gone) = (0..self.0.len()).find(|&i| !there(i)) else { return };
            self.0.remove(gone);
        }
    }

    /// Those that others are made from come first.
    pub(crate) fn in_order(&self) -> Vec<&Vector> {
        let mut out: Vec<&Vector> = vec![];
        let mut left: Vec<&Vector> = self.0.iter().collect();
        while !left.is_empty() {
            let waits = |v: &Vector| {
                left.iter().any(|l| l.name.as_ref().is_some_and(|n| v.formula.names().contains(n)))
            };
            // Vectors never go round in a circle, so one is always ready.
            let ready = left.iter().position(|v| !waits(v)).unwrap_or(0);
            out.push(left.remove(ready));
        }
        out
    }

    /// Formulas in the place of the names of vectors.
    pub(crate) fn expand(&self, formula: Formula) -> Result<Formula, Error> {
        self.expand_in(formula, &mut vec![])
    }

    fn expand_in(&self, formula: Formula, inside: &mut Vec<usize>) -> Result<Formula, Error> {
        formula.with(&mut |name, span| {
            let Some(i) = self.0.iter().position(|v| v.name.as_deref() == Some(name)) else {
                return Ok(None);
            };
            if inside.contains(&i) {
                return Err(Error::new(format!("{name} would be made from itself."), span));
            }
            inside.push(i);
            let found = self.expand_in(self.0[i].formula.clone(), inside);
            inside.pop();
            // Its own places mean nothing in this text.
            found.map(|f| Some(f.into_arrow())).map_err(|e| Error::new(e.message, span))
        })
    }

    fn whole(&self, i: usize) -> Result<Formula, Error> {
        Ok(self.expand_in(self.0[i].formula.clone(), &mut vec![i])?.into_arrow())
    }

    /// Whether it makes sense for at least one object. An empty scene has
    /// nothing to try it on.
    fn check(&self, i: usize, view: &View) -> Result<Option<Value>, Error> {
        let names = Names { view: *view, variables: &Variables::new(), here: None };
        self.whole(i)?.bind(&names)?;
        let bodies: Vec<Id> = view.world.body_ids().collect();
        let mut wrong = None;
        for at in self.over(i, &bodies) {
            match self.draw(i, &View { selected: at, ..*view }) {
                Ok(d) => return Ok(Some(d.value)),
                Err(e) => wrong = wrong.or(Some(e)),
            }
        }
        wrong.map_or(Ok(None), Err)
    }

    /// What `v` alone means each time it is drawn: every one of `chosen`, or
    /// nothing if the formula names what it is about.
    pub fn over(&self, i: usize, chosen: &[Id]) -> Vec<Option<Id>> {
        if let Some(id) = self.0[i].on {
            return vec![Some(id)];
        }
        match self.whole(i) {
            Ok(f) if !f.needs_selected() && f.subject().is_some() => vec![None],
            _ => chosen.iter().map(|&id| Some(id)).collect(),
        }
    }

    /// Work one out for `view.selected`.
    pub fn draw(&self, i: usize, view: &View) -> Result<Drawn, Error> {
        let formula = self.whole(i)?;
        let names = Names { view: *view, variables: &Variables::new(), here: None };
        let answer = formula.eval(&names)?;
        let v = answer.value.as_vector().expect("an arrow is a vector");
        // Numbers along axes that turn differently cannot be added up.
        let turning = |o: &Observer| (o.axes == Axes::Turning).then(|| o.anchor.clone());
        let axes = answer.axes.first();
        if answer.axes.iter().any(|o| Some(turning(o)) != axes.map(turning)) {
            let text =
                "This mixes axes that turn with axes that do not. Measure every part by the same observer.";
            return Err(Error::new(text, formula.span()));
        }
        let angle = axes.map_or(0.0, |o| {
            if turning(o) == turning(view.observer) {
                0.0
            } else {
                view.world.axes_angle(o) - view.world.axes_angle(view.observer)
            }
        });
        let value = Value::vector(if angle == 0.0 { v } else { turn(v, angle) }, answer.value.dim);
        let about = match view.selected {
            Some(id) => Some(Anchor::At(id)),
            None => formula.subject().map(|who| who.anchor(&names)).transpose()?,
        };
        let from = match axes {
            Some(o) if formula.is_place() && value.dim == Quantity::Position.dim() => Some(o.anchor.clone()),
            _ => about,
        };
        let nowhere = || Error::new("Select an object to draw this on.", formula.span());
        Ok(Drawn { value, from: from.ok_or_else(nowhere)? })
    }
}

/// `vector p = m*v`, or `arrow ball1 p = m*v` for one object.
pub(crate) fn rest(text: &str, from: usize) -> Result<&str, Error> {
    let tokens = words(&text[from..], false)?;
    let end = tokens.last().map_or(0, |t| t.span.end);
    if let Some(TokenKind::Symbol('=')) | None = tokens.first().map(|t| &t.kind) {
        return Err(Error::new("Expected a vector, such as v.x or p = m*v.", from..from + end));
    }
    Ok(&text[from..from + end])
}

/// Whether an arrow this small is only rounding: it would not shift the picture
/// by a fiftieth of a point in a second of watching. `scale` is points per
/// metre and `speed` is seconds of the scene in one of watching.
pub fn trembles(v: V3, dim: fs_expr::Dim, mass: f64, scale: f64, speed: f64) -> bool {
    let [metres, kilograms, seconds, rest @ ..] = dim.0;
    if rest != [0; 3] || seconds == 0 || mass == 0.0 {
        return v.length() == 0.0;
    }
    let power = |x: f64, n: i8| fs_core::math::pow(x, f64::from(n));
    v.length() / power(mass, kilograms) * power(scale, metres) * power(speed, -seconds) <= 0.02
}
