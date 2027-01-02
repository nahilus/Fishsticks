//! Evaluating a formula, checking units on the way.

use crate::error::Error;
use crate::formula::{By, Formula, Function, Kind, Node, Quantity, Span, Who, WhoKind};
use crate::unit::Dim;
use crate::value::{Data, Value};
use fs_core::math::{self, turn};
use fs_core::{Anchor, Id, Observer, System, V3, v3};

/// Whatever holds the objects. Implemented by `fs-scene` for its worlds.
pub trait Source {
    fn find(&self, name: &str) -> Option<Id>;
    /// Whether it exists here and now. A past or edited world may lack it.
    fn exists(&self, id: Id) -> bool;
    fn is_body(&self, id: Id) -> bool;
    fn names(&self) -> Vec<String>;
    fn variable(&self, name: &str) -> Option<Value>;
    fn variables(&self) -> Vec<String>;
    /// A constant of nature, as this scene has it.
    fn constant(&self, name: &str) -> Option<Value>;
    fn selected(&self) -> Option<Id>;
    fn system(&self) -> System;
    fn everything(&self) -> System;
    /// Who measures when a formula does not say. In the app, the camera.
    fn observer(&self) -> Observer;
    /// Number or vector in SI units. The caller has checked that `of` exists.
    fn measure(&self, what: Quantity, of: &Anchor, by: &Observer) -> Result<Data, String>;
    /// The force on a body, in total or from one other.
    fn force(&self, on: Id, from: Option<Id>, by: &Observer) -> Result<V3, String>;
}

/// A value, and who measured it.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub value: Value,
    /// Every observer it depends on. Empty if all observers agree.
    pub by: Vec<Observer>,
    /// Every observer whose axes a vector in it was measured along.
    pub axes: Vec<Observer>,
    /// The formula did not name its observer, so the source's was used.
    pub assumed: bool,
    /// Something with a unit went into it, so a missing unit is no oversight.
    pub had_units: bool,
}

struct Run<'a> {
    source: &'a dyn Source,
    by: Vec<Observer>,
    axes: Vec<Observer>,
    assumed: bool,
    had_units: bool,
}

type Out<T = Value> = Result<T, Error>;

impl Formula {
    pub fn eval(&self, source: &dyn Source) -> Out<Answer> {
        let mut run = Run { source, by: vec![], axes: vec![], assumed: false, had_units: false };
        let value = run.value(&self.node, None)?;
        Ok(Answer { value, by: run.by, axes: run.axes, assumed: run.assumed, had_units: run.had_units })
    }
}

impl By {
    pub fn resolve(&self, source: &dyn Source) -> Out<Observer> {
        let anchor = self.who.anchor(source)?;
        match (&anchor, self.turning) {
            (Anchor::At(id), true) => Ok(Observer::turning_with(*id)),
            (_, true) => Err(Error::new("A centre of mass has no axes that could turn.", self.who.span())),
            _ => Ok(Observer { anchor, axes: fs_core::Axes::Fixed }),
        }
    }
}

impl Who {
    /// The one object this names.
    pub fn id(&self, source: &dyn Source) -> Out<Id> {
        match &self.kind {
            WhoKind::Named(name) => source.find(name).ok_or_else(|| {
                let names = source.names();
                Error::unknown("object", name, names.iter().map(String::as_str), self.span())
            }),
            WhoKind::Known(id) if source.exists(*id) => Ok(*id),
            WhoKind::Known(_) => Err(Error::new("This object is not in the scene.", self.span())),
            _ => Err(Error::new("This must be a single object.", self.span())),
        }
    }

    pub fn anchor(&self, source: &dyn Source) -> Out<Anchor> {
        match &self.kind {
            WhoKind::Named(_) | WhoKind::Known(_) => Ok(Anchor::At(self.id(source)?)),
            _ => Ok(Anchor::CentreOfMass(self.system(source)?)),
        }
    }

    /// The bodies this names. Never empty.
    pub fn system(&self, source: &dyn Source) -> Out<System> {
        let system = match &self.kind {
            WhoKind::Named(_) | WhoKind::Known(_) => {
                let id = self.id(source)?;
                if !source.is_body(id) {
                    return Err(Error::new("A system is made of bodies, and this has no mass.", self.span()));
                }
                System::new([id])
            }
            WhoKind::Chosen => source.system(),
            WhoKind::Everything => source.everything(),
            WhoKind::System(all) | WhoKind::Centre(all) => join(all, source)?,
        };
        if system.is_empty() {
            return Err(Error::new("This system has no bodies.", self.span()));
        }
        if !system.ids().iter().all(|&id| source.exists(id) && source.is_body(id)) {
            return Err(Error::new("Part of this system is not in the scene.", self.span()));
        }
        Ok(system)
    }
}

