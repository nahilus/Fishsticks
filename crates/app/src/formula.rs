//! Formulas set as in print: slanted letters, raised and lowered parts,
//! fractions, roots and arrows over vectors.
//!
//! The notation is a small one of our own. `_` lowers and `^` raises the next
//! letter, number or `{group}`. `frac{a}{b}` is a fraction, `sqrt{a}` a root,
//! `vec{a}` has an arrow on top, `hat{a}` a hat and `bar{a}` a line. Text in `"quotes"` stays
//! upright. `sin` and `cos` do too.

use crate::theme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{
    self, Align, Color32, FontId, Pos2, Response, Sense, Shape, Stroke, TextFormat, Ui, Vec2,
};

#[derive(Clone, Debug, PartialEq)]
enum Part {
    /// Slanted if it stands for a quantity.
    Text(String, bool),
    /// With room on both sides, such as `=`.
    Sign(char),
    Gap,
    Script {
        low: Option<Row>,
        high: Option<Row>,
    },
    Fraction(Row, Row),
    Root(Row),
    Arrow(Row),
    Hat(Row),
    Bar(Row),
    /// An integral once round, for which no font here has a sign.
    Loop,
}

type Row = Vec<Part>;

const UPRIGHT: [&str; 2] = ["sin", "cos"];
const SIGNS: &str = "=+−±≤≥≈×·∝";

struct Reader {
    text: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.text.get(self.at).copied()
    }

    fn take(&mut self, word: &str) -> bool {
        let found = self.text[self.at..].iter().copied().take(word.chars().count()).eq(word.chars());
        self.at += if found { word.chars().count() } else { 0 };
        found
    }

    fn group(&mut self) -> Result<Row, String> {
        if !self.take("{") {
            return Err(format!("expected {{ at letter {}", self.at));
        }
        let row = self.row()?;
        if self.take("}") { Ok(row) } else { Err("a { is not closed".into()) }
    }

    /// What `_` and `^` act on: a group, a number or one letter.
    fn next_one(&mut self) -> Result<Row, String> {
        match self.peek() {
            Some('{') => self.group(),
            Some(c) if !"}_^ \"".contains(c) => {
                self.at += 1;
                Ok(vec![Part::Text(c.into(), c.is_alphabetic())])
            }
            _ => Err("nothing to raise or lower".into()),
        }
    }

    fn row(&mut self) -> Result<Row, String> {
        let mut out: Row = vec![];
        while let Some(c) = self.peek() {
            if c == '}' {
                break;
            }
            if self.take("frac{") {
                self.at -= 1;
                out.push(Part::Fraction(self.group()?, self.group()?));
            } else if self.take("sqrt{") {
                self.at -= 1;
                out.push(Part::Root(self.group()?));
            } else if self.take("vec{") {
                self.at -= 1;
                out.push(Part::Arrow(self.group()?));
            } else if self.take("hat{") {
                self.at -= 1;
                out.push(Part::Hat(self.group()?));
            } else if self.take("bar{") {
                self.at -= 1;
                out.push(Part::Bar(self.group()?));
            } else if let Some(word) = UPRIGHT.into_iter().find(|w| self.take(w)) {
                out.extend([Part::Text(word.into(), false), Part::Gap]);
            } else {
                self.at += 1;
                self.letter(c, &mut out)?;
            }
        }
        Ok(out)
    }

    fn letter(&mut self, c: char, out: &mut Row) -> Result<(), String> {
        match c {
            '"' => {
                let rest = &self.text[self.at..];
                let end = rest.iter().position(|&c| c == '"').ok_or("a \" is not closed")?;
                out.push(Part::Text(rest[..end].iter().collect(), false));
                self.at += end + 1;
            }
            '_' | '^' => {
                let part = Some(self.next_one()?);
                let (low, high) = if c == '_' { (part, None) } else { (None, part) };
                // A lowered and a raised part share one place.
                match out.last_mut() {
                    Some(Part::Script { high: h @ None, .. }) if high.is_some() => *h = high,
                    Some(Part::Script { low: l @ None, .. }) if low.is_some() => *l = low,
                    _ => out.push(Part::Script { low, high }),
                }
            }
            '{' => return Err("a { with nothing before it".into()),
            '∮' => out.push(Part::Loop),
            ' ' if out.last() == Some(&Part::Gap) => {}
            ' ' => out.push(Part::Gap),
            c if SIGNS.contains(c) => {
                // A sign with nothing on its left belongs to what follows.
                let quantity = out.iter().rev().find(|p| **p != Part::Gap);
                let alone = match quantity {
                    None | Some(Part::Sign(_)) => true,
                    Some(Part::Text(t, _)) => t.ends_with(['(', ',']),
                    _ => false,
                };
                out.push(if alone { Part::Text(c.into(), false) } else { Part::Sign(c) });
            }
            c => {
                let slanted = c.is_alphabetic() && !"ΔΣ∂".contains(c);
                match out.last_mut() {
                    Some(Part::Text(t, s)) if *s == slanted => t.push(c),
                    _ => out.push(Part::Text(c.into(), slanted)),
                }
            }
        }
        Ok(())
    }
}

