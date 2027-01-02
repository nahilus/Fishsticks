//! What the words in a formula mean in a world of bodies.

use fs_bodies::World;
use fs_core::math::{PI, turn};
use fs_core::{Anchor, Constants, Id, Observer, Spacetime, System, V3};
use fs_expr::{Answer, Data, Dim, Error, Quantity, Source, Unit, Value};
use std::collections::BTreeMap;

pub(crate) type Variables = BTreeMap<String, Value>;

/// Where a formula is evaluated: which moment, and what its short words mean.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub world: &'a World,
    /// What `system` means.
    pub system: &'a System,
    /// Who measures when the formula does not say.
    pub observer: &'a Observer,
    /// What `v` means on its own.
    pub selected: Option<Id>,
}

/// A formula whose objects have been found and whose units fit together. Parse
/// once, then evaluate at any moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Formula(fs_expr::Formula);

impl Formula {
    pub fn parse(text: &str, world: &World) -> Result<Self, Error> {
        Self::check(fs_expr::Formula::parse(text)?, world, &Variables::new())
    }

    pub(crate) fn check(
        formula: fs_expr::Formula,
        world: &World,
        variables: &Variables,
    ) -> Result<Self, Error> {
        let (system, observer) = (world.everything(), World::START.into());
        let selected = world.body_ids().next();
        let view = View { world, system: &system, observer: &observer, selected };
        let formula = formula.bind(&Names { view, variables, here: None })?;
        // Evaluating once finds every mistake in units. An empty world has
        // nothing to evaluate it on.
        if selected.is_some() {
            formula.eval(&Names { view, variables, here: None })?;
        }
        Ok(Self(formula))
    }

    pub fn value(&self, view: &View) -> Result<Value, Error> {
        self.answer(view).map(|a| a.value)
    }

    /// The value and who measured it.
    pub fn answer(&self, view: &View) -> Result<Answer, Error> {
        self.0.eval(&Names { view: *view, variables: &Variables::new(), here: None })
    }
}

pub(crate) struct Names<'a> {
    pub view: View<'a>,
    pub variables: &'a Variables,
    /// The pointer, relative to the observer.
    pub here: Option<V3>,
}

const METRE: Dim = Dim([1, 0, 0, 0, 0, 0]);

/// The constants of nature a scene can change: name, unit, and where it is kept.
type Place = fn(&mut Constants) -> &mut f64;
pub(crate) const CONSTANTS: [(&str, &str, Place); 5] = [
    ("G", "N m^2/kg^2", |k| &mut k.g),
    ("c", "m/s", |k| &mut k.c),
    ("h", "J s", |k| &mut k.h),
    ("e", "C", |k| &mut k.e),
    ("kB", "J/K", |k| &mut k.k_b),
];

pub(crate) fn dim_of(unit: &str) -> Dim {
    Unit::parse(unit).expect("units in the code are valid").dim
}

