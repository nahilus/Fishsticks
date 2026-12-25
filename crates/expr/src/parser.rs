//! From words to a formula. Binding, loosest first:
//!
//! ```text
//! formula @ observer      +  -      *  /      -x      ^      .x
//! ```

use crate::error::Error;
use crate::formula::{By, Formula, Function, Kind, Node, Quantity, Span, Who, WhoKind};
use crate::lexer::{Token, TokenKind, words};
use crate::unit::Unit;
use crate::value::Value;

/// Words that cannot name a variable, besides quantities and functions.
pub const RESERVED: &[&str] = &[
    "system",
    "everything",
    "cm",
    "turning",
    "here",
    "at",
    "on",
    "in",
    "to",
    "from",
    "by",
    "pi",
    "G",
    "c",
    "h",
    "e",
    "kB",
];

pub fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word) || Quantity::from_symbol(word).is_some() || Function::from_symbol(word).is_some()
}

/// Enough for any formula a person writes, and few enough that one from a
/// stranger's file cannot exhaust the stack.
const MOST_PARTS: usize = 400;
const MOST_NESTED: usize = 40;

pub struct Parser {
    tokens: Vec<Token>,
    at: usize,
    end: usize,
    parts: usize,
    nested: usize,
}

impl Formula {
    pub fn parse(text: &str) -> Result<Formula, Error> {
        let mut p = Parser::new(words(text, false)?, text.len());
        let f = p.formula()?;
        p.finish()?;
        Ok(f)
    }
}

impl Unit {
    /// A whole unit, such as `kg m^2/s`.
    pub fn parse(text: &str) -> Result<Unit, Error> {
        let mut p = Parser::new(words(text, false)?, text.len());
        let unit = p.unit()?.unwrap_or(Unit::ONE);
        p.finish()?;
        Ok(unit)
    }
}

impl Parser {
    /// `end` is the length of the text, for errors about something missing.
    pub fn new(tokens: Vec<Token>, end: usize) -> Self {
        Self { tokens, at: 0, end, parts: 0, nested: 0 }
    }

