//! Someone who listens, and times when what they hear passes zero.

use fs_core::V3;

#[derive(Clone, Debug, PartialEq)]
pub struct Ear {
    /// Where it is at t = 0, relative to the medium.
    pub start: V3,
    /// Relative to the medium.
    pub velocity: V3,
    /// Crossings count from here on, when the first sound can have arrived.
    pub from: f64,
    last: Option<(f64, f64)>,
    /// Largest value heard, and largest since the last crossing.
    loudest: f64,
    swell: f64,
    /// Crossings passed over while the sound sets in.
    skipped: u32,
    first: f64,
    latest: f64,
    halves: u32,
}

/// Crossings to pass over while a sound sets in.
const SKIP: u32 = 4;

impl Ear {
    pub fn new(start: V3, velocity: V3) -> Self {
        Self {
            start,
            velocity,
            from: 0.0,
            last: None,
            loudest: 0.0,
            swell: 0.0,
            skipped: 0,
            first: 0.0,
            latest: 0.0,
            halves: 0,
        }
    }

    pub fn at(&self, t: f64) -> V3 {
        self.start + self.velocity * t
    }

    /// Largest value heard so far.
    pub fn loudest(&self) -> f64 {
        self.loudest
    }

    /// Put somewhere at time t, moving on with this velocity. It listens anew.
    pub fn put(at: V3, velocity: V3, t: f64) -> Self {
        Self::new(at - velocity * t, velocity)
    }

    /// What is heard now.
    pub fn now(&self) -> f64 {
        self.last.map_or(0.0, |l| l.1)
    }

    pub(crate) fn hear(&mut self, t: f64, value: f64) {
        self.loudest = self.loudest.max(value.abs());
        if let Some((t0, v0)) = self.last
            && t0 >= self.from
            && (v0 < 0.0) != (value < 0.0)
            && self.swell > 0.1 * self.loudest
        {
            let crossing = t0 + (t - t0) * v0 / (v0 - value);
            if self.skipped < SKIP {
                self.skipped += 1;
                self.first = crossing;
            } else {
                self.halves += 1;
            }
            self.latest = crossing;
            self.swell = 0.0;
        }
        self.swell = self.swell.max(value.abs());
        self.last = Some((t, value));
    }

    /// Whole periods heard, and the times of the first and last crossing that
    /// bound them.
    pub fn periods(&self) -> Option<(f64, f64, f64)> {
        (self.halves >= 4).then(|| (f64::from(self.halves) / 2.0, self.first, self.latest))
    }

    /// Mean frequency between those crossings.
    pub fn frequency(&self) -> Option<f64> {
        self.periods().map(|(n, a, b)| n / (b - a))
    }
}
