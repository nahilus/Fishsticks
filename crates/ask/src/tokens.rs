//! Text in the pieces that the model knows.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The pieces, with the model's own number for each. Of two neighbours that
/// make a piece together, those that make the one with the lowest number are
/// joined first.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Vec<(String, u32)>", into = "Vec<(String, u32)>")]
pub struct Tokens {
    pieces: Vec<(String, u32)>,
    find: HashMap<String, usize>,
}

impl From<Vec<(String, u32)>> for Tokens {
    fn from(pieces: Vec<(String, u32)>) -> Self {
        let find = pieces.iter().enumerate().map(|(i, p)| (p.0.clone(), i)).collect();
        Self { pieces, find }
    }
}

impl From<Tokens> for Vec<(String, u32)> {
    fn from(t: Tokens) -> Self {
        t.pieces
    }
}

impl Tokens {
    pub fn pieces(&self) -> &[(String, u32)] {
        &self.pieces
    }

    /// Row numbers of the pieces of a text, with the marks of its two ends.
    pub fn read(&self, text: &str) -> Vec<usize> {
        let mark = |name: &str| self.find.get(name).copied().unwrap_or_default();
        let mut out = vec![mark("<bos>")];
        for word in words(text) {
            let mut parts: Vec<String> = word.chars().map(String::from).collect();
            loop {
                let joined = |i: usize| self.find.get(&[&*parts[i], &*parts[i + 1]].concat());
                let next = (0..parts.len().saturating_sub(1))
                    .filter_map(|i| joined(i).map(|&p| (self.pieces[p].1, i)))
                    .min();
                let Some((_, i)) = next else { break };
                let right = parts.remove(i + 1);
                parts[i].push_str(&right);
            }
            out.extend(parts.iter().map(|p| self.find.get(p).copied().unwrap_or(mark("<unk>"))));
        }
        out.push(mark("<eos>"));
        out
    }
}

/// Words with the space before them written as `▁`, which no piece spans.
fn words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![String::new()];
    for c in text.chars() {
        if c == ' ' {
            out.push("▁".into());
        } else {
            out.last_mut().expect("never empty").push(c);
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// The same text in the letters that the pieces are made of.
pub fn letters(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '’' | '‘' => out.push('\''),
            '“' | '”' => out.push('"'),
            '–' | '−' => out.push('-'),
            '—' => out.push_str(" - "),
            '…' => out.push_str("..."),
            c if c.is_whitespace() => out.push(' '),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'ö' | 'ô' | 'ø' => out.push('o'),
            'ä' | 'å' | 'á' | 'à' => out.push('a'),
            'ü' | 'ú' => out.push('u'),
            'α' => out.push_str("alpha"),
            'β' => out.push_str("beta"),
            'γ' => out.push_str("gamma"),
            'Δ' => out.push_str("delta "),
            'θ' => out.push_str("theta"),
            'λ' => out.push_str("lambda"),
            'μ' => out.push_str("mu"),
            'π' => out.push_str("pi"),
            'ρ' => out.push_str("rho"),
            'τ' => out.push_str("tau"),
            'φ' => out.push_str("phi"),
            'ω' => out.push_str("omega"),
            '×' | '·' => out.push('*'),
            '⁻' | '°' => {}
            // What is left would be read as nothing known.
            c if c.is_ascii() => out.push(c),
            _ => {}
        }
    }
    out
}
