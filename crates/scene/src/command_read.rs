//! Reading the parts of one command.

use crate::Scene;
use crate::command_source::{Names, Variables, View, dim_of, show_list};
use fs_core::{Anchor, Axes, Id, Observer, System, V3};
use fs_expr::{Answer, Error, Formula, Parser, Source, Token, TokenKind, Unit, words};
use std::cell::RefCell;
use std::ops::Range;

pub(crate) type Out<T> = Result<T, Error>;

struct Setting {
    name: String,
    span: Range<usize>,
    values: Vec<Formula>,
}

/// One command: words first, then settings such as `-m 2 kg`.
pub(crate) struct Line<'a> {
    pub scene: &'a Scene,
    pub names: Names<'a>,
    pub words: Parser,
    settings: Vec<Setting>,
    /// Settings this command knows, collected as they are asked for.
    asked: RefCell<Vec<&'static str>>,
    /// SI is assumed only when a command states no unit at all.
    states_units: bool,
    verb: Range<usize>,
}

impl<'a> Line<'a> {
    pub fn new(
        text: &str,
        scene: &'a Scene,
        variables: &'a Variables,
        selected: Option<Id>,
        here: Option<V3>,
    ) -> Out<Self> {
        let tokens = words(text, true)?;
        let after_value = |t: &Token| matches!(t.kind, TokenKind::Number(..)) || t.is(')');
        let is_unit = |t: &Token| t.word().and_then(Unit::named).is_some();
        let states_units = tokens.windows(2).any(|w| after_value(&w[0]) && is_unit(&w[1]));
        let view = View { world: &scene.world, system: &scene.system, observer: &scene.view, selected };
        Ok(Self {
            scene,
            names: Names { view, variables, here },
            verb: tokens.first().map_or(0..0, |t| t.span.clone()),
            words: Parser::new(tokens, text.trim_end().len()),
            settings: vec![],
            asked: RefCell::default(),
            states_units,
        })
    }

    // ---- words ----------------------------------------------------------

    pub fn verb(&self) -> Range<usize> {
        self.verb.clone()
    }

    pub fn word(&mut self, what: &str) -> Out<(String, Range<usize>)> {
        let span = self.words.here();
        match self.words.advance().map(|t| t.kind) {
            Some(TokenKind::Word(w)) => Ok((w, span)),
            _ => Err(Error::new(format!("Expected {what}."), span)),
        }
    }

    pub fn text(&mut self, what: &str) -> Out<String> {
        let span = self.words.here();
        match self.words.advance().map(|t| t.kind) {
            Some(TokenKind::Text(t)) => Ok(t),
            _ => Err(Error::new(format!("Expected {what} in quotation marks."), span)),
        }
    }

    /// A name nothing has yet.
    pub fn new_name(&mut self) -> Out<String> {
        let span = self.words.here();
        let name = match self.words.advance().map(|t| t.kind) {
            Some(TokenKind::Word(w) | TokenKind::Text(w)) => w,
            _ => return Err(Error::new("Expected a name.", span)),
        };
        if name.trim().is_empty() || name.chars().any(char::is_control) {
            return Err(Error::new("A name needs at least one letter.", span));
        }
        if self.scene.world.find(&name).is_some() {
            return Err(Error::new(format!("There is already something called {name}."), span));
        }
        Ok(name)
    }

    /// Whether only settings, or nothing, are left.
    pub fn words_done(&self) -> bool {
        self.words.peek().is_none_or(|t| matches!(t.kind, TokenKind::Flag(_)))
    }

    pub fn object(&mut self) -> Out<Id> {
        self.words.who()?.id(&self.names)
    }

    pub fn body(&mut self) -> Out<Id> {
        let span = self.words.here();
        let id = self.object()?;
        if !self.scene.world.is_body(id) {
            let text = format!("{} is only a marker. This needs a body.", self.scene.world.name(id));
            return Err(Error::new(text, span));
        }
        Ok(id)
    }

    pub fn objects(&mut self) -> Out<Vec<Id>> {
        let mut out = vec![self.object()?];
        while self.words.take(',') {
            out.push(self.object()?);
        }
        Ok(out)
    }

    pub fn system(&mut self) -> Out<System> {
        let mut ids = vec![];
        loop {
            ids.extend_from_slice(self.words.who()?.system(&self.names)?.ids());
            if !self.words.take(',') {
                return Ok(System::new(ids));
            }
        }
    }

    pub fn observer(&mut self) -> Out<Observer> {
        self.words.observer()?.resolve(&self.names)
    }

    // ---- settings -------------------------------------------------------

    /// Read everything after the words. Call once, before asking for settings.
    pub fn read_settings(&mut self) -> Out<()> {
        while let Some(TokenKind::Flag(name)) = self.words.peek().map(|t| t.kind.clone()) {
            let span = self.words.here();
            self.words.advance();
            if self.words_done() {
                return Err(Error::new(format!("-{name} needs a value."), span));
            }
            if self.settings.iter().any(|s| s.name == name) {
                return Err(Error::new(format!("-{name} is given twice."), span));
            }
            let mut values = vec![self.words.formula()?];
            while self.words.take(',') {
                values.push(self.words.formula()?);
            }
            self.settings.push(Setting { name, span, values });
        }
        self.words.finish()
    }

    /// The values of a setting, if it was given.
    pub fn setting_list(&self, name: &'static str) -> Option<&[Formula]> {
        self.asked.borrow_mut().push(name);
        self.settings.iter().find(|s| s.name == name).map(|s| s.values.as_slice())
    }