fn read(formula: &str) -> Result<Row, String> {
    let mut r = Reader { text: formula.chars().collect(), at: 0 };
    let row = r.row()?;
    if r.at == r.text.len() { Ok(row) } else { Err("a } too many".into()) }
}

/// One line of text, for reading aloud and for searching.
pub fn plain(formula: &str) -> String {
    fn row(out: &mut String, parts: &Row) {
        let inner = |parts: &Row| {
            let mut s = String::new();
            row(&mut s, parts);
            if s.chars().count() > 1 { format!("({s})") } else { s }
        };
        for p in parts {
            match p {
                Part::Text(t, _) => *out += t,
                Part::Sign(c) => *out += &format!(" {c} "),
                Part::Gap => out.push(' '),
                Part::Script { low, high } => {
                    if let Some(l) = low {
                        *out += &format!("_{}", inner(l));
                    }
                    if let Some(h) = high {
                        *out += &format!("^{}", inner(h));
                    }
                }
                Part::Fraction(a, b) => *out += &format!("{}/{}", inner(a), inner(b)),
                Part::Root(a) => *out += &format!("√{}", inner(a)),
                Part::Arrow(a) | Part::Hat(a) | Part::Bar(a) => row(out, a),
                Part::Loop => out.push('∮'),
            }
        }
    }
    let mut out = String::new();
    row(&mut out, &read(formula).unwrap_or_else(|_| vec![Part::Text(formula.into(), false)]));
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A piece that is laid out. Its shapes stand on the line y = 0, from x = 0.
struct Laid {
    wide: f32,
    up: f32,
    down: f32,
    shapes: Vec<Shape>,
}

struct Setter<'a> {
    painter: &'a egui::Painter,
    ink: Color32,
}

