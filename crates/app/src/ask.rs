//! Ask a question, and get a passage of the textbook, the law behind it and
//! scenes to try. See docs/app/ask.md.

use crate::app::Fishsticks;
use crate::lab::LABS;
use crate::mind::Reader;
use crate::notebook::entry;
use crate::{formula, theme};
use eframe::egui::{self, RichText, Ui};
use fs_ask::{Block, Book, Passage, Thought, Vectors, WORDS, Words, best, stems};
use fs_scene::PRESETS;
use fs_session::{Note, lessons, notes};
use std::collections::HashMap;

const EXAMPLES: [&str; 5] = [
    "Why do ships float?",
    "Why does a siren change pitch as it passes?",
    "What is torque?",
    "Does time run slower near a black hole?",
    "Why do astronauts float?",
];

/// Each scene by its id, with a title and a text to find it by.
fn scenes() -> Vec<(&'static str, (String, String))> {
    // A scene is known by its title, its notes, and what its lessons say.
    let mut told: HashMap<String, (String, String)> = HashMap::new();
    for l in lessons().iter() {
        let (title, text) = told.entry(l.scene.clone()).or_default();
        *title += &format!(" {}", l.title);
        for s in &l.steps {
            for t in s.say.iter().chain(&s.ask).chain(&s.because) {
                *text += &format!(" {t}");
            }
        }
    }
    let all = PRESETS.iter().map(|p| (p.id, p.title)).chain(LABS.iter().map(|l| (l.id, l.title)));
    all.map(|(id, title)| {
        let (mut titles, mut text) = told.remove(id).unwrap_or_default();
        titles += &format!(" {title}");
        for n in notes().iter().filter(|n| n.scenes.iter().any(|s| s == id)) {
            let main = n.main_in.iter().any(|s| s == id) || n.scenes.len() == 1;
            let place = if main { &mut titles } else { &mut text };
            *place += &format!(" {}", n.name);
            text += &format!(" {}", n.about);
        }
        (id, (titles, text))
    })
    .collect()
}

/// Everything that can be found, read once when the first question comes.
struct Shelf {
    library: fs_ask::Library,
    /// Ids of scenes, in the order of `scenes`.
    ids: Vec<&'static str>,
    scenes: Words,
    notes: Words,
    /// Where the model puts each scene and note, by name.
    near: Vectors,
}

impl Shelf {
    fn open() -> Self {
        let note = |n: &Note| (n.name.clone(), format!("{} {}", n.about, n.symbols.join(" ")));
        let (ids, texts): (Vec<_>, Vec<_>) = scenes().into_iter().unzip();
        let scenes = Words::new(texts.into_iter());
        let notes = Words::new(notes().iter().map(note));
        let near =
            Vectors::unpack(include_bytes!("../../../topics/vectors.bin")).expect("made by tools/mind");
        Self { library: Default::default(), ids, scenes, notes, near }
    }

    /// `direction` is where the model puts the question, if it is there.
    fn answer(&self, question: &str, direction: Option<&[f32]>) -> Answer {
        let scores = self.library.scores(question, direction);
        let (passages, scenes, note) = if let Some(d) = direction {
            let ours: HashMap<&str, f32> = self.near.alike(d).collect();
            let close = |names: Vec<String>, words: &Words, most| {
                let near = names.iter().map(|n| ours.get(n.as_str()).copied().unwrap_or_default());
                let scores: Vec<f32> =
                    near.zip(words.scores(question)).map(|(near, words)| near + WORDS * words).collect();
                best(&scores, most, 0.95).into_iter().filter(|&i| scores[i] >= CLOSE_OURS).collect::<Vec<_>>()
            };
            let passages = if scores.iter().any(|&s| s >= CLOSE) { best(&scores, 4, 0.8) } else { vec![] };
            let scenes = close(self.ids.iter().map(|id| format!("scene {id}")).collect(), &self.scenes, 2);
            (
                passages,
                scenes,
                close(notes().iter().map(|n| format!("note {}", n.name)).collect(), &self.notes, 1),
            )
        } else {
            // Few of the scenes and notes fit any one question, so these must fit well.
            let least = 2.6 * (stems(question).len() as f32).max(1.0);
            let close = |w: &Words, most| {
                let scores = w.scores(question);
                best(&scores, most, 0.7).into_iter().filter(|&i| scores[i] >= least).collect::<Vec<_>>()
            };
            (best(&scores, 4, 0.5), close(&self.scenes, 2), close(&self.notes, 1))
        };
        Answer {
            question: question.into(),
            definition: self.library.definition(question),
            scenes: scenes.into_iter().map(|i| self.ids[i]).collect(),
            note: note.first().map(|&i| &notes()[i]),
            passages,
            open: 0,
        }
    }
}

/// How alike a question and a passage are at least. Off the subject they reach 0.71.
const CLOSE: f32 = 0.75;
/// The same for scenes and notes. There are few, so the best may still be far off.
const CLOSE_OURS: f32 = 0.8;

