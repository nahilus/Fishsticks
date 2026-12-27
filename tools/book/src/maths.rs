//! MathML into the app's own notation for formulas.

use roxmltree::Node;

fn name<'a>(n: &Node<'a, '_>) -> &'a str {
    n.tag_name().name()
}

fn parts<'a, 'i>(n: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    n.children().filter(Node::is_element).collect()
}

/// A formula on one line. Rows of a table are parted by semicolons.
pub fn formula(math: Node) -> String {
    clean(&inside(math))
}

/// A formula that stands alone: one for each row, if its rows are steps.
pub fn lines(math: Node) -> Vec<String> {
    let mut n = math;
    // The table may be wrapped in rows and styles that hold nothing else.
    while let [one] = parts(n)[..] {
        n = one;
        if name(&n) == "mtable" {
            let rows = parts(n).into_iter().map(|r| clean(&inside(r)));
            return rows.filter(|r| !r.is_empty()).collect();
        }
    }
    Some(formula(math)).into_iter().filter(|f| !f.is_empty()).collect()
}

fn clean(f: &str) -> String {
    let f = f.split_whitespace().collect::<Vec<_>>().join(" ");
    // Punctuation of the sentence around it.
    f.trim_end_matches([' ', ',', '.', ';']).trim().to_owned()
}

fn inside(n: Node) -> String {
    parts(n).into_iter().map(one).collect()
}

fn upright(text: &str) -> String {
    let text = text.replace('"', "″").replace(['\u{a0}', '\n'], " ");
    if text.trim().is_empty() { " ".into() } else { format!("\"{text}\"") }
}

fn sign(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '-' | '–' | '—' => "−".into(),
            '*' => "·".into(),
            '⋅' | '∙' | '•' => "·".into(),
            '{' | '}' | '_' | '^' | '"' => format!("\"{c}\""),
            '→' | '⇒' | '⇔' | '↔' | '≪' | '≫' | '≡' | '≅' | '≃' | '∼' | '≠' | '<' | '>' =>
            {
                format!(" {c} ")
            }
            '\u{2061}'..='\u{2064}' | '\u{200b}' => String::new(),
            c => c.into(),
        })
        .collect()
}

fn letters(text: &str) -> String {
    let text = text.trim();
    match text.chars().count() {
        0 => String::new(),
        1 => sign(text),
        _ if text == "sin" || text == "cos" => format!("{text} "),
        _ => upright(text),
    }
}

fn accent(n: Node) -> String {
    let p = parts(n);
    let [base, over] = p[..] else { return inside(n) };
    let base = one(base);
    match inside_text(over).trim() {
        "→" => format!("vec{{{base}}}"),
        "^" | "ˆ" => format!("hat{{{base}}}"),
        "–" | "¯" | "−" | "—" | "-" => format!("bar{{{base}}}"),
        "˜" | "~" => base,
        _ => format!("{base}^{{{}}}", one(over)),
    }
}

fn inside_text(n: Node) -> String {
    n.descendants().filter_map(|d| d.text().filter(|_| d.is_text())).collect()
}

fn one(n: Node) -> String {
    let p = parts(n);
    let at = |i: usize| p.get(i).map(|&c| one(c)).unwrap_or_default();
    match name(&n) {
        "mi" => letters(&inside_text(n)),
        "mn" => inside_text(n).trim().into(),
        "mo" => sign(inside_text(n).trim()),
        "mtext" | "ms" => {
            let text = inside_text(n);
            let short = text.trim();
            // Signs and brackets are often written as text.
            if !short.is_empty() && !short.chars().any(char::is_alphabetic) {
                sign(&text)
            } else {
                upright(&text)
            }
        }
        "mspace" => " ".into(),
        "msub" | "munder" => format!("{}_{{{}}}", at(0), at(1)),
        "msup" => format!("{}^{{{}}}", at(0), at(1)),
        "msubsup" | "munderover" => format!("{}_{{{}}}^{{{}}}", at(0), at(1), at(2)),
        "mfrac" => format!("frac{{{}}}{{{}}}", at(0), at(1)),
        "msqrt" => format!("sqrt{{{}}}", inside(n)),
        "mroot" => format!("({})^{{1/{}}}", at(0), at(1)),
        "mover" => accent(n),
        "mtable" => p.iter().map(|&r| clean(&one(r))).collect::<Vec<_>>().join("; "),
        "mtr" => p.iter().map(|&c| one(c)).collect::<Vec<_>>().join(" "),
        "annotation" | "annotation-xml" => String::new(),
        _ => inside(n),
    }
}
