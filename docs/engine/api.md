# Interfaces

A sketch to agree the shapes, not final code. Crate layout is in [structure.md](../structure.md).

## Quantities always name their observer

```rust
/// A vector measured by someone. There is no public way to make one
/// without an observer.
pub struct Measured<V> {
    pub value: V,
    pub of: Subject,         // body, point, system or event
    pub by: ObserverId,      // anchor, axes and clock
    pub at: Instant,         // the observer's own time
}

world.position(ball).by(ground)
world.velocity(ball).by(train)
world.kinetic_energy(system).by(centre_of_mass)
world.relative(ball, bat)    // no frame needed
```

Inside a simulation, plain vectors in the solver frame are used for speed. They are a separate type, `SolverVec`, that cannot leave the crate.

## Spacetime

```rust
pub trait Spacetime {
    fn velocity(&self, p: SolverVec, m: f64) -> SolverVec;
    fn kinetic_energy(&self, p: SolverVec, m: f64) -> f64;
    fn clock_rate(&self, p: SolverVec, m: f64) -> f64;
    fn change_observer(&self, event: Event, to: &Observer) -> Event;
}
```

## Interactions declare what they are

```rust
pub trait Interaction {
    fn properties(&self) -> Properties;      // symmetries, potential, spacetimes
    fn approximations(&self) -> &[Approximation];
    fn apply(&self, state: &State, out: &mut Ledger);
}

pub struct Approximation {
    pub name: &'static str,
    pub replaces: &'static str,
    pub error: fn(&State) -> f64,            // current relative size
}
```

Interactions write only to the ledger. The stepping code reads the ledger to change momentum, so a force that is not recorded cannot act.

## Laws

```rust
pub enum Scope {
    Applies,
    AppliesWithin(f64),                      // because an approximation is active
    DoesNotApply { reason: Reason, expected: Option<Quantity> },
}

pub trait Law {
    fn id(&self) -> LawId;
    fn scope(&self, scene: &Context, system: &System, by: &Observer) -> Scope;
    fn residual(&self, run: &Interval, system: &System, by: &Observer) -> Residual;
}

pub struct Residual {
    pub value: Quantity,
    pub scale: Quantity,                     // size of the terms that should cancel
    pub tolerance: Tolerance,                // see testing.md
}
```

`scope` reads declared properties of the interactions in use. It never reads the environment's name.

## Every simulation

```rust
pub trait Simulation {
    fn step(&mut self, links: &mut Links, ledger: &mut Ledger);
    fn save(&self) -> Saved;
    fn restore(&mut self, saved: &Saved);
    fn stores(&self) -> Stores;              // what conserved quantities it holds
    fn measure(&self, what: Quantity, by: &Observer) -> Measurement;
}
```
