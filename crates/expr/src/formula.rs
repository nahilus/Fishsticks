//! A formula as it was understood, before anything is measured.

use crate::error::Error;
use crate::unit::{Dim, Unit};
use crate::value::Value;
use fs_core::Id;
use std::ops::Range;

pub(crate) type Span = Range<usize>;

/// A checked formula. Parse once, evaluate as often as needed.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    pub(crate) node: Node,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub kind: Kind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    /// A number as typed. The flag says whether it had a unit.
    Number(Value, bool),
    /// A variable, or a constant of nature.
    Name(String),
    Value(Value),
    Vector(Vec<Node>),
    /// A bracket with a unit behind it: (3, 4) m/s.
    Scaled(Box<Node>, Unit),
    Minus(Box<Node>),
    Two(char, Box<Node>, Box<Node>),
    Component(Box<Node>, usize),
    Call(Function, Vec<Node>),
    Measure(Quantity, Vec<Who>),
    By(Box<Node>, By),
}

/// Something that can be measured, or measured from.
#[derive(Clone, Debug, PartialEq)]
pub struct Who {
    pub(crate) kind: WhoKind,
    pub(crate) span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum WhoKind {
    Named(String),
    Known(Id),
    /// The system chosen in the scene.
    Chosen,
    Everything,
    System(Vec<Who>),
    /// The point, not the system.
    Centre(Vec<Who>),
}

/// The observer after an `@`.
#[derive(Clone, Debug, PartialEq)]
pub struct By {
    pub(crate) who: Who,
    pub(crate) turning: bool,
}

macro_rules! table {
    ($(#[$meta:meta])* $name:ident { $($item:ident = $text:literal),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($item),* }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$item),*];
            /// How it is typed.
            pub fn symbol(self) -> &'static str {
                match self { $($name::$item => $text),* }
            }
            pub fn from_symbol(text: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|x| x.symbol() == text)
            }
        }
    };
}

table! {
    /// What can be measured.
    Quantity {
        Position = "r",
        Velocity = "v",
        Acceleration = "a",
        Momentum = "p",
        Force = "F",
        Kinetic = "K",
        Potential = "U",
        AngularMomentum = "L",
        Angle = "angle",
        AngularVelocity = "omega",
        Mass = "m",
        Charge = "q",
        Inertia = "I",
        Radius = "radius",
        Heat = "heat",
        ProperTime = "tau",
        Time = "t",
    }
}

table! {
    Function {
        Sqrt = "sqrt",
        Cbrt = "cbrt",
        Abs = "abs",
        Sin = "sin",
        Cos = "cos",
        Tan = "tan",
        Asin = "asin",
        Acos = "acos",
        Atan = "atan",
        Atan2 = "atan2",
        Exp = "exp",
        Ln = "ln",
        Dot = "dot",
        Cross = "cross",
        Unit = "unit",
        Turn = "turn",
        Min = "min",
        Max = "max",
        Mod = "mod",
        Rem = "rem",
        Floor = "floor",
    }
}

impl Quantity {
    pub fn dim(self) -> Dim {
        use Quantity as Q;
        Dim(match self {
            Q::Position | Q::Radius => [1, 0, 0, 0, 0, 0],
            Q::Velocity => [1, 0, -1, 0, 0, 0],
            Q::Acceleration => [1, 0, -2, 0, 0, 0],
            Q::Momentum => [1, 1, -1, 0, 0, 0],
            Q::Force => [1, 1, -2, 0, 0, 0],
            Q::Kinetic | Q::Potential | Q::Heat => [2, 1, -2, 0, 0, 0],
            Q::AngularMomentum => [2, 1, -1, 0, 0, 0],
            Q::Angle => [0; 6],
            Q::AngularVelocity => [0, 0, -1, 0, 0, 0],
            Q::Mass => [0, 1, 0, 0, 0, 0],
            Q::Charge => [0, 0, 1, 1, 0, 0],
            Q::Inertia => [2, 1, 0, 0, 0, 0],
            Q::ProperTime | Q::Time => [0, 0, 1, 0, 0, 0],
        })
    }

    /// Whether two observers can disagree about it.
    pub fn depends_on_observer(self) -> bool {
        use Quantity as Q;
        !matches!(self, Q::Mass | Q::Charge | Q::Inertia | Q::Radius | Q::Heat | Q::ProperTime | Q::Potential)
    }

    /// Of one thing measured by another when two are named, as in r(ball, bat).
    pub(crate) fn takes_a_pair(self) -> bool {
        use Quantity as Q;
        matches!(self, Q::Position | Q::Velocity | Q::Acceleration | Q::Force)
    }

    /// Whether it means anything for a whole system.
    pub(crate) fn of_a_system(self) -> bool {
        use Quantity as Q;
        !matches!(
            self,
            Q::Angle | Q::AngularVelocity | Q::Inertia | Q::Radius | Q::ProperTime | Q::Force | Q::Time
        )
    }
}

impl Formula {
    /// Look up every object by name now, so that evaluating is quick and
    /// survives renaming. Unknown names are reported here.
    pub fn bind(mut self, source: &dyn crate::Source) -> Result<Self, Error> {
        self.node.bind(source)?;
        Ok(self)
    }

    /// A single number as typed, without a unit.
    pub fn is_bare_number(&self) -> bool {
        let mut n = &self.node;
        while let Kind::Minus(inner) = &n.kind {
            n = inner;
        }
        matches!(n.kind, Kind::Number(_, false))
    }

    pub fn span(&self) -> Range<usize> {
        self.node.span.clone()
    }

    /// Take off an outermost `@ observer`, for commands in which it says what
    /// a new value is relative to.
    pub fn split_observer(self) -> (Formula, Option<By>) {
        match self.node.kind {
            Kind::By(_, ref by) => {
                let by = by.clone();
                (self, Some(by))
            }
            _ => (self, None),
        }
    }
}

impl Node {
    fn bind(&mut self, source: &dyn crate::Source) -> Result<(), Error> {
        match &mut self.kind {
            Kind::Number(..) | Kind::Value(_) => {}
            Kind::Name(name) => {
                if let Some(v) = source.variable(name) {
                    self.kind = Kind::Value(v);
                } else if source.constant(name).is_none() {
                    return Err(crate::eval::unknown_name(name, source, self.span.clone()));
                }
            }
            Kind::Vector(parts) | Kind::Call(_, parts) => {
                parts.iter_mut().try_for_each(|n| n.bind(source))?;
            }
            Kind::Scaled(n, _) | Kind::Minus(n) | Kind::Component(n, _) => n.bind(source)?,
            Kind::Two(_, a, b) => {
                a.bind(source)?;
                b.bind(source)?;
            }
            Kind::Measure(_, who) => who.iter_mut().try_for_each(|w| w.bind(source))?,
            Kind::By(n, by) => {
                n.bind(source)?;
                by.who.bind(source)?;
            }
        }
        Ok(())
    }
}

impl Who {
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    fn bind(&mut self, source: &dyn crate::Source) -> Result<(), Error> {
        match &mut self.kind {
            WhoKind::Named(_) => self.kind = WhoKind::Known(self.id(source)?),
            WhoKind::System(all) | WhoKind::Centre(all) => {
                all.iter_mut().try_for_each(|w| w.bind(source))?;
            }
            _ => {}
        }
        Ok(())
    }
}
