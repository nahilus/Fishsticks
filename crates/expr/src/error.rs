use std::fmt;
use std::ops::Range;

/// What is wrong, and which bytes of the text it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub span: Range<usize>,
}

impl Error {
    pub fn new(message: impl Into<String>, span: Range<usize>) -> Self {
        Self { message: message.into(), span }
    }

    /// `word` means nothing here. Suggest the closest of `known`.
    pub fn unknown<'a>(
        what: &str,
        word: &str,
        known: impl IntoIterator<Item = &'a str>,
        span: Range<usize>,
    ) -> Self {
        let hint = nearest(word, known).map(|w| format!(" Did you mean {w}?")).unwrap_or_default();
        Self::new(format!("There is no {what} called {word}.{hint}"), span)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// The most similar known word, if any is similar enough to be a likely slip.
pub fn nearest<'a>(word: &str, known: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    let allowed = (word.chars().count() / 3).max(1);
    known
        .into_iter()
        .map(|k| (changes(&word.to_lowercase(), &k.to_lowercase()), k))
        .filter(|&(d, k)| d <= allowed && d < k.chars().count())
        .min_by_key(|&(d, _)| d)
        .map(|(_, k)| k)
}

/// How many letters must be added, dropped or changed to turn `a` into `b`.
fn changes(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let swap = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = swap.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slips_are_recognised_and_strangers_are_not() {
        assert_eq!(nearest("grond", ["truck", "ground"]), Some("ground"));
        assert_eq!(nearest("Trcuk", ["truck", "ground"]), None);
        assert_eq!(nearest("truk", ["truck", "ground"]), Some("truck"));
        assert_eq!(nearest("banana", ["truck", "ground"]), None);
        assert_eq!(nearest("q", ["x"]), None);
    }
}
