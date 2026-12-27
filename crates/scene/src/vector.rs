//! Vectors a person defines by formula, such as `v.x` or `p = m*v`, to be drawn
//! as arrows. See docs/app/measuring.md.

use crate::command::View;
use crate::command_source::{Names, Variables, show_name};
use fs_bodies::World;
use fs_core::math::turn;
use fs_core::{Anchor, Axes, Id, Observer, V3};
use fs_expr::{Error, Formula, Function, Quantity, Source, TokenKind, Value, Who, words};

/// Most vectors a scene holds, so that one from a stranger's file stays quick.
const MOST: usize = 40;

#[derive(Clone, Debug, PartialEq)]
pub struct Vector {
    /// What stands before the `=`, if anything.
    name: Option<String>,
    /// The formula as it was typed. `formula` holds places in it.
    text: String,
    /// Other vectors in it are still names, and so are objects that were not
    /// there when it was read.
    formula: Formula,
    /// Which colour it has. Vectors in one scene differ while there are enough.
    pub colour: usize,
}

/// A vector that is ready to be worked out again and again.
#[derive(Clone, Debug)]
pub struct Arrow {
    /// Other vectors are written out in it.
    formula: Formula,
    /// What it is about, if that is not the object it is shown on.
    subject: Option<Who>,
    is_place: bool,
}

/// An arrow at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Along the axes of whoever is looking.
    pub value: Value,
    /// Where it starts.
    pub from: Anchor,
}

/// A list of vectors. Each may use the names of the others.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vectors(Vec<Vector>);

impl Vector {
    /// What it is known by. It stays the same when an object is renamed.
    pub fn key(&self) -> &str {
        self.name.as_ref().unwrap_or(&self.text)
    }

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

    /// The definition as it was typed, for use in any scene.
    pub fn typed(&self) -> String {
        self.name.as_ref().map_or(self.text.clone(), |n| format!("{n} = {}", self.text))
    }

