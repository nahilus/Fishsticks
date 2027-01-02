//! Tools for testing laws. See docs/engine/testing.md.

use crate::{State, Verdict, check};
use fs_bodies::{Books, World};
use fs_core::{Observer, System};

/// Run a world and keep books for each system and observer.
pub fn keep_books(world: &mut World, steps: u64, views: &[(System, Observer)]) -> Vec<Books> {
    let open = |(s, o): &(System, Observer)| Books::open(world, s.clone(), o.clone());
    let mut books: Vec<Books> = views.iter().map(open).collect();
    let mut refs: Vec<&mut Books> = books.iter_mut().collect();
    world.run_with(steps, &mut refs);
    books
}

pub fn verdict(books: &Books, id: &str, accuracy: f64) -> Verdict {
    let found = check(books, accuracy).into_iter().find(|v| v.law.id == id);
    found.unwrap_or_else(|| panic!("{id} is not checked for this system"))
}

#[track_caller]
pub fn holds(books: &Books, id: &str, accuracy: f64) {
    let v = verdict(books, id, accuracy);
    assert_eq!(v.state(), State::Holds, "{id}: {v:?}");
}

/// Out of scope: it must fail, noticeably, and by the predicted amount.
#[track_caller]
pub fn fails_as_predicted(books: &Books, id: &str, accuracy: f64) {
    let v = verdict(books, id, accuracy);
    assert_eq!(v.state(), State::FailsAsPredicted, "{id}: {v:?}");
    assert!(v.failure() > 10.0 * v.tolerance, "{id} barely fails: {v:?}");
}

#[track_caller]
pub fn broken(books: &Books, id: &str, accuracy: f64) {
    let v = verdict(books, id, accuracy);
    assert_eq!(v.state(), State::Broken, "{id} should have caught the bug: {v:?}");
}

/// The error must shrink at the method's rate as the step halves.
/// `error` takes the number of steps the same interval is divided into.
#[track_caller]
pub fn converges(order: i32, limit: f64, steps: u64, error: impl Fn(u64) -> f64) {
    let (coarse, fine) = (error(steps).abs(), error(2 * steps).abs());
    let ratio = coarse / fine;
    let ideal = f64::from(1 << order);
    assert!(
        ratio > 0.8 * ideal && ratio < 1.25 * ideal,
        "halving the step should divide the error by {ideal}, but {coarse:e} became {fine:e}"
    );
    assert!(fine <= limit, "error {fine:e} is above the limit {limit:e}");
}

/// Equal to within `limit` of the size of `b`.
#[track_caller]
pub fn close(a: f64, b: f64, limit: f64) {
    assert!((a - b).abs() <= limit * b.abs(), "{a:e} and {b:e} differ by more than {limit:e}");
}