impl Setter<'_> {
    fn text(&self, text: &str, size: f32, slanted: bool) -> Laid {
        let format =
            TextFormat { italics: slanted, ..TextFormat::simple(FontId::proportional(size), self.ink) };
        let galley = self.painter.layout_job(LayoutJob::single_section(text.into(), format));
        let base = galley.rows.first().and_then(|r| r.glyphs.first()).map_or(size, |g| g.pos.y);
        // Slanted letters lean over what follows.
        let wide = galley.size().x + if slanted { 0.06 * size } else { 0.0 };
        let shapes = vec![Shape::galley(Pos2::new(0.0, -base), galley, self.ink)];
        Laid { wide, up: 0.74 * size, down: 0.22 * size, shapes }
    }

    fn line(&self, points: &[[f32; 2]], size: f32) -> Shape {
        let points = points.iter().map(|&[x, y]| Pos2::new(x, y)).collect();
        Shape::line(points, Stroke::new((0.065 * size).max(1.0), self.ink))
    }

    fn row(&self, parts: &Row, size: f32) -> Laid {
        let mut out = Laid { wide: 0.0, up: 0.74 * size, down: 0.22 * size, shapes: vec![] };
        for (i, part) in parts.iter().enumerate() {
            // Signs bring their own room.
            let beside = |j: Option<usize>| j.and_then(|j| parts.get(j));
            if *part == Part::Gap
                && [beside(i.checked_sub(1)), beside(Some(i + 1))]
                    .iter()
                    .any(|p| matches!(p, Some(Part::Sign(_)) | None))
            {
                continue;
            }
            let before = i.checked_sub(1).map(|j| &parts[j]);
            let laid = self.part(part, before, size);
            out.up = out.up.max(laid.up);
            out.down = out.down.max(laid.down);
            for mut s in laid.shapes {
                s.translate(Vec2::new(out.wide, 0.0));
                out.shapes.push(s);
            }
            out.wide += laid.wide;
        }
        out
    }

    fn part(&self, part: &Part, before: Option<&Part>, size: f32) -> Laid {
        let small = (0.7 * size).max(9.0);
        let shift = |laid: &mut Laid, x: f32, y: f32| {
            laid.shapes.iter_mut().for_each(|s| s.translate(Vec2::new(x, y)));
        };
        match part {
            Part::Text(t, slanted) => self.text(t, size, *slanted),
            Part::Gap => Laid { wide: 0.2 * size, up: 0.0, down: 0.0, shapes: vec![] },
            Part::Sign(c) => {
                let mut laid = self.text(&c.to_string(), size, false);
                let room = if "×·".contains(*c) { 0.14 } else { 0.26 } * size;
                shift(&mut laid, room, 0.0);
                Laid { wide: laid.wide + 2.0 * room, ..laid }
            }
            Part::Script { low, high } => {
                // Beside something tall, such as a bracketed fraction, as beside a letter.
                let tall = matches!(before, Some(Part::Fraction(..) | Part::Root(_)));
                let mut out = Laid { wide: 0.0, up: 0.0, down: 0.0, shapes: vec![] };
                for (part, y) in [(low, 0.24 * size), (high, if tall { -0.9 } else { -0.4 } * size)] {
                    let Some(part) = part else { continue };
                    let mut laid = self.row(part, small);
                    shift(&mut laid, 0.03 * size, y);
                    out.wide = out.wide.max(laid.wide + 0.07 * size);
                    out.up = out.up.max(laid.up - y);
                    out.down = out.down.max(laid.down + y);
                    out.shapes.extend(laid.shapes);
                }
                out
            }
            Part::Fraction(a, b) => {
                let inner = (0.88 * size).max(9.0);
                let (mut a, mut b) = (self.row(a, inner), self.row(b, inner));
                let (edge, bar) = (0.1 * size, -0.28 * size);
                let wide = a.wide.max(b.wide) + 4.0 * edge;
                let (above, below) = (bar - a.down - 0.04 * size, bar + b.up + 0.12 * size);
                let (left, right) = ((wide - a.wide) / 2.0, (wide - b.wide) / 2.0);
                shift(&mut a, left, above);
                shift(&mut b, right, below);
                let mut shapes = vec![self.line(&[[edge, bar], [wide - edge, bar]], size)];
                let up = a.up + a.down + 0.04 * size - bar;
                let down = b.up + b.down + 0.12 * size + bar;
                shapes.extend(a.shapes.into_iter().chain(b.shapes));
                Laid { wide, up, down, shapes }
            }
            Part::Root(a) => {
                let mut a = self.row(a, size);
                let (top, left) = (-a.up - 0.12 * size, 0.55 * size);
                shift(&mut a, left, 0.0);
                let wide = left + a.wide + 0.08 * size;
                let (low, hook) = (a.down * 0.8, (a.down - a.up) * 0.35);
                a.shapes.push(self.line(
                    &[
                        [0.06 * size, hook + 0.06 * size],
                        [0.17 * size, hook],
                        [0.32 * size, low],
                        [0.5 * size, top],
                        [wide, top],
                    ],
                    size,
                ));
                Laid { wide: wide + 0.08 * size, up: 0.2 * size - top, ..a }
            }
            Part::Arrow(a) => {
                let mut a = self.row(a, size);
                // A small letter has its arrow closer.
                let y = -a.up - 0.08 * size;
                let (l, r) = (0.1 * size, (a.wide + 0.06 * size).max(0.5 * size));
                a.shapes.push(self.line(&[[l, y], [r, y]], size));
                let d = 0.13 * size;
                a.shapes.push(self.line(&[[r - d, y - d], [r, y], [r - d, y + d]], size));
                Laid { up: a.up + 0.24 * size, wide: a.wide.max(r) + 0.02 * size, ..a }
            }
            Part::Hat(a) => {
                let mut a = self.row(a, size);
                let (x, y, d) = (a.wide / 2.0 + 0.04 * size, -0.68 * size, 0.14 * size);
                a.shapes.push(self.line(&[[x - d, y + d], [x, y], [x + d, y + d]], size));
                a
            }
            Part::Bar(a) => {
                let mut a = self.row(a, size);
                let y = -a.up - 0.04 * size;
                a.shapes.push(self.line(&[[0.08 * size, y], [a.wide, y]], size));
                Laid { up: a.up + 0.12 * size, ..a }
            }
            Part::Loop => {
                let mut laid = self.text("∫", size, false);
                let middle = Pos2::new(laid.wide / 2.0, -0.28 * size);
                laid.shapes.push(Shape::circle_stroke(middle, 0.17 * size, Stroke::new(1.0, self.ink)));
                laid
            }
        }
    }
}

