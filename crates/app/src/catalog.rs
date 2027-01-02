//! The catalog: every scene with a small picture, sorted by topic, with search.
//! It fills the window, and the open scene waits behind it. See
//! docs/app/catalog.md.

use crate::app::Fishsticks;
use crate::icons::{self, Icon};
use crate::lab::LABS;
use crate::theme;
use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use fs_core::Topic;
use fs_scene::PRESETS;
use fs_session::notes;
use std::collections::HashMap;
use std::sync::LazyLock;

/// Pixels of a picture. `tools/pictures.sh` makes them.
pub const PICTURE: [usize; 2] = [448, 280];

/// By the id of the scene. The build script lists what is in the folder.
const PICTURES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/pictures.rs"));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Ours,
    /// New parts of the app that are still being tried out.
    Experimental,
    Others,
}

#[derive(Default)]
pub struct Catalog {
    pub open: bool,
    /// It was opened just now.
    fresh: bool,
    tab: Tab,
    search: String,
    /// Only this topic.
    topic: Option<Topic>,
    /// Pictures that have been looked at. `None` if there is none.
    seen: HashMap<&'static str, Option<TextureHandle>>,
}

impl Catalog {
    pub fn show(&mut self) {
        (self.open, self.fresh) = (true, true);
        (self.tab, self.topic) = (Tab::Ours, None);
        self.search.clear();
    }

    /// The picture of a scene, read when it is first needed.
    pub fn picture(&mut self, ctx: &egui::Context, id: &'static str) -> Option<&TextureHandle> {
        let read = || {
            let (_, bytes) = PICTURES.iter().find(|p| p.0 == id)?;
            Some(ctx.load_texture(id, decode(bytes)?, TextureOptions::LINEAR))
        };
        self.seen.entry(id).or_insert_with(read).as_ref()
    }
}

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    let size = [info.width as usize, info.height as usize];
    (info.color_type == png::ColorType::Rgb)
        .then(|| ColorImage::from_rgb(size, &pixels[..info.buffer_size()]))
}

/// A scene or lab, and the words that find it.
struct Card {
    id: &'static str,
    title: &'static str,
    topic: Topic,
    /// Title, topic and the names of its laws and equations, in small letters.
    names: String,
    /// What the notebook says about those.
    text: String,
}

/// Every scene, in the order to learn them.
static CARDS: LazyLock<Vec<Card>> = LazyLock::new(|| {
    let scenes = PRESETS.iter().map(|p| (p.id, p.title, p.topic));
    let all: Vec<_> = scenes.chain(LABS.iter().map(|l| (l.id, l.title, l.topic))).collect();
    let in_topic = |t| all.iter().filter(move |s| s.2 == t);
    let card = |&(id, title, topic): &(&'static str, &'static str, Topic)| {
        let mut names = format!("{title} {}", topic.name());
        let mut text = String::new();
        for n in notes().iter().filter(|n| n.scenes.iter().any(|s| s == id)) {
            names += &format!(" {}", n.name);
            text += &format!(" {}", n.about);
        }
        Card { id, title, topic, names: names.to_lowercase(), text: text.to_lowercase() }
    };
    Topic::ALL.into_iter().flat_map(in_topic).map(card).collect()
});

/// Scenes with every word in their title, topic or laws. If there are none, the
/// words may also be in what the notebook says about them.
fn find(search: &str, topic: Option<Topic>) -> Vec<&'static Card> {
    let search = search.to_lowercase();
    let words: Vec<_> = search.split_whitespace().collect();
    let here = || CARDS.iter().filter(|c| topic.is_none_or(|t| t == c.topic));
    let close: Vec<_> = here().filter(|c| words.iter().all(|w| c.names.contains(w))).collect();
    if !close.is_empty() {
        return close;
    }
    here().filter(|c| words.iter().all(|w| c.names.contains(w) || c.text.contains(w))).collect()
}

impl Fishsticks {
    /// The id of the open scene, unless it is one of the person's own.
    pub fn scene_id(&self) -> Option<&'static str> {
        match &self.lab {
            Some(b) => LABS.iter().find(|l| l.title == b.title).map(|l| l.id),
            None => PRESETS.iter().find(|p| p.title == self.session.scene().title).map(|p| p.id),
        }
    }

    /// Open a scene or a lab by its id, without a lesson.
    pub fn open_scene(&mut self, id: &str) {
        self.lesson = None;
        self.catalog.open = false;
        if let Some(p) = fs_scene::preset(id) {
            self.open((p.build)());
        } else if let Some(l) = crate::lab::find(id) {
            self.open_lab(l);
        }
    }
}

