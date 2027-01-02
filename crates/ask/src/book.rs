//! A textbook, cut into passages that can each stand as an answer.

use serde::{Deserialize, Serialize};

/// Text with formulas between ⟦ and ⟧, in the notation of `topics/README.md`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Block {
    Text(String),
    /// A formula on a line of its own.
    Formula(String),
    Item(String),
}

impl Block {
    pub fn text(&self) -> &str {
        match self {
            Block::Text(t) | Block::Formula(t) | Block::Item(t) => t,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Section {
    pub volume: u8,
    pub chapter: String,
    /// Such as `5.3`, or `5` for the start of a chapter.
    pub number: String,
    pub title: String,
}

impl Section {
    /// Where the publisher shows this section for free.
    pub fn link(&self) -> String {
        let mut name = self.number.replace('.', "-");
        let title = if self.number.contains('.') { &self.title } else { "Introduction" };
        for word in title.to_lowercase().split(|c: char| c.is_whitespace() || "-–—/".contains(c)) {
            let word: String = word.chars().filter(|c| c.is_alphanumeric()).collect();
            if !word.is_empty() {
                name = name + "-" + &word;
            }
        }
        format!("https://openstax.org/books/university-physics-volume-{}/pages/{name}", self.volume)
    }

    /// The line that the publisher asks for beside its text.
    pub fn free_at(&self) -> String {
        let volume = self.volume;
        format!("https://openstax.org/books/university-physics-volume-{volume}/pages/1-introduction")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    /// Which of the book's sections it is from.
    pub section: u16,
    /// The nearest title above it, which may be the section's own.
    pub heading: String,
    pub blocks: Vec<Block>,
}

impl Passage {
    /// All of it on one line, with formulas as plain letters.
    pub fn text(&self) -> String {
        self.blocks.iter().map(|b| plain(b.text())).collect::<Vec<_>>().join(" ")
    }
}

/// Text without the marks around formulas and names in them.
pub fn plain(text: &str) -> String {
    text.replace(['⟦', '⟧', '"', '{', '}'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// An entry of the book's glossary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Definition {
    pub term: String,
    pub meaning: String,
    pub section: u16,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub sections: Vec<Section>,
    pub passages: Vec<Passage>,
    pub definitions: Vec<Definition>,
}

impl Book {
    pub fn pack(&self) -> Vec<u8> {
        let bytes = postcard::to_stdvec(self).expect("a book is plain data");
        miniz_oxide::deflate::compress_to_vec(&bytes, 9)
    }

    /// `None` if these are not the bytes of a book.
    pub fn unpack(bytes: &[u8]) -> Option<Self> {
        postcard::from_bytes(&miniz_oxide::inflate::decompress_to_vec(bytes).ok()?).ok()
    }

    pub fn section(&self, p: &Passage) -> &Section {
        &self.sections[usize::from(p.section)]
    }
}

/// University Physics by OpenStax. Its text has a licence of its own, in `books/`.
pub fn university_physics() -> Book {
    Book::unpack(include_bytes!("../../../books/university-physics/book.bin"))
        .expect("the packed book is built by tools/book")
}
