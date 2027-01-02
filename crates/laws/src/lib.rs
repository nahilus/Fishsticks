//! Physical laws as objects: an equation, a scope, and a measured residual.
//! The same checks run in the tests and live in the app. See docs/laws/.

mod books;
mod catalogue;
mod contact;
pub mod curved;
mod fields;
mod fluids;
mod gas;
pub mod harness;
mod heat;
mod holes;
mod nuclei;
mod optics;
mod quantum;
mod solids;
mod space;
mod stars;
pub mod waves;

pub use books::check;
pub use catalogue::{CATALOGUE, Law, Tolerance, law};
pub use contact::check_contact;
pub use fields::{Probe, check_fields, check_light};
pub use fluids::{check_flow, check_path, check_pipe, check_tank};
pub use gas::{DILUTE, check_gas};
pub use heat::{PlateStart, check_cylinder, check_plate};
pub use holes::{check_bend, check_clock, check_fall};
pub use nuclei::{check_chamber, check_drop, check_flight, check_shower, gamow};
pub use optics::{
    check_bench, check_film, check_flat, check_focus, check_mirror, check_round, check_row, check_slits,
    check_table, far_behind, spot,
};
pub use quantum::{
    Trap, check_atom, check_barrier, check_bounce, check_glow, check_laser, check_levels, check_line,
    check_magnets, check_pairs, check_screen, check_sheet, check_shells, check_track, check_tube,
};
pub use solids::{Top, check_solids, check_touch, top};
pub use space::check_space;
pub use stars::{
    check_dead, check_edge, check_far, check_galaxy, check_growth, check_life, check_moon, check_motion,
    check_place, check_shift, check_star, check_stretch, check_tide, check_wink, standing,
};

/// Where a law stands for one system, observer and interval.
#[derive(Clone, Debug, PartialEq)]
pub enum Scope {
    Applies,
    /// Something it needs is missing. It must then fail, by the amount in
    /// `Verdict::expected`.
    DoesNotApply {
        /// For a student, in whole sentences: what the law needs, and then,
        /// from the word "Here", what is different in this scene.
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Holds,
    /// Out of scope, and off by the predicted amount.
    FailsAsPredicted,
    /// The engine and the law disagree. This is a bug.
    Broken,
}

/// The law says some quantity is zero. This is what was found.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub law: &'static Law,
    pub scope: Scope,
    /// What the law says is zero.
    pub measured: Vec<f64>,
    /// Zero in scope. Out of scope, the failure that theory predicts.
    pub expected: Vec<f64>,
    pub tolerance: f64,
    pub unit: &'static str,
}

impl Verdict {
    /// How far the measurement is from what it should be.
    pub fn residual(&self) -> f64 {
        length(self.measured.iter().zip(&self.expected).map(|(m, e)| m - e))
    }

    pub fn failure(&self) -> f64 {
        length(self.measured.iter().copied())
    }

    pub fn state(&self) -> State {
        // Written so that a residual that is not a number counts as broken.
        let agrees = self.residual() <= self.tolerance;
        match (&self.scope, agrees) {
            (_, false) => State::Broken,
            (Scope::Applies, true) => State::Holds,
            (Scope::DoesNotApply { .. }, true) => State::FailsAsPredicted,
        }
    }
}

/// Why laws of motion fail for an observer who is pushed about.
const UNSTEADY: &str = "This law is for an observer that nothing pushes or turns. Here the observer rides on \
                        something that is pushed or turned, if only a little, so to them everything else \
                        changes its motion with nothing pushing it.";

/// One number that the law says is zero, and what it should be out of scope.
fn verdict(
    id: &str,
    why: Option<&str>,
    measured: f64,
    expected: f64,
    tolerance: f64,
    unit: &'static str,
) -> Verdict {
    let scope = match why {
        None => Scope::Applies,
        Some(reason) => Scope::DoesNotApply { reason: reason.into() },
    };
    let law = law(id).unwrap();
    Verdict { law, scope, measured: vec![measured], expected: vec![expected], tolerance, unit }
}

fn length(parts: impl Iterator<Item = f64>) -> f64 {
    parts.map(|x| x * x).sum::<f64>().sqrt()
}
