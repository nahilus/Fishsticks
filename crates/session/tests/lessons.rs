//! Plays every lesson and requires the engine to agree with it.

use fs_core::{Observer, System};
use fs_laws::State;
use fs_session::{Session, course, lesson, lessons};
use std::collections::BTreeSet;

#[test]
fn the_engine_agrees_with_every_lesson() {
    for lesson in lessons() {
        let title = &lesson.title;
        // Lessons in labs are checked in `crates/app/src/lab.rs`, where they must
        // name a lab that exists.
        let Some(scene) = fs_scene::preset(&lesson.scene) else { continue };
        let mut s = Session::new((scene.build)());
        let mut observer = s.scene().view.clone();
        for step in &lesson.steps {
            assert!(step.say.is_some() != step.ask.is_some(), "{title}: a step either says or asks");
            assert!(step.ask.is_none() || step.answer < step.options.len(), "{title}: no such option");
            assert_eq!(step.ask.is_some(), step.because.is_some(), "{title}: a question needs a reason");
            let find = |name: &String| s.world().find(name).unwrap_or_else(|| panic!("{title}: no {name}"));
            if let Some(name) = &step.look {
                let look = s.scene().looks.iter().find(|l| l.name == *name);
                observer = look.unwrap_or_else(|| panic!("{title}: no view called {name}")).view.clone();
            }
            if let Some(view) = &step.view {
                let id = find(view);
                observer = if step.turning { Observer::turning_with(id) } else { Observer::at(id) };
            }
            assert!(step.then.is_empty(), "{title}: only labs know `then`");
            for arrow in &step.show {
                assert!(["velocity", "momentum", "acceleration", "forces"].contains(&arrow.as_str()));
            }
            let system = System::new(step.system.iter().map(find));
            if let Some(until) = step.until {
                s.seek((until / s.world().step_size()).round() as u64);
            }
            let Some(id) = &step.law else { continue };
            assert!(step.until.is_some() && !system.is_empty(), "{title}: {id} needs until and system");
            s.watch(system, observer.clone());
            let found = s.laws(1e-3).into_iter().find(|v| v.law.id == id).expect("a law the books cover");
            let expected = if step.holds { State::Holds } else { State::FailsAsPredicted };
            assert_eq!(found.state(), expected, "{title}: {id} {found:?}");
        }
    }
}

#[test]
fn the_course_is_complete() {
    let mut seen = BTreeSet::new();
    for id in course().iter().flat_map(|u| &u.lessons) {
        let l = lesson(id).unwrap_or_else(|| panic!("topics/course.toml: no lesson called {id}"));
        assert!(seen.insert(id), "{id} is in the course twice");
        assert!(!l.idea.is_empty() && l.example.is_some() && l.challenge.is_some(), "{id}");
        assert!((2..=4).contains(&l.remember.len()) && !l.formulas.is_empty(), "{id}");
        assert!(l.steps[0].say.is_some(), "{id} starts with a question");
        assert!(l.steps.iter().filter(|s| s.ask.is_some()).count() >= 2, "{id} asks too little");
    }
}