/// Fills the window.
pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.catalog.open = false;
        return;
    }
    let narrow = ui.available_width() < 700.0;
    let side = if narrow { 12 } else { 28 };
    let frame = |top, bottom| {
        egui::Frame::new().fill(theme::CARD).inner_margin(egui::Margin {
            left: side,
            right: side,
            top,
            bottom,
        })
    };
    egui::Panel::top("catalog").frame(frame(12, 8)).show(ui, |ui| top(app, ui, narrow));
    egui::CentralPanel::default().frame(frame(0, 0)).show(ui, |ui| match app.catalog.tab {
        Tab::Ours | Tab::Experimental => scenes(app, ui),
        Tab::Others => others(ui),
    });
    app.catalog.fresh = false;
}

/// What stays in place while the scenes scroll.
fn top(app: &mut Fishsticks, ui: &mut Ui, narrow: bool) {
    let c = &mut app.catalog;
    ui.horizontal(|ui| {
        ui.heading("Scenes");
        ui.add_space(8.0);
        // A phone has no room for the long names beside the cross.
        let names = if narrow { ["All", "By others"] } else { ["All scenes", "By other people"] };
        for (tab, name) in
            [(Tab::Ours, names[0]), (Tab::Experimental, "Experimental"), (Tab::Others, names[1])]
        {
            if pill(ui, name, c.tab == tab).clicked() {
                c.tab = tab;
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icons::button(ui, Icon::Close, "Back to the scene (Esc)").clicked() {
                c.open = false;
            }
        });
    });
    if c.tab == Tab::Others {
        return;
    }
    if c.tab == Tab::Experimental {
        ui.add_space(2.0);
        let words = "One space for everything: any object can meet any other, and each effect of nature has a \
                     switch. Still being tried out.";
        ui.add(egui::Label::new(RichText::new(words).color(theme::SOFT_INK)).wrap());
        return;
    }
    ui.add_space(4.0);
    let wide = if narrow { f32::INFINITY } else { 420.0 };
    let field = egui::TextEdit::singleline(&mut c.search)
        .hint_text("Search, for example friction or black hole")
        .frame(
            egui::Frame::new()
                .fill(theme::ink(theme::PAPER))
                .stroke(Stroke::new(1.0, theme::ink(theme::GRID)))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(10, 7)),
        )
        .desired_width(wide);
    let field = ui.add(field);
    // On a phone this would bring up the keyboard over the pictures.
    if c.fresh && !narrow {
        field.request_focus();
    }
    ui.add_space(2.0);
    let topics = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing = [6.0, 6.0].into();
        if pill(ui, "All topics", c.topic.is_none()).clicked() {
            c.topic = None;
        }
        for t in Topic::ALL.into_iter().filter(|&t| t != Topic::Experimental) {
            if pill(ui, t.name(), c.topic == Some(t)).clicked() {
                c.topic = if c.topic == Some(t) { None } else { Some(t) };
            }
        }
    };
    if narrow {
        let bar = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
        ScrollArea::horizontal().scroll_bar_visibility(bar).show(ui, |ui| ui.horizontal(topics));
    } else {
        ui.horizontal_wrapped(topics);
    }
}

fn pill(ui: &mut Ui, name: &str, on: bool) -> egui::Response {
    let (fill, ink) =
        if on { (theme::GREEN, Color32::WHITE) } else { (Color32::from_rgb(0xF1, 0xF4, 0xEF), theme::INK) };
    ui.add(
        egui::Button::new(RichText::new(name).color(ink)).fill(fill).corner_radius(14).stroke(Stroke::NONE),
    )
}

