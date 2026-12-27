//! What it takes to draw a formula: which way a part of a vector points, where
//! the arrow belongs, and formulas that use other formulas by name.

use crate::error::Error;
use crate::eval::Source;
use crate::formula::{Formula, Kind, Node, Quantity, Span, Who, WhoKind};
use fs_core::{Id, V3};

/// Enough for vectors built from other vectors. Names that stand for formulas
/// can double in length at every step, so there must be an end.
const MOST_PARTS: usize = 600;

/// One place in a formula.
pub(crate) enum Place<'a> {
    Node(&'a mut Node),
    Who(&'a mut Who),
}

type Visit<'a> = &'a mut dyn FnMut(Place) -> Result<(), Error>;

/// The formula a name stands for, if any. The span is where the name is.
pub type Find<'a> = &'a mut dyn FnMut(&str, Span) -> Result<Option<Formula>, Error>;

impl Node {
    /// Visit every part, the inner ones first.
    pub(crate) fn walk(&mut self, f: Visit) -> Result<(), Error> {
        match &mut self.kind {
            Kind::Number(..) | Kind::Value(_) | Kind::Name(_) => {}
            Kind::Vector(parts) | Kind::Call(_, parts) => {
                parts.iter_mut().try_for_each(|n| n.walk(f))?;
            }
            Kind::Scaled(n, _) | Kind::Minus(n) | Kind::Component(n, _) | Kind::Arrow(n) => n.walk(f)?,
            Kind::Two(_, a, b) => {
                a.walk(f)?;
                b.walk(f)?;
            }
            Kind::Measure(_, who) => who.iter_mut().try_for_each(|w| w.walk(f))?,
            Kind::By(n, by) => {
                n.walk(f)?;
                by.who.walk(f)?;
            }
        }
        f(Place::Node(self))
    }

    /// The axis a number belongs to: `m*v.x` is a part along x, and `v.x^2` is
    /// along none.
    fn axis(&self) -> Result<Option<usize>, Error> {
        Ok(match &self.kind {
            Kind::Component(_, axis) => Some(*axis),
            Kind::Minus(n) | Kind::Scaled(n, _) | Kind::By(n, _) => n.axis()?,
            Kind::Two(sign, a, b) => match (sign, a.axis()?, b.axis()?) {
                ('+' | '-', Some(x), Some(y)) if x != y => {
                    let text = "These parts point in different directions, so their sum points in none. For \
                                a vector made of both, write them in a bracket, as in (v.x, v.y).";
                    return Err(Error::new(text, self.span.clone()));
                }
                ('+' | '-', x, y) => x.or(y),
                ('*', Some(x), None) | ('*', None, Some(x)) | ('/', Some(x), None) => Some(x),
                _ => None,
            },
            _ => None,
        })
    }

    /// Turn a number that belongs to this formula into a vector.
    pub(crate) fn along(&self, x: f64) -> Result<V3, Error> {
        match self.axis()? {
            Some(axis) => Ok([V3::X, V3::Y, V3::Z][axis] * x),
            None => Err(Error::new(
                "An arrow shows a vector, and this is a number. Take a part of a vector, as in v.x, or \
                 multiply by one, as in m*v.",
                self.span.clone(),
            )),
        }
    }
}

impl Who {
    fn walk(&mut self, f: Visit) -> Result<(), Error> {
        if let WhoKind::System(all) | WhoKind::Centre(all) = &mut self.kind {
            all.iter_mut().try_for_each(|w| w.walk(f))?;
        }
        f(Place::Who(self))
    }
}

impl Formula {
    /// A formula whose value is always a vector. `v.x` becomes the part of `v`
    /// along x.
    pub fn into_arrow(self) -> Self {
        let span = self.node.span.clone();
        Self { node: Node { kind: Kind::Arrow(Box::new(self.node)), span } }
    }

    /// Look up objects only, and leave other names as they are.
    pub fn bind_objects(mut self, source: &dyn Source) -> Result<Self, Error> {
        self.node.walk(&mut |place| match place {
            Place::Who(who) => who.find(source),
            Place::Node(_) => Ok(()),
        })?;
        Ok(self)
    }

    /// The same, but leave what is not there by its name, for another scene.
    pub fn bind_what_is_there(mut self, source: &dyn Source) -> Self {
        let done = self.node.walk(&mut |place| {
            if let Place::Who(who) = place {
                // An object that is missing is reported when it is measured.
                let _ = who.find(source);
            }
            Ok(())
        });
        done.expect("nothing is refused");
        self
    }

    /// Put formulas in the place of names. A mistake in one of them is reported
    /// where its name stands.
    pub fn with(mut self, find: Find) -> Result<Self, Error> {
        self.node.walk(&mut |place| {
            let Place::Node(node) = place else { return Ok(()) };
            let Kind::Name(name) = &node.kind else { return Ok(()) };
            let span = node.span.clone();
            let Some(mut found) = find(name, span.clone())? else { return Ok(()) };
            found.node.walk(&mut |inner| {
                match inner {
                    Place::Node(n) => n.span = span.clone(),
                    Place::Who(w) => w.span = span.clone(),
                }
                Ok(())
            })?;
            *node = found.node;
            Ok(())
        })?;
        let (mut parts, span) = (0, self.span());
        self.node.walk(&mut |_| {
            parts += 1;
            if parts > MOST_PARTS {
                Err(Error::new("This formula is too long.", span.clone()))
            } else {
                Ok(())
            }
        })?;
        Ok(self)
    }

    /// The text this was read from, with other words for its objects and for
    /// some of its names.
    pub fn reworded(
        &self,
        text: &str,
        object: &dyn Fn(Id) -> String,
        name: &dyn Fn(&str) -> Option<String>,
    ) -> String {
        let mut changes: Vec<(Span, String)> = vec![];
        let mut node = self.node.clone();
        let done = node.walk(&mut |place| {
            match place {
                Place::Who(Who { kind: WhoKind::Known(id), span }) => {
                    changes.push((span.clone(), object(*id)));
                }
                Place::Node(Node { kind: Kind::Name(n), span }) => {
                    changes.extend(name(n).map(|new| (span.clone(), new)));
                }
                _ => {}
            }
            Ok(())
        });
        done.expect("reading changes nothing");
        changes.sort_by_key(|c| c.0.start);
        let mut out = text.to_owned();
        for (span, new) in changes.into_iter().rev() {
            out.replace_range(span, &new);
        }
        out
    }

    /// Whether it asks for something of the selected object, as `v` does.
    pub fn needs_selected(&self) -> bool {
        self.measures().iter().any(|(q, who)| who.is_empty() && *q != Quantity::Time)
    }

    /// What it is about, if it names something. A vector counts before a number,
    /// so `m(Earth)*v(Ball)` is about the ball.
    pub fn subject(&self) -> Option<Who> {
        let all = self.measures();
        let first = |vector: bool| all.iter().find(|m| m.0.is_vector() == vector).and_then(|m| m.1.first());
        first(true).or(first(false)).cloned()
    }

    /// Whether it is a place and nothing else, so that its arrow starts where
    /// the place is measured from.
    pub fn is_place(&self) -> bool {
        let mut vectors = self.measures();
        vectors.retain(|m| m.0.is_vector());
        matches!(vectors.as_slice(), [(Quantity::Position, _)])
    }

    /// Every name in it that is not an object, such as a constant.
    pub fn names(&self) -> Vec<String> {
        let mut out = vec![];
        let done = self.node.clone().walk(&mut |place| {
            if let Place::Node(Node { kind: Kind::Name(name), .. }) = place {
                out.push(name.clone());
            }
            Ok(())
        });
        done.expect("reading changes nothing");
        out
    }

    /// Whether it names any object, there or not.
    pub fn names_objects(&self) -> bool {
        let mut any = false;
        let done = self.node.clone().walk(&mut |place| {
            any |= matches!(place, Place::Who(Who { kind: WhoKind::Known(_) | WhoKind::Named(_), .. }));
            Ok(())
        });
        done.expect("reading changes nothing");
        any
    }

    /// The axis of an arrow that is one part of a vector, such as `v.x`.
    pub fn part(&self, source: &dyn Source) -> Option<usize> {
        let Kind::Arrow(inner) = &self.node.kind else { return None };
        let inner = Formula { node: (**inner).clone() };
        inner.eval(source).ok()?.value.as_number()?;
        inner.node.axis().ok()?
    }

    /// Every object it names.
    pub fn objects(&self) -> Vec<Id> {
        let mut out = vec![];
        let done = self.node.clone().walk(&mut |place| {
            if let Place::Who(Who { kind: WhoKind::Known(id), .. }) = place {
                out.push(*id);
            }
            Ok(())
        });
        done.expect("reading changes nothing");
        out
    }

    fn measures(&self) -> Vec<(Quantity, Vec<Who>)> {
        let mut out = vec![];
        let done = self.node.clone().walk(&mut |place| {
            if let Place::Node(Node { kind: Kind::Measure(q, who), .. }) = place {
                out.push((*q, who.clone()));
            }
            Ok(())
        });
        done.expect("reading changes nothing");
        out
    }
}
