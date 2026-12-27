//! Questions as students type them, and whether the right section comes up.

use fs_ask::{Library, Mind, QUESTION, best, letters};

/// Of how many questions the first passage, and one of the first three, is from
/// a section that answers it.
fn right(mind: Option<&Mind>) -> (usize, usize, usize) {
    let library = Library::default();
    let (mut first, mut three, mut all) = (0, 0, 0);
    for line in include_str!("../../../books/university-physics/questions.txt").lines() {
        let Some((question, answers)) = line.split_once(" | ") else { continue };
        let direction = mind.map(|m| m.direction(&letters(&format!("{QUESTION}{question}"))));
        let scores = library.scores(question, direction.as_deref());
        let found: Vec<_> = best(&scores, 3, 0.0)
            .into_iter()
            .map(|i| {
                let s = library.book.section(&library.book.passages[i]);
                (answers.split(' ').any(|a| a == format!("{}.{}", s.volume, s.number)), s)
            })
            .collect();
        let hit = found.first().is_some_and(|f| f.0);
        all += 1;
        first += usize::from(hit);
        three += usize::from(found.iter().any(|f| f.0));
        if !hit {
            let names: Vec<_> = found.iter().map(|f| format!("{} {}", f.1.number, f.1.title)).collect();
            println!("{question}: {}", names.join(", "));
        }
    }
    println!("{first} first, {three} in three, of {all}");
    (first, three, all)
}

#[test]
fn words_alone_answer_many() {
    let (first, three, all) = right(None);
    assert!(first * 2 > all && three * 3 > all * 2);
}

#[test]
#[ignore = "needs the folder mind, see docs/app/ask.md"]
fn the_model_answers_more() {
    let read = |name: String| std::fs::read(format!("../../mind/{name}")).expect("the folder mind");
    let size = String::from_utf8(read("size".into())).unwrap();
    let parts: usize = size.split_once(' ').unwrap().1.parse().unwrap();
    let bytes: Vec<u8> = (0..parts).flat_map(|i| read(i.to_string())).collect();
    let mind = Mind::unpack(&bytes).expect("a packed model");
    let (first, three, all) = right(Some(&mind));
    assert!(first * 3 > all * 2 && three * 5 > all * 4);
}