    pub fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at)
    }

    pub fn advance(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.at).cloned();
        self.at += usize::from(t.is_some());
        t
    }

    /// Where the next word is, or the end of the text.
    pub fn here(&self) -> Span {
        self.peek().map_or(self.end..self.end, |t| t.span.clone())
    }

    fn last_end(&self) -> usize {
        self.at.checked_sub(1).map_or(0, |i| self.tokens[i].span.end)
    }

    pub fn is_symbol(&self, c: char) -> bool {
        self.peek().is_some_and(|t| t.is(c))
    }

    pub fn take(&mut self, c: char) -> bool {
        let yes = self.is_symbol(c);
        self.at += usize::from(yes);
        yes
    }

    pub fn expect(&mut self, c: char, why: &str) -> Result<(), Error> {
        if self.take(c) { Ok(()) } else { Err(Error::new(format!("Expected {c} {why}."), self.here())) }
    }

    /// Take the next word if it is this one, unquoted.
    pub fn take_word(&mut self, word: &str) -> bool {
        let yes = self.peek().and_then(Token::word) == Some(word);
        self.at += usize::from(yes);
        yes
    }

    pub fn finish(&self) -> Result<(), Error> {
        let Some(t) = self.peek() else { return Ok(()) };
        let after_value = self.at > 0
            && (matches!(self.tokens[self.at - 1].kind, TokenKind::Number(..))
                || self.tokens[self.at - 1].is(')'));
        Err(match &t.kind {
            TokenKind::Word(w) if after_value => Error::unknown("unit", w, Unit::names(), t.span.clone()),
            TokenKind::Flag(w) => Error::new(
                format!("-{w} is not expected here. To subtract, put a space on both sides of the minus."),
                t.span.clone(),
            ),
            _ => Error::new("This part was not expected.", t.span.clone()),
        })
    }

    // ---- values ---------------------------------------------------------

    pub fn formula(&mut self) -> Result<Formula, Error> {
        Ok(Formula { node: self.whole()? })
    }

    fn node(&mut self, start: usize, kind: Kind) -> Result<Node, Error> {
        let span = start..self.last_end();
        self.parts += 1;
        if self.parts > MOST_PARTS {
            return Err(Error::new("This formula is too long. Split it with let.", span));
        }
        Ok(Node { kind, span })
    }

    fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        self.nested += 1;
        if self.nested > MOST_NESTED {
            return Err(Error::new("Too many brackets inside one another.", self.here()));
        }
        let out = read(self);
        self.nested -= 1;
        out
    }

    fn whole(&mut self) -> Result<Node, Error> {
        let start = self.here().start;
        let node = self.sum()?;
        if !self.take('@') {
            return Ok(node);
        }
        let by = self.observer()?;
        if let Some(t) = self.peek()
            && "+-*/^·".chars().any(|c| t.is(c))
        {
            // v @ truck - v @ ground could be read two ways.
            return Err(Error::new(
                "@ covers everything before it. Put brackets around the part it belongs to.",
                start..t.span.end,
            ));
        }
        self.node(start, Kind::By(Box::new(node), by))
    }

    fn sum(&mut self) -> Result<Node, Error> {
        self.chain(&['+', '-'], Self::product)
    }

    fn product(&mut self) -> Result<Node, Error> {
        self.chain(&['*', '/', '·'], Self::signed)
    }

    fn chain(
        &mut self,
        signs: &[char],
        part: impl Fn(&mut Self) -> Result<Node, Error>,
    ) -> Result<Node, Error> {
        let start = self.here().start;
        let mut left = part(self)?;
        while let Some(&sign) = signs.iter().find(|&&c| self.is_symbol(c)) {
            self.at += 1;
            let right = part(self)?;
            let sign = if sign == '·' { '*' } else { sign };
            left = self.node(start, Kind::Two(sign, Box::new(left), Box::new(right)))?;
        }
        Ok(left)
    }

    fn signed(&mut self) -> Result<Node, Error> {
        let start = self.here().start;
        if self.take('-') {
            let inner = self.deeper(Self::signed)?;
            return self.node(start, Kind::Minus(Box::new(inner)));
        }
        self.power()
    }

    fn power(&mut self) -> Result<Node, Error> {
        let start = self.here().start;
        let base = self.part()?;
        let power = if self.take('^') {
            self.deeper(Self::signed)?
        } else if let Some(n) = self.raised() {
            let kind = Kind::Number(Value::number(f64::from(n), crate::Dim::NONE), false);
            self.node(self.last_end(), kind)?
        } else {
            return Ok(base);
        };
        self.node(start, Kind::Two('^', Box::new(base), Box::new(power)))
    }

    fn raised(&mut self) -> Option<i32> {
        let Some(&Token { kind: TokenKind::Raised(n), .. }) = self.peek() else { return None };
        self.at += 1;
        Some(n)
    }

    fn part(&mut self) -> Result<Node, Error> {
        let start = self.here().start;
        let mut node = self.primary()?;
        while self.take('.') {
            let span = self.here();
            let word = self.advance();
            let axis = word
                .as_ref()
                .and_then(Token::word)
                .and_then(|w| ["x", "y", "z"].iter().position(|a| *a == w));
            let Some(axis) = axis else { return Err(Error::new("Expected x, y or z after the dot.", span)) };
            node = self.node(start, Kind::Component(Box::new(node), axis))?;
        }
        Ok(node)
    }

    fn primary(&mut self) -> Result<Node, Error> {
        let span = self.here();
        let start = span.start;
        let Some(token) = self.advance() else { return Err(Error::new("A value is missing here.", span)) };
        match token.kind {
            TokenKind::Number(x, digits) => {
                let unit = self.unit()?;
                let value = unit
                    .map_or(Value::number(x, crate::Dim::NONE), |u| Value::number(u.read(&digits), u.dim));
                self.node(start, Kind::Number(value, unit.is_some()))
            }
            TokenKind::Symbol('(') => {
                let mut parts = self.deeper(|p| p.list(Self::whole))?;
                let node = match parts.len() {
                    1 => parts.remove(0),
                    2 | 3 => self.node(start, Kind::Vector(parts))?,
                    _ => {
                        return Err(Error::new(
                            "A vector has two or three components.",
                            start..self.last_end(),
                        ));
                    }
                };
                match self.unit()? {
                    Some(u) => self.node(start, Kind::Scaled(Box::new(node), u)),
                    None => Ok(node),
                }
            }
            TokenKind::Word(w) => {
                let called = self.is_symbol('(');
                if let Some(f) = Function::from_symbol(&w) {
                    self.expect('(', &format!("after {w}"))?;
                    let args = self.deeper(|p| p.list(Self::whole))?;
                    return self.node(start, Kind::Call(f, args));
                }
                if let Some(q) = Quantity::from_symbol(&w) {
                    let who = if called && q != Quantity::Time {
                        self.at += 1;
                        self.list(Self::who)?
                    } else {
                        vec![]
                    };
                    return self.node(start, Kind::Measure(q, who));
                }
                if called {
                    let known = Quantity::ALL.iter().map(|q| q.symbol());
                    let known = known.chain(Function::ALL.iter().map(|f| f.symbol()));
                    return Err(Error::unknown("quantity or function", &w, known, span));
                }
                self.node(start, Kind::Name(w))
            }
            TokenKind::Text(name) => Err(Error::new(
                format!("\"{name}\" is an object. Say what to measure, as in r(\"{name}\")."),
                span,
            )),
            _ => Err(Error::new("Expected a value here.", span)),
        }
    }

    /// The rest of a bracket, with commas between the items.
    fn list<T>(&mut self, item: impl Fn(&mut Self) -> Result<T, Error>) -> Result<Vec<T>, Error> {
        let mut out = vec![item(self)?];
        while self.take(',') {
            out.push(item(self)?);
        }
        self.expect(')', "to close the bracket")?;
        Ok(out)
    }

    // ---- units ----------------------------------------------------------

    /// A unit right after a number or bracket: `kg m^2/s`, with no space around
    /// the slash. So `6 N/m` is a stiffness and `6 N / m` divides by a mass.
    fn unit(&mut self) -> Result<Option<Unit>, Error> {
        let start = self.here().start;
        let Some(first) = self.peek_unit(0) else { return Ok(None) };
        self.at += 1;
        let mut unit = self.unit_power(Unit::ONE, first, 1)?;
        let mut divided = false;
        loop {
            let glued = |p: &Self, i: usize| p.tokens.get(p.at + i).is_some_and(|t| !t.spaced);
            if self.is_symbol('/')
                && glued(self, 0)
                && glued(self, 1)
                && let Some(u) = self.peek_unit(1)
            {
                self.at += 2;
                unit = self.unit_power(unit, u, -1)?;
                divided = true;
                continue;
            }
            let dot = usize::from(self.is_symbol('·'));
            let Some(u) = self.peek_unit(dot) else { return Ok(Some(unit)) };
            self.at += 1 + dot;
            if divided {
                return Err(Error::new(
                    "It is not clear whether this last unit is divided or multiplied. Put a / before it, or \
                     move it to the front.",
                    start..self.last_end(),
                ));
            }
            unit = self.unit_power(unit, u, 1)?;
        }
    }

    fn peek_unit(&self, ahead: usize) -> Option<Unit> {
        Unit::named(self.tokens.get(self.at + ahead)?.word()?)
    }

    fn unit_power(&mut self, so_far: Unit, unit: Unit, sign: i32) -> Result<Unit, Error> {
        let start = self.last_end();
        if self.is_symbol('(') && !self.peek().unwrap().spaced {
            return Err(Error::new("Write * between a number and what it multiplies.", self.here()));
        }
        let mut power = 1;
        if let Some(n) = self.raised() {
            power = n;
        } else if self.take('^') {
            let minus = self.take('-');
            power = match self.advance().map(|t| t.kind) {
                Some(TokenKind::Number(n, _)) if n == n.trunc() && n < 100.0 => n as i32,
                _ => {
                    return Err(Error::new("The power of a unit is a whole number.", start..self.last_end()));
                }
            };
            if minus {
                power = -power;
            }
        }
        let made = power.checked_mul(sign).and_then(|n| so_far.times(unit, n));
        made.ok_or_else(|| Error::new("This power is too large.", start..self.last_end()))
    }

    // ---- objects and observers ------------------------------------------

    /// An object, `system`, `system(a, b)`, `cm(a, b)` or `everything`.
    pub fn who(&mut self) -> Result<Who, Error> {
        let span = self.here();
        let kind = match self.advance().map(|t| t.kind) {
            Some(TokenKind::Text(name)) => WhoKind::Named(name),
            Some(TokenKind::Word(w)) => match w.as_str() {
                "system" | "cm" if self.take('(') => {
                    let all = self.deeper(|p| p.list(Self::who))?;
                    if w == "cm" { WhoKind::Centre(all) } else { WhoKind::System(all) }
                }
                "system" => WhoKind::Chosen,
                "everything" => WhoKind::Everything,
                _ => WhoKind::Named(w),
            },
            _ => return Err(Error::new("Expected the name of an object.", span)),
        };
        Ok(Who { kind, span: span.start..self.last_end() })
    }

    /// What follows an `@`: an object, or `turning(object)` for axes that turn
    /// with it.
    pub fn observer(&mut self) -> Result<By, Error> {
        let next_is_bracket = self.tokens.get(self.at + 1).is_some_and(|t| t.is('('));
        let turning = next_is_bracket && self.take_word("turning");
        if turning {
            self.at += 1;
        }
        let who = self.who()?;
        if turning {
            self.expect(')', "to close the bracket")?;
        }
        Ok(By { who, turning })
    }
}