/// Show a formula. It shrinks if it would not fit.
pub fn show(ui: &mut Ui, formula: &str, size: f32) -> Response {
    let row = read(formula).unwrap_or_else(|_| vec![Part::Text(formula.into(), false)]);
    let room = ui.available_width();
    set(ui, &row, formula, size, room, 0.5)
}

fn set(ui: &mut Ui, row: &Row, formula: &str, size: f32, room: f32, least: f32) -> Response {
    let setter = Setter { painter: ui.painter(), ink: theme::INK };
    let mut laid = setter.row(row, size);
    if laid.wide > room && room > 0.0 {
        laid = setter.row(row, size * (room / laid.wide).max(least) * 0.98);
    }
    let edge = 2.0;
    let high = laid.up + laid.down + 2.0 * edge;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(laid.wide, high), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, plain(formula)));
    let from = rect.min + Vec2::new(0.0, edge + laid.up);
    ui.painter().extend(laid.shapes.into_iter().map(|mut s| {
        s.translate(from.to_vec2());
        s
    }));
    response
}

/// Show a long formula on as many lines as it needs. A new one starts at a sign.
pub fn lines(ui: &mut Ui, formula: &str, size: f32) {
    let row = read(formula).unwrap_or_else(|_| vec![Part::Text(formula.into(), false)]);
    let room = ui.available_width();
    let mut lines: Vec<Row> = vec![vec![]];
    let mut piece: Row = vec![];
    let wide = |ui: &Ui, row: &Row| Setter { painter: ui.painter(), ink: theme::INK }.row(row, size).wide;
    for (i, part) in row.iter().enumerate() {
        piece.push(part.clone());
        let ends = matches!(row.get(i + 1), None | Some(Part::Sign('=' | '+' | '−' | '≈' | '≤' | '≥')));
        if ends || part == &Part::Text(";".into(), false) {
            let last = lines.last_mut().expect("never empty");
            let both: Row = last.iter().chain(&piece).cloned().collect();
            if last.is_empty() || wide(ui, &both) <= room {
                *last = both;
                piece.clear();
            } else {
                lines.push(std::mem::take(&mut piece));
            }
        }
    }
    for (i, line) in lines.iter().enumerate() {
        // One very long fraction can be slid along rather than become too small.
        if wide(ui, line) * 0.75 > room {
            let all = egui::ScrollArea::horizontal().id_salt((formula, i));
            all.show(ui, |ui| set(ui, line, formula, size, f32::INFINITY, 1.0));
        } else {
            set(ui, line, formula, size, room, 0.5);
        }
    }
}

/// Where a piece of a formula stands in a line of text.
#[derive(Clone, Copy, PartialEq)]
enum Level {
    Line,
    Low,
    High,
}