fn join(all: &[Who], source: &dyn Source) -> Out<System> {
    let mut ids = vec![];
    for w in all {
        ids.extend_from_slice(w.system(source)?.ids());
    }
    Ok(System::new(ids))
}

pub(crate) fn unknown_name(name: &str, source: &dyn Source, span: Span) -> Error {
    if source.find(name).is_some() {
        return Error::new(format!("{name} is an object. Say what to measure, as in r({name})."), span);
    }
    if crate::Unit::named(name).is_some() {
        let text =
            format!("{name} is a unit. It belongs right after a number, as in 3 {name} or 3 m/{name}.");
        return Error::new(text, span);
    }
    let variables = source.variables();
    let known = Quantity::ALL.iter().map(|q| q.symbol());
    Error::unknown("quantity or variable", name, known.chain(variables.iter().map(String::as_str)), span)
}

impl Run<'_> {
    fn value(&mut self, node: &Node, by: Option<&Observer>) -> Out {
        let value = match &node.kind {
            Kind::Number(v, unit) => {
                self.had_units |= unit;
                *v
            }
            Kind::Value(v) => *v,
            // The pointer's place was read off by the default observer only.
            Kind::Name(name) if name == "here" => {
                let mine = self.source.observer();
                if by.is_some_and(|by| *by != mine) {
                    let text = "here is measured by the camera, so it cannot be given to another observer.";
                    return Err(Error::new(text, node.span.clone()));
                }
                self.observer(None, &node.span)?;
                let known = self.source.variable(name);
                known.ok_or_else(|| {
                    Error::new("There is no pointer to say where here is.", node.span.clone())
                })?
            }
            Kind::Name(name) => self
                .source
                .variable(name)
                .or_else(|| self.source.constant(name))
                .ok_or_else(|| unknown_name(name, self.source, node.span.clone()))?,
            Kind::Vector(parts) => self.vector(parts, by)?,
            Kind::Scaled(inner, unit) => {
                let v = self.value(inner, by)?;
                if !v.dim.is_none() {
                    let text = format!("This already has a unit: {}.", v.dim);
                    return Err(Error::new(text, node.span.clone()));
                }
                self.had_units = true;
                match v.data {
                    Data::Number(x) => Value::number(unit.to_si(x), unit.dim),
                    Data::Vector(v) => {
                        Value::vector(v3(unit.to_si(v.x), unit.to_si(v.y), unit.to_si(v.z)), unit.dim)
                    }
                }
            }
            Kind::Minus(inner) => {
                let v = self.value(inner, by)?;
                match v.data {
                    Data::Number(x) => Value::number(-x, v.dim),
                    Data::Vector(x) => Value::vector(-x, v.dim),
                }
            }
            Kind::Two(sign, a, b) => {
                let (x, y) = (self.value(a, by)?, self.value(b, by)?);
                combine(*sign, x, y).map_err(|m| Error::new(m, node.span.clone()))?
            }
            Kind::Component(inner, axis) => {
                let v = self.value(inner, by)?;
                let Some(x) = v.as_vector() else {
                    return Err(Error::new("Only a vector has components.", inner.span.clone()));
                };
                Value::number(x[*axis], v.dim)
            }
            Kind::Call(f, args) => {
                let values = args.iter().map(|a| self.value(a, by)).collect::<Out<Vec<_>>>()?;
                call(*f, &values).map_err(|m| Error::new(m, node.span.clone()))?
            }
            Kind::Measure(what, who) => self.measure(*what, who, by, &node.span)?,
            Kind::By(inner, by) => {
                let by = by.resolve(self.source)?;
                self.value(inner, Some(&by))?
            }
            Kind::Arrow(inner) => {
                let v = self.value(inner, by)?;
                match v.data {
                    Data::Number(x) => Value::vector(inner.along(x)?, v.dim),
                    Data::Vector(_) => v,
                }
            }
        };
        self.had_units |= !value.dim.is_none();
        Ok(value)
    }

    fn vector(&mut self, parts: &[Node], by: Option<&Observer>) -> Out {
        let mut out = [0.0; 3];
        let mut dim: Option<Dim> = None;
        for (slot, part) in out.iter_mut().zip(parts) {
            let v = self.value(part, by)?;
            let Some(x) = v.as_number() else {
                return Err(Error::new("A component must be a number.", part.span.clone()));
            };
            *slot = x;
            // Nothing is nothing in any unit, so (0, 5 m) is clear.
            if matches!(part.kind, Kind::Number(z, false) if z.as_number() == Some(0.0)) {
                continue;
            }
            if let Some(d) = dim.filter(|&d| d != v.dim) {
                let text = format!("Components differ in unit: {} and {}.", d.describe(), v.dim.describe());
                return Err(Error::new(text, part.span.clone()));
            }
            dim = Some(v.dim);
        }
        Ok(Value::vector(V3::from_array(out), dim.unwrap_or(Dim::NONE)))
    }

    fn observer(&mut self, given: Option<&Observer>, span: &Span) -> Out<Observer> {
        self.assumed |= given.is_none();
        let by = given.cloned().unwrap_or_else(|| self.source.observer());
        let there = match &by.anchor {
            Anchor::At(id) => self.source.exists(*id),
            Anchor::CentreOfMass(s) => !s.is_empty() && s.ids().iter().all(|&id| self.source.exists(id)),
        };
        if !there {
            return Err(Error::new("The observer is not in the scene.", span.clone()));
        }
        if !self.by.contains(&by) {
            self.by.push(by.clone());
        }
        Ok(by)
    }

    fn along_axes_of(&mut self, by: &Observer) {
        if !self.axes.contains(by) {
            self.axes.push(by.clone());
        }
    }

    fn measure(&mut self, what: Quantity, who: &[Who], by: Option<&Observer>, span: &Span) -> Out {
        let wrong = |text: String| Error::new(text, span.clone());
        let source = self.source;
        let name = what.symbol();
        if what == Quantity::Time {
            let by = self.observer(by, span)?;
            let data = source.measure(what, &by.anchor, &by).map_err(wrong)?;
            return Ok(Value { data, dim: what.dim() });
        }
        if what.takes_a_pair() && who.len() > 2 {
            return Err(wrong(format!("{name} takes one object, or two to compare.")));
        }
        if !what.of_a_system() && who.len() > 1 && !what.takes_a_pair() {
            return Err(wrong(format!("{name} belongs to one object at a time.")));
        }
        if let Some(point) = who.iter().find(|w| matches!(w.kind, WhoKind::Centre(_)))
            && !matches!(what, Quantity::Position | Quantity::Velocity | Quantity::Acceleration)
        {
            let text = "A centre of mass is only a point. For the whole system write system(…).";
            return Err(Error::new(text, point.span()));
        }
        let of = match who {
            [] => Anchor::At(
                source
                    .selected()
                    .filter(|&id| source.exists(id))
                    .ok_or_else(|| wrong(format!("Nothing is selected, so say of what: {name}(object).")))?,
            ),
            [one] => one.anchor(source)?,
            [one, _] if what.takes_a_pair() => one.anchor(source)?,
            all => Anchor::CentreOfMass(join(all, source)?),
        };
        let single = match of {
            Anchor::At(id) => Some(id),
            Anchor::CentreOfMass(_) => None,
        };
        if single.is_none() && !what.of_a_system() {
            return Err(wrong(format!("{name} belongs to one object at a time.")));
        }
        let place = matches!(
            what,
            Quantity::Position
                | Quantity::Velocity
                | Quantity::Acceleration
                | Quantity::Angle
                | Quantity::AngularVelocity
        );
        if !place && single.is_some_and(|id| !source.is_body(id)) {
            return Err(wrong(format!("{name} needs a body, and this has no mass.")));
        }
        let data = match (what, who) {
            (Quantity::Force, _) => {
                let from = who.get(1).map(|w| w.id(source)).transpose()?;
                let by = self.observer(by, span)?;
                self.along_axes_of(&by);
                source.force(single.expect("checked above"), from, &by).map(Data::Vector)
            }
            // Measured by the second object, so nobody else is needed.
            (_, [_, second]) if what.takes_a_pair() => {
                let by = Observer { anchor: second.anchor(source)?, axes: fs_core::Axes::Fixed };
                self.along_axes_of(&by);
                source.measure(what, &of, &by)
            }
            _ if what.depends_on_observer() => {
                let by = self.observer(by, span)?;
                if what.is_vector() {
                    self.along_axes_of(&by);
                }
                source.measure(what, &of, &by)
            }
            _ => source.measure(what, &of, &source.observer()),
        };
        Ok(Value { data: data.map_err(wrong)?, dim: what.dim() })
    }
}

