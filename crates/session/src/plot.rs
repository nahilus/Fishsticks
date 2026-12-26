//! Quantities followed over a run. A plot added late is filled in by running
//! the same steps again, so it always covers the whole run.

use fs_bodies::World;
use std::sync::Arc;

pub type Measure = Arc<dyn Fn(&World) -> Option<f64> + Send + Sync>;

const MOST: usize = 4000;

#[derive(Clone)]
pub struct Plot {
    pub name: String,
    pub unit: String,
    measure: Measure,
    /// Step numbers and values.
    points: Vec<(u64, f64)>,
    gap: u64,
}

impl Plot {
    pub fn new(name: &str, unit: &str, measure: Measure) -> Self {
        Self { name: name.into(), unit: unit.into(), measure, points: vec![], gap: 1 }
    }

    pub fn points(&self) -> &[(u64, f64)] {
        &self.points
    }

    pub(crate) fn record(&mut self, world: &World) {
        let step = world.step_number();
        if !step.is_multiple_of(self.gap) || self.points.last().is_some_and(|p| p.0 >= step) {
            return;
        }
        let Some(value) = (self.measure)(world).filter(|v| v.is_finite()) else { return };
        self.points.push((step, value));
        if self.points.len() > MOST {
            self.gap *= 2;
            self.points.retain(|p| p.0.is_multiple_of(self.gap));
        }
    }

    pub(crate) fn cut(&mut self, step: u64) {
        self.points.retain(|p| p.0 < step);
    }
}