struct Answer {
    question: String,
    definition: Option<usize>,
    scenes: Vec<&'static str>,
    note: Option<&'static Note>,
    passages: Vec<usize>,
    /// Which of the passages is shown in full.
    open: usize,
}

#[derive(Default)]
pub struct Ask {
    typed: String,
    shelf: Option<Shelf>,
    answer: Option<Answer>,
    reader: Reader,
    /// A question that the model is reading.
    thought: Option<(String, Thought)>,
}

impl Ask {
    /// The question that the answer on show belongs to.
    pub fn asked(&self) -> Option<String> {
        self.answer.as_ref().map(|a| a.question.clone())
    }

    fn ask(&mut self, question: &str) {
        let question = question.trim();
        self.thought = None;
        if question.is_empty() {
            self.answer = None;
            return;
        }
        self.typed = question.into();
        match self.reader.begin(question) {
            Some(t) => self.thought = Some((question.into(), t)),
            None => self.reply(question, None),
        }
    }

    fn reply(&mut self, question: &str, direction: Option<&[f32]>) {
        self.answer = Some(self.shelf.get_or_insert_with(Shelf::open).answer(question, direction));
    }

    /// Read on for a part of a frame, so that the scene keeps moving.
    fn think(&mut self, ctx: &egui::Context) {
        // With the model there, the answer on show may be a better one.
        if self.reader.listen(ctx)
            && let Some(a) = &self.answer
        {
            let question = a.question.clone();
            self.ask(&question);
        }
        let (Some((question, mut thought)), Some(mind)) = (self.thought.take(), self.reader.mind()) else {
            return;
        };
        let start = web_time::Instant::now();
        while start.elapsed().as_millis() < 12 {
            if let Some(direction) = mind.go_on(&mut thought) {
                return self.reply(&question, Some(&direction));
            }
        }
        self.thought = Some((question, thought));
        ctx.request_repaint();
    }
}

fn scene_title(id: &str) -> Option<&'static str> {
    let preset = PRESETS.iter().find(|p| p.id == id).map(|p| p.title);
    preset.or(LABS.iter().find(|l| l.id == id).map(|l| l.title))
}

/// What stays in place while the answer scrolls.
pub fn top(app: &mut Fishsticks, ui: &mut Ui) {
    app.ask.think(ui.ctx());
    if app.ask.answer.is_some() {
        app.ask.reader.permission(ui.ctx());
    }
    ui.heading("Ask");
    let field = egui::TextEdit::singleline(&mut app.ask.typed)
        .hint_text("Ask a physics question")
        // The model reads a layer at a time, and a page of text would stop the window.
        .char_limit(300)
        .desired_width(f32::INFINITY);
    // Without an edge, nobody would see that there is something to type in.
    let field = ui.add(
        field.frame(
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(8, 6))
                .stroke(egui::Stroke::new(1.0, theme::SOFT_INK))
                .corner_radius(8),
        ),
    );
    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        let question = app.ask.typed.clone();
        app.ask.ask(&question);
    }
    ui.add_space(4.0);
}

fn soft(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(theme::SOFT_INK));
}

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    let Some(mut answer) = app.ask.answer.take() else {
        soft(ui, "For example");
        for q in EXAMPLES {
            if ui.add(egui::Button::new(q).wrap()).clicked() {
                app.ask.ask(q);
            }
        }
        app.ask.reader.show(ui);
        return;
    };
    let Some(shelf) = app.ask.shelf.take() else { return };
    let mut scene = None;
    ui.push_id(answer.question.clone(), |ui| {
        if answer.passages.is_empty() && answer.definition.is_none() {
            ui.label("Nothing here is close to that. Try other words.");
        }
        if let Some(d) = answer.definition.map(|i| &shelf.library.book.definitions[i]) {
            formula::paragraph(ui, &format!("{}: {}.", d.term, d.meaning.trim_end_matches('.')), 14.0);
            ui.add_space(4.0);
        }
        if !answer.scenes.is_empty() {
            soft(ui, "Try it");
            let wide = (ui.available_width() - 8.0) / 2.0;
            ui.horizontal_top(|ui| {
                for id in &answer.scenes {
                    if card(app, ui, id, wide) {
                        scene = Some(*id);
                    }
                }
            });
            ui.add_space(4.0);
        }
        if let Some(n) = answer.note {
            crate::notebook::short(app, ui, n);
            ui.add_space(4.0);
        }
        passages(ui, &shelf.library.book, &mut answer);
    });
    (app.ask.shelf, app.ask.answer) = (Some(shelf), Some(answer));
    if let Some(id) = scene {
        app.open_scene(id);
    }
    app.ask.reader.show(ui);
}

/// A scene with its picture. Says whether it was picked.
fn card(app: &mut Fishsticks, ui: &mut Ui, id: &'static str, wide: f32) -> bool {
    let title = scene_title(id).unwrap_or(id);
    let picture = app.catalog.picture(ui.ctx(), id).cloned();
    ui.allocate_ui(egui::vec2(wide, 0.0), |ui| {
        entry(ui, title, |ui| {
            ui.set_width(wide - 12.0);
            ui.vertical(|ui| {
                if let Some(p) = &picture {
                    ui.add(egui::Image::new(p).max_width(wide - 12.0).corner_radius(8));
                }
                ui.add(egui::Label::new(RichText::new(title).strong()).wrap());
            });
        })
    })
    .inner
}

