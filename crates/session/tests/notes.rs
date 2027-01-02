//! The notebook covers every law, once, and points only at things that exist.

use fs_core::Topic;
use fs_scene::preset;
use fs_session::{lessons, note, notes};

#[test]
fn every_law_has_one_note() {
    for law in fs_laws::CATALOGUE {
        let n = notes().iter().filter(|n| n.laws.iter().any(|l| l == law.id)).count();
        assert_eq!(n, 1, "{} ({}) has {n} notes", law.id, law.name);
    }
    for n in notes() {
        for id in &n.laws {
            let law = fs_laws::law(id).unwrap_or_else(|| panic!("{}: there is no law {id}", n.name));
            // One name everywhere, so that a law and its note are seen to be the same.
            assert_eq!(law.name, n.name);
        }
    }
}

#[test]
fn every_topic_has_notes_with_names_of_their_own() {
    for t in Topic::ALL {
        assert!(notes().iter().any(|n| n.topic == t), "{t:?}");
    }
    for (i, n) in notes().iter().enumerate() {
        assert!(!n.formulas.is_empty() && !n.about.is_empty(), "{}", n.name);
        assert!(notes()[..i].iter().all(|m| m.name != n.name), "two notes are called {}", n.name);
    }
}

#[test]
fn lessons_name_notes_that_exist_and_share_a_topic_with_their_scene() {
    for l in lessons() {
        for name in l.formulas.iter().chain(l.steps.iter().filter_map(|s| s.note.as_ref())) {
            assert!(note(name).is_some(), "{}: there is no note {name}", l.title);
        }
        if let Some(p) = preset(&l.scene) {
            // A lesson may borrow a scene from another topic, once that has its own.
            let own = |m: &fs_session::Lesson| m.scene == l.scene && m.topic == p.topic;
            assert!(lessons().iter().any(own), "{}", l.title);
        }
    }
}
