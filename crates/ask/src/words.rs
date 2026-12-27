//! Finding texts by the words in them. Rare words count for more than common
//! ones (the BM25 rule).

use std::collections::HashMap;

/// Words that say nothing about the subject of a question.
const EMPTY: &str = " a about after all also an and any are as at be because been being but by can could did do \
does doing for from get gets give given go goes had has have how i if in into is it its just like \
make makes me mean means more most much my not of on one or other our out over should so some such tell \
than that the their them then there these they thing things this those to too up us use very was way we \
were what what's when where which while who whose why will with work works would you your explain happen \
happens between define definition describe ";

fn stem(word: &str) -> String {
    let mut w = word.to_owned();
    let cut = |w: &mut String, end: &str, least: usize, new: &str| {
        let fits = w.ends_with(end) && w.len() >= end.len() + least;
        if fits {
            w.truncate(w.len() - end.len());
            w.push_str(new);
        }
        fits
    };
    let _ = cut(&mut w, "'s", 1, "") || cut(&mut w, "ies", 2, "y") || cut(&mut w, "sses", 1, "ss");
    if !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is") {
        cut(&mut w, "s", 3, "");
    }
    for end in
        ["ational", "ation", "ating", "ated", "ingly", "ing", "edly", "ed", "ion", "ive", "ity", "al", "ly"]
    {
        if cut(&mut w, end, 4, "") {
            break;
        }
    }
    cut(&mut w, "e", 3, "");
    // `stopped` and `stop`, but not `fall` and `fal`.
    let doubled = w.len() > 4 && w.as_bytes()[w.len() - 1] == w.as_bytes()[w.len() - 2];
    if doubled && w.is_ascii() && !w.ends_with("ll") && !w.ends_with("ss") {
        w.pop();
    }
    w
}

/// What is left of a text for searching: the stems of the words that say something.
pub fn stems(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace('’', "'")
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| w.len() > 1 && !EMPTY.contains(&format!(" {w} ")))
        .map(stem)
        .collect()
}

/// Which texts hold which words.
pub struct Words {
    /// For each stem, the texts it is in and how much it counts there.
    found: HashMap<String, Vec<(u32, f32)>>,
    long: Vec<f32>,
    usual: f32,
}

impl Words {
    /// Each text has a title, whose words count for more.
    pub fn new<'a>(texts: impl Iterator<Item = (String, String)> + 'a) -> Self {
        let mut found: HashMap<String, Vec<(u32, f32)>> = HashMap::new();
        let mut long = vec![];
        for (i, (title, text)) in texts.enumerate() {
            let mut here: HashMap<String, f32> = HashMap::new();
            for (part, weight) in [(title, 3.0), (text, 1.0)] {
                stems(&part).into_iter().for_each(|w| *here.entry(w).or_default() += weight);
            }
            long.push(here.values().sum());
            for (w, n) in here {
                found.entry(w).or_default().push((i as u32, n));
            }
        }
        let usual = long.iter().sum::<f32>() / (long.len().max(1) as f32);
        Self { found, long, usual }
    }

    /// How well each text fits, 0 if it has none of the words.
    pub fn scores(&self, question: &str) -> Vec<f32> {
        let mut out = vec![0.0; self.long.len()];
        let mut asked = stems(question);
        asked.sort();
        asked.dedup();
        for list in asked.iter().filter_map(|w| self.found.get(w)) {
            let (all, with) = (self.long.len() as f32, list.len() as f32);
            let rare = (1.0 + (all - with + 0.5) / (with + 0.5)).ln();
            for &(i, n) in list {
                let i = i as usize;
                let size = 0.4 + 0.6 * self.long[i] / self.usual;
                out[i] += rare * n * 2.2 / (n + 1.2 * size);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_of_a_word_are_one_word() {
        for (a, b) in [
            ("forces", "force"),
            ("colliding", "collide"),
            ("stopped", "stop"),
            ("rotation", "rotating"),
            ("energies", "energy"),
            ("falling", "fall"),
            ("charges", "charged"),
        ] {
            assert_eq!(stem(a), stem(b), "{a} and {b}");
        }
        for w in ["mass", "gas", "gravity", "physics", "lens"] {
            assert!(!stem(w).is_empty());
        }
        assert_ne!(stem("mass"), stem("mas"));
    }

    #[test]
    fn a_question_of_empty_words_finds_nothing() {
        assert!(stems("What is it, and why does it do that?").is_empty());
    }

    #[test]
    fn rare_words_and_titles_count_more() {
        let texts = [("Heat", "energy energy flows"), ("Torque", "a lever and energy"), ("Light", "torque")];
        let w = Words::new(texts.iter().map(|(a, b)| ((*a).into(), (*b).into())));
        let s = w.scores("energy of a torque");
        assert!(s[1] > s[2] && s[2] > 0.0 && s[1] > s[0], "{s:?}");
    }
}