fn passages(ui: &mut Ui, book: &Book, answer: &mut Answer) {
    let Some(&first) = answer.passages.get(answer.open) else { return };
    soft(ui, "From the textbook");
    passage(ui, book, &book.passages[first]);
    let others: Vec<_> = (0..answer.passages.len()).filter(|&i| i != answer.open).collect();
    if !others.is_empty() {
        ui.add_space(6.0);
        soft(ui, "Also in the textbook");
    }
    for i in others {
        let p = &book.passages[answer.passages[i]];
        let start: String = p.text().chars().take(70).collect();
        if entry(ui, &format!("{} {i}", p.heading), |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(&p.heading).strong()).wrap());
            ui.add(egui::Label::new(RichText::new(start + "…").small().color(theme::SOFT_INK)).wrap());
        }) {
            answer.open = i;
        }
    }
}

fn passage(ui: &mut Ui, book: &Book, p: &Passage) {
    ui.scope(|ui| {
        ui.add(egui::Label::new(RichText::new(&p.heading).strong()).wrap());
        for b in &p.blocks {
            match b {
                Block::Text(t) => formula::paragraph(ui, t, 14.0),
                Block::Item(t) => formula::paragraph(ui, &format!("•  {t}"), 14.0),
                Block::Formula(f) => {
                    ui.vertical_centered(|ui| formula::lines(ui, f, 15.0));
                }
            }
        }
        let s = book.section(p);
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        let small = |t: String| RichText::new(t).small();
        ui.hyperlink_to(small(format!("Read all of {} {}, with its figures", s.number, s.title)), s.link());
        soft(ui, "From University Physics by OpenStax, shortened, under the licence");
        ui.hyperlink_to(
            small("CC BY-NC-SA 4.0".into()),
            "https://creativecommons.org/licenses/by-nc-sa/4.0/",
        );
        soft(ui, &format!("Access for free at {}", s.free_at()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_passage_is_cut_off() {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let book = fs_ask::university_physics();
        let mut wide = vec![];
        for p in &book.passages {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let room = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(272.0, 400.0));
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(room));
                passage(&mut ui, &book, p);
                let by = ui.min_rect().right() - room.right();
                if by > 0.5 {
                    wide.push(format!("{} {}: {by}", book.section(p).number, p.heading));
                }
            });
            out.textures_delta.clear();
        }
        assert!(wide.is_empty(), "{} are too wide:\n{}", wide.len(), wide.join("\n"));
    }

    #[test]
    fn an_answer_is_not_cut_off() {
        let mut app = Fishsticks::start(None);
        for q in EXAMPLES {
            app.ask.ask(q);
            assert!(app.ask.answer.as_ref().is_some_and(|a| !a.passages.is_empty()), "{q}");
            let by = crate::panels::tests::past(&mut app, crate::app::Panel::Ask);
            assert!(by < 0.5, "{q}: {by}");
        }
    }

    /// For `tools/mind`, after scenes, lessons or notes have changed.
    #[test]
    #[ignore = "writes target/ask-texts.tsv"]
    fn texts_for_the_model() {
        let scenes = scenes().into_iter().map(|(id, (title, text))| (format!("scene {id}"), title, text));
        let note = |n: &Note| (format!("note {}", n.name), n.name.clone(), n.about.clone());
        let line = |(name, title, text): (String, String, String)| {
            [name, title.trim().into(), text.trim().into()].map(|t| t.replace(['\t', '\n'], " ")).join("\t")
                + "\n"
        };
        let all: String = scenes.chain(notes().iter().map(note)).map(line).collect();
        std::fs::write("../../target/ask-texts.tsv", all).unwrap();
    }

    #[test]
    #[ignore = "prints which scenes questions find, and needs the folder mind"]
    fn scenes_for_the_questions() {
        let shelf = Shelf::open();
        let folder = std::path::Path::new("../../mind");
        let parts = (0..4).flat_map(|i| std::fs::read(folder.join(i.to_string())).unwrap());
        let mind = fs_ask::Mind::unpack(&parts.collect::<Vec<u8>>()).unwrap();
        let ours = include_str!("../../../books/university-physics/questions.txt").lines();
        let other = ["who won the world cup", "best pizza recipe", "hello", "how do I learn guitar", "asdf"];
        for q in ours.filter_map(|l| Some(l.split_once(" | ")?.0)).chain(other) {
            let d = mind.direction(&fs_ask::letters(&format!("{}{q}", fs_ask::QUESTION)));
            let a = shelf.answer(q, Some(&d));
            let top = shelf.library.scores(q, Some(&d)).into_iter().fold(0.0, f32::max);
            println!("{q} {top:.2}: {:?}, {:?}", a.scenes, a.note.map(|n| &n.name));
        }
    }
}
