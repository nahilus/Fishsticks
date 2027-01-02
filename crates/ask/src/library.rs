//! The textbook with all that is needed to search it.

use crate::{Book, Passage, Vectors, Words, stems, university_physics};

/// What the model is told before a question.
pub const QUESTION: &str = "task: search result | query: ";
/// How much shared words count beside a like meaning.
pub const WORDS: f32 = 0.01;

pub struct Library {
    pub book: Book,
    words: Words,
    near: Vectors,
}

impl Default for Library {
    fn default() -> Self {
        let book = university_physics();
        let titled = |p: &Passage| {
            let s = book.section(p);
            (format!("{} {} {}", p.heading, s.title, s.chapter), p.text())
        };
        let words = Words::new(book.passages.iter().map(titled));
        let near = Vectors::unpack(include_bytes!("../../../books/university-physics/vectors.bin"))
            .expect("made by tools/mind");
        Self { book, words, near }
    }
}

impl Library {
    /// How well each passage answers. `direction` is where the model puts the
    /// question, if it is there.
    pub fn scores(&self, question: &str, direction: Option<&[f32]>) -> Vec<f32> {
        let words = self.words.scores(question);
        let Some(d) = direction else { return words };
        self.near.alike(d).zip(words).map(|((_, near), words)| near + WORDS * words).collect()
    }

    /// The entry of the glossary that a question is only the name of.
    pub fn definition(&self, question: &str) -> Option<usize> {
        let sorted = |t: &str| {
            let mut s = stems(t);
            s.sort();
            s
        };
        let asked = sorted(question);
        self.book.definitions.iter().position(|d| !asked.is_empty() && sorted(&d.term) == asked)
    }
}

/// The best few, as long as they come near the first.
pub fn best(scores: &[f32], most: usize, near: f32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..scores.len()).filter(|&i| scores[i] > 0.0).collect();
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
    let top = order.first().map_or(0.0, |&i| scores[i]);
    order.into_iter().take(most).filter(|&i| scores[i] >= near * top).collect()
}
