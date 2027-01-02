//! Units, vectors and formulas that say who is measuring.
//! See docs/app/measuring.md.
//!
//! This crate knows the language, not the world. Whoever evaluates a formula
//! supplies a [`Source`] that can find objects and measure them.

mod arrow;
mod error;
mod eval;
mod formula;
mod lexer;
mod parser;
mod unit;
mod value;

pub use arrow::Find;
pub use error::{Error, nearest};
pub use eval::{Answer, Source};
pub use formula::{By, Formula, Function, Quantity, Who};
pub use lexer::{Token, TokenKind, words};
pub use parser::{Parser, RESERVED, is_reserved};
pub use unit::{Dim, Unit};
pub use value::{Data, Value, exact_number};