/// A row as pieces of running text: what, whether it slants, and where it is.
/// `None` if it needs more height than a line of text has.
fn flat(parts: &Row, at: Level) -> Option<Vec<(String, bool, Level)>> {
    let mut out = vec![];
    for part in parts {
        match part {
            Part::Text(t, slanted) => out.push((t.clone(), *slanted, at)),
            Part::Sign(c) => out.push((format!(" {c} "), false, at)),
            Part::Gap => out.push((" ".into(), false, at)),
            Part::Script { low: Some(row), high: None } if at == Level::Line => {
                out.extend(flat(row, Level::Low)?);
            }
            Part::Script { low: None, high: Some(row) } if at == Level::Line => {
                out.extend(flat(row, Level::High)?);
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Running text with formulas between ⟦ and ⟧.
pub fn paragraph(ui: &mut Ui, text: &str, size: f32) {
    let look = |italics, level| {
        let (size, valign) = match level {
            Level::Line => (size, Align::BOTTOM),
            Level::Low => (0.72 * size, Align::BOTTOM),
            Level::High => (0.72 * size, Align::TOP),
        };
        TextFormat { italics, valign, ..TextFormat::simple(FontId::proportional(size), theme::INK) }
    };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut job = LayoutJob::default();
        for (i, piece) in text.split(['⟦', '⟧']).enumerate() {
            if i % 2 == 0 {
                job.append(piece, 0.0, look(false, Level::Line));
                continue;
            }
            let row = read(piece).unwrap_or_else(|_| vec![Part::Text(piece.into(), false)]);
            if let Some(flat) = flat(&row, Level::Line) {
                flat.into_iter().for_each(|(t, slanted, at)| job.append(&t, 0.0, look(slanted, at)));
            } else {
                ui.label(std::mem::take(&mut job));
                let all = ui.max_rect().width();
                let wide = Setter { painter: ui.painter(), ink: theme::INK }.row(&row, size).wide;
                if wide <= all {
                    set(ui, &row, piece, size, all, 1.0);
                } else {
                    ui.end_row();
                    ui.allocate_ui(Vec2::new(all, 0.0), |ui| ui.vertical(|ui| lines(ui, piece, size)));
                    ui.end_row();
                }
            }
        }
        if !job.is_empty() {
            ui.label(job);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_session::notes;

    /// The formula at the start of `F: force (N)`, and the rest.
    fn all() -> impl Iterator<Item = &'static str> {
        let letters = |s: &'static String| s.split_once(": ").expect("letter: meaning").0;
        notes()
            .iter()
            .flat_map(move |n| n.formulas.iter().map(String::as_str).chain(n.symbols.iter().map(letters)))
    }

    #[test]
    fn every_formula_can_be_read() {
        for f in all() {
            assert!(read(f).is_ok(), "{f}: {:?}", read(f));
        }
    }

    #[test]
    fn every_formula_of_the_book_can_be_read() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let book = fs_ask::university_physics();
        let (mut text, mut wrong) = (String::new(), vec![]);
        for b in book.passages.iter().flat_map(|p| &p.blocks) {
            let alone = matches!(b, fs_ask::Block::Formula(_));
            for (i, piece) in b.text().split(['⟦', '⟧']).enumerate() {
                if alone || i % 2 == 1 {
                    text += &plain(piece);
                    read(piece).is_err().then(|| wrong.push(piece));
                } else {
                    text += piece;
                }
            }
        }
        for d in &book.definitions {
            text += &(d.term.clone() + &d.meaning);
        }
        assert!(wrong.is_empty(), "{wrong:?}");
        let mut missing = std::collections::BTreeSet::new();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let font = FontId::proportional(14.0);
            missing = ui.fonts_mut(|f| text.chars().filter(|&c| !f.has_glyph(&font, c)).collect());
        });
        out.textures_delta.clear();
        missing.retain(|c| !"⟦⟧∮".contains(*c));
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn mistakes_are_found() {
        for wrong in ["frac{a}", "a_", "sqrt{a", "a}", "{a}", "\"a"] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn plain_text_keeps_the_meaning() {
        assert_eq!(plain("K = frac{1}{2}mv^2"), "K = 1/2mv^2");
        assert_eq!(plain("T = 2πsqrt{frac{L}{g}}"), "T = 2π√(L/g)");
        assert_eq!(plain("vec{F}_{12} = −vec{F}_{21}"), "F_(12) = −F_(21)");
    }

    /// Everything a formula paints, in one string.
    #[test]
    fn no_formula_shows_empty_boxes() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut missing = String::new();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let font = FontId::proportional(14.0);
            let text: String = all().map(|f| plain(f).replace('∮', "∫")).collect();
            missing = ui.fonts_mut(|f| text.chars().filter(|&c| !f.has_glyph(&font, c)).collect());
        });
        out.textures_delta.clear();
        assert_eq!(missing, "");
    }
}