fn scenes(app: &mut Fishsticks, ui: &mut Ui) {
    let found = match app.catalog.tab {
        Tab::Experimental => find("", Some(Topic::Experimental)),
        _ => {
            // They have a tab of their own, but a search finds them from here too.
            let mut all = find(&app.catalog.search, app.catalog.topic);
            all.retain(|c| c.topic != Topic::Experimental || !app.catalog.search.trim().is_empty());
            all
        }
    };
    let here = app.scene_id();
    let mut picked = None;
    // Another search or topic starts at its top.
    let list = (app.catalog.search.clone(), app.catalog.topic, app.catalog.tab as u8);
    ScrollArea::vertical().id_salt(list).auto_shrink([false, false]).show(ui, |ui| {
        if found.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new("Nothing found. Try another word.").color(theme::SOFT_INK));
            if app.catalog.topic.is_some() && ui.button("Search in all topics").clicked() {
                app.catalog.topic = None;
            }
        }
        let gap = 12.0;
        // Two beside each other on a phone, more where there is room.
        let room = ui.available_width() - 6.0;
        let columns = (((room + gap) / (215.0 + gap)).floor() as usize).max(2);
        let width = (room - gap * (columns - 1) as f32) / columns as f32;
        for topic in Topic::ALL {
            let these: Vec<_> = found.iter().filter(|c| c.topic == topic).collect();
            if these.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            if app.catalog.tab == Tab::Ours {
                ui.label(RichText::new(topic.name()).size(16.0).strong());
            }
            ui.spacing_mut().item_spacing = Vec2::splat(gap);
            for row in these.chunks(columns) {
                ui.horizontal_top(|ui| {
                    for c in row {
                        if card(&mut app.catalog, ui, c, width, here == Some(c.id)).clicked() {
                            picked = Some(c.id);
                        }
                    }
                });
            }
        }
        ui.add_space(20.0);
    });
    if let Some(id) = picked {
        app.open_scene(id);
    }
}

fn card(catalog: &mut Catalog, ui: &mut Ui, c: &Card, width: f32, open: bool) -> egui::Response {
    let high = width * PICTURE[1] as f32 / PICTURE[0] as f32;
    let words = 40.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, high + words), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, c.title));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let paint = ui.painter();
    let over = response.hovered() || response.has_focus();
    paint.rect_filled(rect, 10.0, if over { theme::PICKED } else { theme::ink(theme::PAPER) });
    let top = Rect::from_min_size(rect.min, Vec2::new(width, high));
    if let Some(picture) = catalog.picture(ui.ctx(), c.id) {
        let round = CornerRadius { nw: 10, ne: 10, sw: 0, se: 0 };
        egui::Image::new(picture).corner_radius(round).paint_at(ui, top);
    }
    let edge = if open || over { Stroke::new(2.0, theme::GREEN) } else { Stroke::new(1.0, theme::EDGE) };
    paint.rect_stroke(rect, 10.0, edge, StrokeKind::Inside);
    let font = egui::FontId::proportional(13.0);
    let title = paint.layout(c.title.into(), font, theme::INK, width - 18.0);
    let y = top.bottom() + (words - title.size().y) / 2.0;
    paint.galley(Pos2::new(rect.left() + 9.0, y), title, theme::INK);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kept free for sharing, which is still to be built.
fn others(ui: &mut Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() * 0.25).min(160.0));
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        Icon::Person.paint(ui.painter(), rect, theme::GREEN, theme::PICKED);
        ui.add_space(8.0);
        ui.heading("Coming later");
        ui.label("Scenes that other people have made will be here to explore.");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_is_listed_once_and_has_a_picture() {
        assert_eq!(CARDS.len(), PRESETS.len() + LABS.len());
        assert_eq!(PICTURES.len(), CARDS.len(), "a picture without a scene, or two of one");
        for c in CARDS.iter() {
            let found = PICTURES.iter().find(|p| p.0 == c.id);
            let (_, bytes) =
                found.unwrap_or_else(|| panic!("{} needs a picture: see docs/app/catalog.md", c.id));
            assert_eq!(decode(bytes).expect("a picture in RGB").resolution(), PICTURE, "{}", c.id);
        }
    }

    #[test]
    fn search_finds_titles_topics_and_laws() {
        let has = |search: &str, id: &str| {
            assert!(find(search, None).iter().any(|c| c.id == id), "{search} does not find {id}");
        };
        has("TRUCK", "truck");
        has("black hole", "black-hole");
        has("archimedes", "floating");
        has("friction", "slope");
        has("doppler", "siren");
        has("  mirrors ", "telescope");
        assert_eq!(find("", None).len(), CARDS.len());
        assert!(find("no such unicorn", None).is_empty());
        assert!(find("", Some(Topic::Heat)).iter().all(|c| c.topic == Topic::Heat));
    }
}
