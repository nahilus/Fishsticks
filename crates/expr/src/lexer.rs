use crate::error::Error;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq)]
pub enum TokenKind {
    /// The value, and the digits as typed.
    Number(f64, String),
    Word(String),
    /// Written in double quotes, so never a keyword.
    Text(String),
    /// `-name`, in commands only.
    Flag(String),
    /// A raised number, as in m².
    Raised(i32),
    Symbol(char),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Range<usize>,
    /// Whether white space comes before it.
    pub spaced: bool,
}

impl Token {
    pub fn is(&self, symbol: char) -> bool {
        self.kind == TokenKind::Symbol(symbol)
    }

    pub fn word(&self) -> Option<&str> {
        if let TokenKind::Word(w) = &self.kind { Some(w) } else { None }
    }
}

fn raised(c: char) -> Option<char> {
    Some(match c {
        '⁻' => '-',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁰' | '⁴'..='⁹' => char::from(b'0' + (c as u32 - '⁰' as u32) as u8),
        _ => return None,
    })
}

fn begins_word(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '°'
}

fn in_word(c: char) -> bool {
    begins_word(c) || c.is_ascii_digit()
}

/// Split text into words, numbers and signs. A `#` starts a comment. With
/// `flags`, a minus after a space and right before a letter starts an option,
/// unless it is inside brackets or a value is due.
pub fn words(text: &str, flags: bool) -> Result<Vec<Token>, Error> {
    let mut out: Vec<Token> = vec![];
    let mut depth = 0usize;
    let mut at = 0;
    let end_of = |from: usize, keep: fn(char) -> bool| {
        text[from..].char_indices().find(|&(_, c)| !keep(c)).map_or(text.len(), |(i, _)| from + i)
    };
    let mut spaced = true;
    while let Some(c) = text[at..].chars().next() {
        let start = at;
        let next = text[at + c.len_utf8()..].chars().next();
        if c.is_whitespace() {
            at += c.len_utf8();
            spaced = true;
            continue;
        }
        let kind = if c == '#' {
            break;
        } else if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) {
            at = number_end(text, at);
            let x: f64 = text[start..at].parse().map_err(|_| Error::new("Not a number.", start..at))?;
            if !x.is_finite() {
                return Err(Error::new("This number is too large.", start..at));
            }
            TokenKind::Number(x, text[start..at].into())
        } else if begins_word(c) {
            at = end_of(at, in_word);
            TokenKind::Word(text[start..at].into())
        } else if c == '"' {
            let Some(length) = text[at + 1..].find('"') else {
                return Err(Error::new("The closing quotation mark is missing.", start..text.len()));
            };
            at += length + 2;
            TokenKind::Text(text[start + 1..at - 1].into())
        } else if raised(c).is_some() {
            at = end_of(at, |c| raised(c).is_some());
            let digits: String = text[start..at].chars().filter_map(raised).collect();
            let n = digits.parse().map_err(|_| Error::new("Not a power.", start..at))?;
            TokenKind::Raised(n)
        } else {
            let sign = match c {
                '×' => '*',
                '−' | '–' => '-',
                '⋅' => '·',
                _ => c,
            };
            if !"+-*/^(),=@:.·".contains(sign) {
                return Err(Error::new(format!("{c} has no meaning here."), start..start + c.len_utf8()));
            }
            at += c.len_utf8();
            // A value must follow these, so a minus after them belongs to it.
            let negates = out.last().is_some_and(|t| match &t.kind {
                TokenKind::Symbol(s) => *s != ')',
                TokenKind::Word(w) => ["at", "to", "in", "from", "uniform"].contains(&w.as_str()),
                TokenKind::Flag(_) => text[end_of(at, in_word)..].starts_with('('),
                _ => false,
            });
            if flags && sign == '-' && depth == 0 && spaced && !negates && next.is_some_and(begins_word) {
                at = end_of(at, in_word);
                TokenKind::Flag(text[start + c.len_utf8()..at].into())
            } else {
                match sign {
                    '(' => depth += 1,
                    ')' => depth = depth.saturating_sub(1),
                    _ => {}
                }
                TokenKind::Symbol(sign)
            }
        };
        out.push(Token { kind, span: start..at, spaced });
        spaced = false;
    }
    Ok(out)
}

fn number_end(text: &str, mut at: usize) -> usize {
    let b = text.as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    while digit(at) {
        at += 1;
    }
    if b.get(at) == Some(&b'.') && digit(at + 1) {
        at += 1;
        while digit(at) {
            at += 1;
        }
    }
    // 3e8 is a power of ten, but 3 eV and 3eV are electron volts.
    if matches!(b.get(at), Some(b'e' | b'E')) {
        let signed = matches!(b.get(at + 1), Some(b'+' | b'-'));
        let first = at + 1 + usize::from(signed);
        if digit(first) {
            at = first;
            while digit(at) {
                at += 1;
            }
        }
    }
    at
}