fn combine(sign: char, a: Value, b: Value) -> Result<Value, String> {
    use Data::{Number, Vector};
    let too_large = || "This unit has too large a power.".to_string();
    match sign {
        '+' | '-' => {
            if a.dim != b.dim {
                let word = if sign == '+' { "add" } else { "subtract" };
                return Err(format!("Cannot {word} {} and {}.", a.dim.describe(), b.dim.describe()));
            }
            let data = match (a.data, b.data) {
                (Number(x), Number(y)) => Number(if sign == '+' { x + y } else { x - y }),
                (Vector(x), Vector(y)) => Vector(if sign == '+' { x + y } else { x - y }),
                _ => return Err("A vector and a number cannot be added.".into()),
            };
            Ok(Value { data, dim: a.dim })
        }
        '*' => {
            let data = match (a.data, b.data) {
                (Number(x), Number(y)) => Number(x * y),
                (Number(x), Vector(y)) => Vector(y * x),
                (Vector(x), Number(y)) => Vector(x * y),
                _ => return Err("Two vectors: write dot(a, b) or cross(a, b).".into()),
            };
            Ok(Value { data, dim: a.dim.times(b.dim, 1).ok_or_else(too_large)? })
        }
        '/' => {
            let data = match (a.data, b.data) {
                (Number(x), Number(y)) => Number(x / y),
                (Vector(x), Number(y)) => Vector(x / y),
                _ => return Err("Nothing can be divided by a vector.".into()),
            };
            Ok(Value { data, dim: a.dim.times(b.dim, -1).ok_or_else(too_large)? })
        }
        _ => {
            let Some(n) = b.as_number().filter(|_| b.dim.is_none()) else {
                return Err("A power must be a plain number.".into());
            };
            let base = match a.data {
                Number(x) => x,
                // v^2 means v·v, as in ½mv².
                Vector(v) if n == 2.0 => {
                    return Ok(Value::number(v.length_squared(), a.dim.power(2.0).ok_or_else(too_large)?));
                }
                Vector(_) => return Err("A vector can only be squared.".into()),
            };
            let x = if n == 2.0 { base * base } else { math::pow(base, n) };
            let dim = a.dim.power(n).ok_or_else(|| format!("{} cannot be raised to this power.", a.dim))?;
            Ok(Value::number(x, dim))
        }
    }
}

