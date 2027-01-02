//! Questions in plain words, answered with passages of a textbook and notes.
//! See docs/app/ask.md.

mod book;
mod library;
mod mind;
mod tokens;
mod vectors;
mod words;

pub use book::{Block, Book, Definition, Passage, Section, university_physics};
pub use library::{Library, QUESTION, WORDS, best};
pub use mind::{Layer, Mind, Packed, Thought, unit};
pub use tokens::{Tokens, letters};
pub use vectors::Vectors;
pub use words::{Words, stems};
