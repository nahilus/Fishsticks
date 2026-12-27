//! Turns the source of OpenStax University Physics into the passages that the
//! app searches. See docs/app/ask.md.
//!
//!     cargo run --release -p book -- SOURCE books/university-physics/book.bin

mod maths;

use fs_ask::{Block, Book, Definition, Passage, Section};
use maths::formula;
use roxmltree::{Document, Node};
use std::collections::HashMap;
use std::path::Path;

/// About how many words a passage has.
const LONG: usize = 170;

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn child<'a>(n: Node<'a, 'a>, name: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name_any(name))
}

trait Named {
    fn has_tag_name_any(&self, name: &str) -> bool;
}

impl Named for Node<'_, '_> {
    /// The name alone, whatever its namespace.
    fn has_tag_name_any(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}

/// What a sentence calls the thing it points to, now that it has no number.
fn pointed_to(kinds: &HashMap<String, &'static str>, target: &str) -> &'static str {
    kinds.get(target).copied().unwrap_or("the book")
}

struct Reader {
    kinds: HashMap<String, &'static str>,
}

impl Reader {
    fn text(&self, n: Node) -> String {
        let mut out = String::new();
        self.gather(n, &mut out);
        tidy(&out)
    }

    fn gather(&self, n: Node, out: &mut String) {
        for c in n.children() {
            if c.is_text() {
                out.push_str(c.text().unwrap_or(""));
                continue;
            }
            match c.tag_name().name() {
                "math" => {
                    let f = formula(c);
                    if !f.is_empty() {
                        out.push_str(&format!("⟦{f}⟧"));
                    }
                }
                "link" if !c.has_children() => {
                    if let Some(target) = c.attribute("target-id") {
                        let name = pointed_to(&self.kinds, target);
                        let start = out.trim_end().is_empty() || out.trim_end().ends_with(['.', '?', '!']);
                        if start {
                            out.push_str(&name[..1].to_uppercase());
                            out.push_str(&name[1..]);
                        } else {
                            out.push_str(name);
                        }
                    }
                }
                "newline" | "space" => out.push(' '),
                "sup" => self.script('^', c, out),
                "sub" => self.script('_', c, out),
                "footnote" | "media" | "figure" | "note" | "table" | "exercise" | "title" | "label"
                | "equation" | "list" | "iframe" => {}
                _ => self.gather(c, out),
            }
        }
    }

    fn script(&self, sign: char, n: Node, out: &mut String) {
        let inside = self.text(n).replace(['⟦', '⟧', '"'], "");
        out.push_str(&format!("⟦{sign}{{\"{inside}\"}}⟧"));
    }

    fn blocks(&self, n: Node, out: &mut Vec<Block>) {
        let mut push = |b: Block| {
            if !b.text().is_empty() {
                out.push(b);
            }
        };
        match n.tag_name().name() {
            "para" => {
                push(Block::Text(self.text(n)));
                for c in n.children().filter(|c| ["equation", "list"].iter().any(|k| c.has_tag_name_any(k))) {
                    self.blocks(c, out);
                }
            }
            "equation" => {
                for m in n.descendants().filter(|c| c.has_tag_name_any("math")) {
                    maths::lines(m).into_iter().for_each(|f| push(Block::Formula(tidy(&f))));
                }
            }
            "list" => {
                for i in n.children().filter(|c| c.has_tag_name_any("item")) {
                    let mut text = self.text(i);
                    for e in i.children().filter(|c| c.has_tag_name_any("equation")) {
                        for m in e.descendants().filter(|c| c.has_tag_name_any("math")) {
                            text += &format!(" ⟦{}⟧", formula(m));
                        }
                    }
                    push(Block::Item(tidy(&text)));
                }
            }
            _ => {}
        }
    }
}

/// Letters that the app's fonts lack, and others that say the same.
const ALIKE: [(&str, &str); 15] = [
    ("ϕ", "φ"),
    ("ϵ", "ε"),
    ("ϑ", "θ"),
    ("ϒ", "Υ"),
    ("ʎ", "λ"),
    ("ℏ", "ħ"),
    ("\u{2329}", "⟨"),
    ("\u{232a}", "⟩"),
    ("\u{3008}", "⟨"),
    ("\u{3009}", "⟩"),
    ("≪", "<<"),
    ("≫", ">>"),
    ("∥", "||"),
    ("⊥", "⟂"),
    ("∯", "∮"),
];

fn tidy(text: &str) -> String {
    let mut s = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for (from, to) in ALIKE {
        s = s.replace(from, to);
    }
    for end in [",", ".", ";", ":", ")"] {
        s = s.replace(&format!(" {end}"), end);
    }
    s
}

fn words(blocks: &[Block]) -> usize {
    blocks.iter().map(|b| b.text().split_whitespace().count()).sum()
}

/// Cut a run of blocks into passages, never between a formula and the text
/// that leads to it, or before a text that carries on with "where".
fn cut(blocks: Vec<Block>) -> Vec<Vec<Block>> {
    let mut out: Vec<Vec<Block>> = vec![vec![]];
    for b in blocks {
        let carries_on = match &b {
            Block::Text(t) => t.starts_with(|c: char| c.is_lowercase()),
            _ => true,
        };
        let now = out.last_mut().expect("never empty");
        let leads = now.last().is_some_and(|l| l.text().ends_with(':'));
        let size = words(now);
        if !carries_on && !leads && size + words(std::slice::from_ref(&b)) / 2 > LONG {
            out.push(vec![b]);
        } else {
            now.push(b);
        }
    }
    if out.len() > 1 && words(&out[out.len() - 1]) < 50 {
        let last = out.pop().expect("more than one");
        out.last_mut().expect("one is left").extend(last);
    }
    out.retain(|p| words(p) >= 12);
    out
}

fn module(source: &Path, name: &str, chapter: &str, number: String, volume: u8, book: &mut Book) {
    let text = read(&source.join("modules").join(name).join("index.cnxml"));
    let doc = Document::parse(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
    let root = doc.root_element();
    let mut kinds = HashMap::new();
    for n in root.descendants().filter(|n| n.is_element()) {
        let kind = match n.tag_name().name() {
            "figure" => "the book's figure",
            "equation" => "the equation",
            "example" => "the example",
            "table" => "the book's table",
            "note" => "the note",
            "section" | "para" => "the book's text",
            _ => continue,
        };
        n.attribute("id").map(|id| kinds.insert(id.to_owned(), kind));
    }
    let reader = Reader { kinds };
    let title = child(root, "title").map(|t| reader.text(t)).expect("every module has a title");
    let section = u16::try_from(book.sections.len()).expect("few sections");
    let own = if number.contains('.') { title.clone() } else { chapter.to_owned() };
    book.sections.push(Section { volume, chapter: chapter.into(), number, title: own.clone() });

    let mut runs: Vec<(String, Vec<Block>)> = vec![(own, vec![])];
    let content = child(root, "content").expect("every module has content");
    walk(&reader, content, &mut runs);
    for (heading, blocks) in runs {
        for blocks in cut(blocks) {
            book.passages.push(Passage { section, heading: heading.clone(), blocks });
        }
    }
    for d in root.descendants().filter(|n| n.has_tag_name_any("definition")) {
        let part = |name| child(d, name).map(|n| reader.text(n)).unwrap_or_default();
        let (term, meaning) = (part("term"), part("meaning"));
        if !term.is_empty() && !meaning.is_empty() {
            book.definitions.push(Definition { term, meaning, section });
        }
    }
}

fn walk(reader: &Reader, n: Node, runs: &mut Vec<(String, Vec<Block>)>) {
    for c in n.children().filter(Node::is_element) {
        let class = c.attribute("class").unwrap_or("");
        match c.tag_name().name() {
            // Exercises, summaries and lists of formulas at the end.
            "section" if !class.is_empty() => {}
            "section" => {
                let above = runs.last().expect("never empty").0.clone();
                let title = child(c, "title").map_or(above.clone(), |t| reader.text(t));
                runs.push((title, vec![]));
                walk(reader, c, runs);
                runs.push((above, vec![]));
            }
            "example" => {
                let above = runs.last().expect("never empty").0.clone();
                let title = c.descendants().find(|n| n.has_tag_name_any("title"));
                runs.push((
                    title.map_or("Example".into(), |t| format!("Example: {}", reader.text(t))),
                    vec![],
                ));
                walk(reader, c, runs);
                runs.push((above, vec![]));
            }
            // Laws in a frame, and ways to solve problems. Not links or exercises.
            "note" if class.contains("equation-callout") || class == "problem-solving" => {
                let title = child(c, "title").map(|t| reader.text(t)).filter(|t| !t.is_empty());
                let run = &mut runs.last_mut().expect("never empty").1;
                if let Some(t) = title {
                    run.push(Block::Text(format!("{t}.")));
                }
                walk(reader, c, runs);
            }
            _ => reader.blocks(c, &mut runs.last_mut().expect("never empty").1),
        }
    }
}

fn volume(source: &Path, volume: u8, book: &mut Book) {
    let name = format!("university-physics-volume-{volume}.collection.xml");
    let text = read(&source.join("collections").join(name));
    let doc = Document::parse(&text).expect("the list of modules is XML");
    let holds = |n: &Node| {
        n.has_tag_name_any("subcollection")
            && child(*n, "content").is_some_and(|c| child(c, "module").is_some())
    };
    for (i, c) in doc.descendants().filter(holds).enumerate() {
        let chapter = child(c, "title").and_then(|t| t.text()).expect("chapters have titles");
        let modules =
            child(c, "content").expect("checked").children().filter(|m| m.has_tag_name_any("module"));
        for (j, m) in modules.enumerate() {
            let number = if j == 0 { format!("{}", i + 1) } else { format!("{}.{j}", i + 1) };
            let id = m.attribute("document").expect("modules have ids");
            module(source, id, chapter, number, volume, book);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [source, out] = args.as_slice() else {
        eprintln!("book SOURCE OUT: SOURCE is a clone of openstax/osbooks-university-physics-bundle");
        std::process::exit(2);
    };
    let mut book = Book::default();
    (1..=3).for_each(|v| volume(Path::new(source), v, &mut book));
    let bytes = book.pack();
    std::fs::write(out, &bytes).expect("the pack can be written");
    println!(
        "{} sections, {} passages, {} definitions, {} KB",
        book.sections.len(),
        book.passages.len(),
        book.definitions.len(),
        bytes.len() / 1000
    );
}