impl Source for Names<'_> {
    fn find(&self, name: &str) -> Option<Id> {
        self.view.world.find(name)
    }

    fn exists(&self, id: Id) -> bool {
        self.view.world.anchors().any(|a| a == id)
    }

    fn is_body(&self, id: Id) -> bool {
        self.view.world.is_body(id)
    }

    fn names(&self) -> Vec<String> {
        let w = self.view.world;
        w.anchors().map(|id| w.name(id).to_string()).collect()
    }

    fn variable(&self, name: &str) -> Option<Value> {
        if name == "here" {
            return self.here.map(|v| Value::vector(v, METRE));
        }
        self.variables.get(name).copied()
    }

    fn variables(&self) -> Vec<String> {
        self.variables.keys().cloned().collect()
    }

    fn constant(&self, name: &str) -> Option<Value> {
        if name == "pi" {
            return Some(Value::number(PI, Dim::NONE));
        }
        let (_, unit, place) = CONSTANTS.iter().find(|c| c.0 == name)?;
        Some(Value::number(*place(&mut self.view.world.constants().clone()), dim_of(unit)))
    }

    fn selected(&self) -> Option<Id> {
        self.view.selected
    }

    fn system(&self) -> System {
        self.view.system.clone()
    }

    fn everything(&self) -> System {
        self.view.world.everything()
    }

    fn observer(&self) -> Observer {
        self.view.observer.clone()
    }

    fn measure(&self, what: Quantity, of: &Anchor, by: &Observer) -> Result<Data, String> {
        use Data::{Number, Vector};
        use Quantity as Q;
        let w = self.view.world;
        let (of, by) = (of.clone(), by.clone());
        let members = || match &of {
            Anchor::At(id) => vec![*id],
            Anchor::CentreOfMass(s) => s.ids().to_vec(),
        };
        let one = || match &of {
            Anchor::At(id) => Ok(*id),
            Anchor::CentreOfMass(_) => Err("This belongs to one object at a time.".to_string()),
        };
        let fast = w.spacetime() != Spacetime::Galilean;
        Ok(match what {
            Q::Position => Vector(w.position(of).by(by).value),
            Q::Velocity => Vector(w.velocity(of).by(by).value),
            Q::Acceleration if fast => {
                return Err(
                    "Acceleration for a chosen observer is not worked out in Minkowski scenes yet.".into()
                );
            }
            Q::Acceleration => Vector(w.acceleration(of).by(by).value),
            Q::Momentum => Vector(w.momentum(of).by(by).value),
            Q::Force => Vector(self.force(one()?, None, &by)?),
            Q::Kinetic => Number(w.kinetic_energy(of).by(by).value),
            Q::Potential => {
                let system = System::new(members());
                if system != w.everything() {
                    return Err(
                        "Potential energy is shared between bodies, so it is known only for the whole \
                                scene: U(everything)."
                            .into(),
                    );
                }
                let stored = w.forces().iter().filter(|f| f.has_potential(w.spacetime()));
                Number(stored.map(|f| f.potential(w)).sum())
            }
            Q::AngularMomentum => Number(w.angular_momentum(of).by(by).value),
            Q::Angle => Number(w.angle(one()?).by(by).value),
            Q::AngularVelocity => Number(w.angular_velocity(one()?).by(by).value),
            Q::Mass => Number(members().iter().map(|&id| w.mass(id)).sum()),
            Q::Charge => Number(members().iter().map(|&id| w.charge(id)).sum()),
            Q::Inertia => Number(w.inertia(one()?)),
            Q::Radius => {
                Number(w.solid(one()?).round().ok_or("Only round things have a radius.".to_string())?)
            }
            Q::Heat => Number(members().iter().map(|&id| w.internal_energy(id)).sum()),
            Q::ProperTime => Number(w.proper_time(one()?)),
            Q::Time => Number(w.clock(&by)),
        })
    }

    fn force(&self, on: Id, from: Option<Id>, by: &Observer) -> Result<V3, String> {
        let w = self.view.world;
        if w.spacetime() != Spacetime::Galilean {
            return Err("Force for a chosen observer is not worked out in Minkowski scenes yet.".into());
        }
        let from =
            from.map(|f| w.owner(f).ok_or("A free marker exerts no force.".to_string())).transpose()?;
        let chosen = w.forces_on(on).into_iter().filter(|f| from.is_none() || f.by == from);
        Ok(turn(chosen.fold(V3::ZERO, |s, f| s + f.force), -w.axes_angle(by)))
    }
}

/// The value with its unit and observer, as a person reads it.
pub(crate) fn describe(answer: &Answer, world: &World) -> String {
    let by: Vec<String> = answer.by.iter().map(|o| show_observer(world, o)).collect();
    let camera = if answer.assumed { " (the camera)" } else { "" };
    match by.as_slice() {
        [] => format!("{}", answer.value),
        [one] => format!("{} relative to {one}{camera}", answer.value),
        many => format!("{} using {}{camera}", answer.value, many.join(" and ")),
    }
}

/// Words that some command takes where a name could also stand.
const TAKEN: [&str; 5] = ["force", "grip", "nothing", "steps", "uniform"];

/// A name as it can be typed: in quotes unless it is one plain word.
pub(crate) fn show_text(name: &str) -> String {
    let plain = matches!(fs_expr::words(name, false).as_deref(),
        Ok([t]) if t.word() == Some(name) && !fs_expr::is_reserved(name) && !TAKEN.contains(&name));
    if plain { name.into() } else { format!("\"{name}\"") }
}

pub(crate) fn show_name(world: &World, id: Id) -> String {
    show_text(world.name(id))
}

pub(crate) fn show_list(world: &World, ids: &[Id]) -> String {
    ids.iter().map(|&id| show_name(world, id)).collect::<Vec<_>>().join(", ")
}

pub(crate) fn show_observer(world: &World, by: &Observer) -> String {
    match (&by.anchor, by.axes) {
        (Anchor::At(id), fs_core::Axes::Fixed) => show_name(world, *id),
        (Anchor::At(id), fs_core::Axes::Turning) => format!("turning({})", show_name(world, *id)),
        (Anchor::CentreOfMass(s), _) => format!("cm({})", show_list(world, s.ids())),
    }
}

/// A number or vector, exactly, with the unit it is stored in.
pub(crate) fn show(data: impl Into<Shown>, unit: &str) -> String {
    let value = match data.into() {
        Shown(Data::Number(x)) => Value::number(x, Dim::NONE),
        Shown(Data::Vector(v)) => Value::vector(v, Dim::NONE),
    };
    if unit.is_empty() { value.to_string() } else { format!("{value} {unit}") }
}

pub(crate) struct Shown(Data);

impl From<f64> for Shown {
    fn from(x: f64) -> Self {
        Self(Data::Number(x))
    }
}

impl From<V3> for Shown {
    fn from(v: V3) -> Self {
        Self(Data::Vector(v))
    }
}