fn call(f: Function, args: &[Value]) -> Result<Value, String> {
    use Function as F;
    let name = f.symbol();
    let count = match f {
        F::Atan2 | F::Dot | F::Cross | F::Turn | F::Min | F::Max | F::Mod | F::Rem => 2,
        _ => 1,
    };
    if args.len() != count {
        return Err(format!("{name} takes {}.", if count == 1 { "one value" } else { "two values" }));
    }
    let a = args[0];
    let number = |v: Value| v.as_number().ok_or_else(|| format!("{name} needs a number, not a vector."));
    let vector = |v: Value| v.as_vector().ok_or_else(|| format!("{name} needs a vector."));
    let plain = |v: Value| match number(v)? {
        x if v.dim.is_none() => Ok(x),
        _ => Err(format!("{name} needs a plain number or an angle, not {}.", v.dim)),
    };
    let same = || {
        let b = args[1];
        if a.dim != b.dim {
            return Err(format!("{name} compares {} with {}.", a.dim.describe(), b.dim.describe()));
        }
        Ok((number(a)?, number(b)?))
    };
    let of_plain = |g: fn(f64) -> f64| Ok(Value::number(g(plain(a)?), Dim::NONE));
    match f {
        F::Sqrt => {
            let dim = a.dim.power(0.5).ok_or_else(|| format!("{} has no square root.", a.dim))?;
            Ok(Value::number(number(a)?.sqrt(), dim))
        }
        F::Cbrt => {
            let whole = a.dim.0.iter().all(|n| n % 3 == 0);
            let dim = Dim(a.dim.0.map(|n| n / 3));
            if whole {
                Ok(Value::number(math::cbrt(number(a)?), dim))
            } else {
                Err(format!("{} has no cube root.", a.dim))
            }
        }
        F::Abs => Ok(Value::number(a.size(), a.dim)),
        F::Sin => of_plain(math::sin),
        F::Cos => of_plain(math::cos),
        F::Tan => of_plain(math::tan),
        F::Asin => of_plain(math::asin),
        F::Acos => of_plain(math::acos),
        F::Atan => of_plain(math::atan),
        F::Exp => of_plain(math::exp),
        F::Ln => of_plain(math::ln),
        F::Floor => of_plain(f64::floor),
        F::Atan2 => same().map(|(y, x)| Value::number(math::atan2(y, x), Dim::NONE)),
        F::Min => same().map(|(x, y)| Value::number(x.min(y), a.dim)),
        F::Max => same().map(|(x, y)| Value::number(x.max(y), a.dim)),
        F::Mod => same().map(|(x, y)| Value::number(x.rem_euclid(y), a.dim)),
        F::Rem => same().map(|(x, y)| Value::number(x % y, a.dim)),
        F::Dot | F::Cross => {
            let (x, y) = (vector(a)?, vector(args[1])?);
            let dim = a.dim.times(args[1].dim, 1).ok_or("This unit has too large a power.")?;
            Ok(if f == F::Dot { Value::number(x.dot(y), dim) } else { Value::vector(x.cross(y), dim) })
        }
        F::Unit => {
            let v = vector(a)?;
            Ok(Value::vector(v / v.length(), Dim::NONE))
        }
        F::Turn => Ok(Value::vector(turn(vector(a)?, plain(args[1])?), a.dim)),
    }
}
