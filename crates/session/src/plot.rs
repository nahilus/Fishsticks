//! Quantities followed over a run, against time or against each other. A plot
//! added late is filled in by running the same steps again, so it always covers
//! the whole run.

use fs_bodies::World;
use fs_core::Id;
use std::sync::Arc;

pub type Measure = Arc<dyn Fn(&World) -> Option<f64> + Send + Sync>;

const MOST: usize = 4000;

#[derive(Clone)]
pub struct Plot {
    pub name: String,
    pub unit: String,
    /// The object that it is about, if it is about one.
    pub of: Option<Id>,
    measure: Measure,
    along: Option<Along>,
    points: Vec<Point>,
    gap: u64,
}

/// What a plot has along its foot, if not time.
#[derive(Clone)]
pub struct Along {
    pub name: String,
    pub unit: String,
    pub measure: Measure,
}

/// Both quantities at the same step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub step: u64,
    /// Seconds, or the quantity along the foot.
    pub along: f64,
    pub value: f64,
}

impl Plot {
    pub fn new(name: &str, unit: &str, measure: Measure) -> Self {
        Self { name: name.into(), unit: unit.into(), of: None, measure, along: None, points: vec![], gap: 1 }
    }

    pub fn about(self, of: Option<Id>) -> Self {
        Self { of, ..self }
    }

    /// The same quantity against another one, or against time if `None`.
    pub fn against(self, along: Option<Along>) -> Self {
        Self { along, points: vec![], gap: 1, ..self }
    }

    pub fn along(&self) -> Option<&Along> {
        self.along.as_ref()
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub(crate) fn record(&mut self, world: &World) {
        let step = world.step_number();
        if !step.is_multiple_of(self.gap) || self.points.last().is_some_and(|p| p.step >= step) {
            return;
        }
        let along = match &self.along {
            Some(a) => (a.measure)(world),
            None => Some(step as f64 * world.step_size()),
        };
        let (Some(along), Some(value)) = (along, (self.measure)(world)) else { return };
        if !along.is_finite() || !value.is_finite() {
            return;
        }
        self.points.push(Point { step, along, value });
        if self.points.len() > MOST {
            self.gap *= 2;
            self.points.retain(|p| p.step.is_multiple_of(self.gap));
        }
    }

    pub(crate) fn cut(&mut self, step: u64) {
        self.points.retain(|p| p.step < step);
    }
}