    pub fn names_objects(&self) -> bool {
        self.formula.names_objects()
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

    /// The one known by this key.
    pub fn at(&self, key: &str) -> Option<usize> {
        self.0.iter().position(|v| v.key() == key)
    }

    /// The one that this text names, or would define again.
    pub(crate) fn find(&self, text: &str, world: &World) -> Option<usize> {
        let label = split(text).ok()?.0.map_or(text.trim().to_owned(), |n| n.0);
        self.at(&label).or_else(|| self.0.iter().position(|v| v.label(world) == label))
    }

    /// Whether a definition names any object, so that it needs a scene.
    pub fn text_names_objects(text: &str) -> bool {
        split(text).and_then(|(_, start)| Formula::parse(&text[start..])).is_ok_and(|f| f.names_objects())
    }

    /// Add `p = m*v` or just `v.x`, or put it in the place of number `old`. A
    /// mistake changes nothing. Objects are kept by name, so that it works in
    /// every scene that has them.
    pub fn define(&mut self, text: &str, old: Option<usize>, view: &View) -> Result<(), Error> {
        self.define_with(text, old, view, &Variables::new(), false)
    }

    /// With `bound`, objects are kept by what they are, and may be renamed.
    pub(crate) fn define_with(
        &mut self,
        text: &str,
        old: Option<usize>,
        view: &View,
        variables: &Variables,
        bound: bool,
    ) -> Result<(), Error> {
        let (name, start) = split(text)?;
        let shift = |e: Error| Error::new(e.message, e.span.start + start..e.span.end + start);
        let all = Names { view: *view, variables, here: None };
        // A value named with let is written out, since the name is soon gone.
        let read = |text: &str| {
            let formula = Formula::parse(text)?;
            let found = formula.clone().bind_objects(&all)?;
            Ok(if bound { found } else { formula })
        };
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

        let new = Vector { name: name.as_ref().map(|n| n.0.clone()), text: source, formula, colour: 0 };
        let mut next = self.clone();
        let same = |v: &Vector| v.label(view.world) == new.label(view.world);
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
                return Err(Error::new(format!("There can be {MOST} vectors at most."), 0..text.len()));
            }
            None => {
                next.0.push(Vector { colour: self.free_colour(), ..new });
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

    fn free_colour(&self) -> usize {
        (0..).find(|c| self.0.iter().all(|v| v.colour != *c)).unwrap_or(0)
    }

    /// Read a list that was written by `store`. What cannot be read is left out.
    pub fn stored(text: &str) -> Self {
        let mut out = Self::default();
        for line in text.lines().take(MOST) {
            let Some((colour, text)) = line.split_once(' ') else { continue };
            let Ok((name, start)) = split(text) else { continue };
            let source = text[start..].trim();
            let (Ok(colour), Ok(formula)) = (colour.parse(), Formula::parse(source)) else { continue };
            let new = Vector { name: name.map(|n| n.0), text: source.to_owned(), formula, colour };
            if out.at(new.key()).is_none() {
                out.0.push(new);
            }
        }
        out
    }

    /// One line for each, to be kept from one visit to the next.
    pub fn store(&self) -> String {
        self.0.iter().map(|v| format!("{} {}\n", v.colour, v.typed())).collect()
    }

    /// These and those of `shelf`, for this world. Where both have one of the same
    /// name, it is the one from here.
    pub fn with(&self, shelf: &Vectors, world: &World) -> Self {
        let (system, observer) = (world.everything(), World::START.into());
        let view = View { world, system: &system, observer: &observer, selected: None };
        let names = Names { view, variables: &Variables::new(), here: None };
        let mut out = Self(shelf.0.iter().filter(|v| self.at(v.key()).is_none()).cloned().collect());
        for v in &mut out.0 {
            v.formula = v.formula.clone().bind_what_is_there(&names);
        }
        for v in &self.0 {
            let taken = out.0.iter().any(|o| o.colour == v.colour);
            out.0.push(Vector { colour: if taken { out.free_colour() } else { v.colour }, ..v.clone() });
        }
        out
    }

    pub fn only(&self, keep: impl Fn(&Vector) -> bool) -> Self {
        Self(self.0.iter().filter(|v| keep(v)).cloned().collect())
    }

    /// Only those known by these keys, and what they are made from.
    pub(crate) fn needed(&self, keys: &[&str]) -> Self {
        let mut wanted: Vec<usize> = keys.iter().filter_map(|k| self.at(k)).collect();
        let mut next = 0;
        while let Some(&i) = wanted.get(next) {
            next += 1;
            for name in self.0[i].formula.names() {
                if let Some(j) = self.0.iter().position(|v| v.name.as_ref() == Some(&name))
                    && !wanted.contains(&j)
                {
                    wanted.push(j);
                }
            }
        }
        let kept = self.0.iter().enumerate().filter(|v| wanted.contains(&v.0));
        Self(kept.map(|v| v.1.clone()).collect())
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
                self.whole(i)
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
        let arrow = self.arrow(i)?;
        let bodies = view.world.body_ids().map(Some);
        let all: Vec<_> = if arrow.subject.is_some() { vec![None] } else { bodies.collect() };
        let mut wrong = None;
        for selected in all {
            match arrow.draw(&View { selected, ..*view }) {
                Ok(d) => return Ok(Some(d.value)),
                Err(e) => wrong = wrong.or(Some(e)),
            }
        }
        wrong.map_or(Ok(None), Err)
    }

    /// Get one ready to be worked out.
    pub fn arrow(&self, i: usize) -> Result<Arrow, Error> {
        let formula = self.whole(i)?;
        let subject = if formula.needs_selected() { None } else { formula.subject() };
        Ok(Arrow { subject, is_place: formula.is_place(), formula })
    }
}

impl Arrow {
    /// Whether it is the same whatever it is shown on, as `r(Ball, Truck)` is.
    pub fn is_shared(&self) -> bool {
        self.subject.is_some()
    }

    /// Whether to offer it for this object: it can be worked out, and is not
    /// about others only.
    pub fn suits(&self, id: Id, view: &View) -> bool {
        let named = self.formula.objects();
        let owner = |a: &Id| *a == id || view.world.owner(*a) == Some(id);
        (self.subject.is_none() || named.is_empty() || named.iter().any(owner))
            && self.draw(&View { selected: Some(id), ..*view }).is_ok()
    }

    /// The axis it lies along, if it is one part of a vector, such as `v.x`.
    pub fn part(&self, view: &View) -> Option<usize> {
        self.formula.part(&Names { view: *view, variables: &Variables::new(), here: None })
    }

    /// Work it out for `view.selected`.
    pub fn draw(&self, view: &View) -> Result<Drawn, Error> {
        let formula = &self.formula;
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
        let from = match (axes, &self.subject) {
            (Some(o), _) if self.is_place && value.dim == Quantity::Position.dim() => o.anchor.clone(),
            (_, Some(who)) => who.anchor(&names)?,
            _ => {
                let nowhere = || Error::new("Select an object to draw this on.", formula.span());
                Anchor::At(view.selected.ok_or_else(nowhere)?)
            }
        };
        Ok(Drawn { value, from })
    }
}

/// What follows `vector` or `arrow ball1`.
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