    pub fn setting(&self, name: &'static str) -> Out<Option<&Formula>> {
        match self.setting_list(name) {
            None => Ok(None),
            Some([one]) => Ok(Some(one)),
            Some([_, second, ..]) => Err(Error::new(format!("-{name} takes one value."), second.span())),
            Some([]) => unreachable!("a setting has a value"),
        }
    }

    pub fn needed(&self, name: &'static str, what: &str) -> Out<&Formula> {
        let missing = || Error::new(format!("Say {what} with -{name}."), self.verb());
        self.setting(name)?.ok_or_else(missing)
    }

    /// Call after asking for every setting the command knows.
    pub fn no_other_settings(&self) -> Out<()> {
        let asked = self.asked.borrow();
        match self.settings.iter().find(|s| !asked.contains(&s.name.as_str())) {
            Some(s) => Err(Error::unknown("setting", &s.name, asked.iter().copied(), s.span.clone())),
            None => Ok(()),
        }
    }

    // ---- values ---------------------------------------------------------

    pub fn answer(&self, f: &Formula, unit: &str) -> Out<Answer> {
        let a = f.eval(&self.names)?;
        let wanted = dim_of(unit);
        let (nothing, stated) = (a.value.size() == 0.0, a.had_units || !self.states_units);
        let wrong = |text: String| Err(Error::new(text, f.span()));
        if !a.value.is_finite() {
            return wrong("This has no finite value.".into());
        }
        let missing =
            format!("This needs a unit, such as {unit}, because the command states units elsewhere.");
        if a.value.dim == wanted {
            // An angle has the dimension of a plain number, so ask for its unit.
            let unclear = unit == "rad" && f.is_bare_number() && !stated && !nothing;
            return if unclear { wrong(missing) } else { Ok(a) };
        }
        if a.value.dim.is_none() && !a.had_units {
            return if nothing || stated { Ok(a) } else { wrong(missing) };
        }
        let wanted = if unit.is_empty() { "a plain number".into() } else { format!("a value in {unit}") };
        wrong(format!("Expected {wanted}, but this is {}.", in_words(&a)))
    }

    pub fn number(&self, f: &Formula, unit: &str) -> Out<f64> {
        let not = || Error::new("Expected a number, not a vector.", f.span());
        self.answer(f, unit)?.value.as_number().ok_or_else(not)
    }

    pub fn vector(&self, f: &Formula, unit: &str) -> Out<V3> {
        let not = || Error::new("Expected a vector, such as (3, 4).", f.span());
        self.answer(f, unit)?.value.as_vector().ok_or_else(not)
    }

    /// A vector in the plane of the scene.
    pub fn flat(&self, f: &Formula, unit: &str) -> Out<V3> {
        let v = self.vector(f, unit)?;
        if v.z == 0.0 {
            Ok(v)
        } else {
            Err(Error::new("Scenes are flat for now, so the third component must be 0.", f.span()))
        }
    }

    pub fn number_if(&self, f: &Formula, unit: &str, fits: fn(f64) -> bool, must: &str) -> Out<f64> {
        let x = self.number(f, unit)?;
        if fits(x) { Ok(x) } else { Err(Error::new(format!("This must be {must}."), f.span())) }
    }

    pub fn positive(&self, f: &Formula, unit: &str) -> Out<f64> {
        self.number_if(f, unit, |x| x > 0.0, "more than 0")
    }

    /// Zero or more.
    pub fn amount(&self, f: &Formula, unit: &str) -> Out<f64> {
        self.number_if(f, unit, |x| x >= 0.0, "0 or more")
    }

    /// A whole number of at most a million.
    pub fn whole(&self, f: &Formula) -> Out<i64> {
        let fits = |x: f64| x == x.trunc() && x.abs() <= 1e6;
        self.number_if(f, "", fits, "a whole number of at most a million").map(|x| x as i64)
    }

    /// A vector and who it is relative to: the camera, if not said.
    pub fn placed(&self, f: &Formula, unit: &str) -> Out<(V3, Observer)> {
        let v = self.flat(f, unit)?;
        let (_, by) = f.clone().split_observer();
        let by = by.map_or_else(|| Ok(self.scene.view.clone()), |by| by.resolve(&self.names))?;
        if by.axes == Axes::Turning {
            let text = "This would be relative to turning axes. Add an observer that does not turn, such as \
                        @ Start.";
            return Err(Error::new(text, f.span()));
        }
        if let Anchor::At(id) = by.anchor
            && !self.names.exists(id)
        {
            return Err(Error::new("The camera's anchor is gone. Add @ and an observer.", f.span()));
        }
        Ok((v, by))
    }

    /// A vector relative to one object, for things that must hang on to it.
    pub fn placed_on(&self, f: &Formula, unit: &str) -> Out<(V3, Id)> {
        match self.placed(f, unit)? {
            (v, Observer { anchor: Anchor::At(id), .. }) => Ok((v, id)),
            (_, Observer { anchor: Anchor::CentreOfMass(s), .. }) => {
                let list = show_list(&self.scene.world, s.ids());
                Err(Error::new(format!("This needs one object after @, not cm({list})."), f.span()))
            }
        }
    }
}

fn in_words(a: &Answer) -> String {
    let d = a.value.dim;
    if d.is_none() { "a plain number".into() } else { format!("in {d}") }
}
