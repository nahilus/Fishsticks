//! The list of effects: how much each would matter, a switch for each, and how
//! far the picture may be from the truth. See docs/app/effects.md.

use super::setups::Setup;
use crate::lab::Edit;
use crate::{format, theme};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};
use fs_core::math::log10_floor;
use fs_space::{Busy, Effect, Event, Halt, Set, Switch, Unmodelled, World};

pub fn name(e: Effect) -> &'static str {
    match e {
        Effect::Gravity => "Gravity",
        Effect::Electric => "Electric force",
        Effect::Relativity => "Relativity",
        Effect::Bulge => "Bulge",
        Effect::Dragging => "Dragging of space",
        Effect::Waves => "Waves of gravity",
        Effect::Loss => "Bounces lose energy",
        Effect::Friction => "Friction",
        Effect::Air => "Air",
    }
}

fn what(e: Effect) -> &'static str {
    match e {
        Effect::Gravity => "Everything pulls on everything",
        Effect::Electric => "Charges pull and push each other",
        Effect::Relativity => "Einstein's first correction for what is fast or heavy",
        Effect::Bulge => "Spinning makes things wide, and that pulls sideways",
        Effect::Dragging => "What spins drags space around with it",
        Effect::Waves => "Circling masses send out waves and lose energy",
        Effect::Loss => "Part of the motion becomes heat",
        Effect::Friction => "Surfaces that slide rub",
        Effect::Air => "Air slows what moves, and lifts it a little",
    }
}

/// After the word "without".
fn without(e: Effect) -> &'static str {
    match e {
        Effect::Gravity => "gravity",
        Effect::Electric => "the electric force",
        Effect::Relativity => "relativity",
        Effect::Bulge => "the bulge",
        Effect::Dragging => "the dragging of space",
        Effect::Waves => "waves of gravity",
        Effect::Loss => "the loss in bounces",
        Effect::Friction => "friction",
        Effect::Air => "air",
    }
}

fn missing(u: Unmodelled) -> &'static str {
    match u {
        Unmodelled::Second => "Einstein's second correction",
        Unmodelled::Tides => "Pull of the tides on orbits",
        Unmodelled::Light => "Push of starlight",
        Unmodelled::Fading => "Stars that get lighter as they shine",
        Unmodelled::Growth => "Growth of the universe",
    }
}

/// A length as people say it.
pub fn length(m: f64) -> String {
    let two = |x: f64| {
        let digits = (1 - log10_floor(x)).clamp(0, 3) as usize;
        let text = format!("{x:.digits$}");
        if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
    };
    match m {
        m if m.is_nan() || m >= 1e15 => "a very long way".into(),
        m if m >= 1e11 => format!("{} million km", (m / 1e9).round()),
        m if m >= 1e9 => format!("{} million km", two(m / 1e9)),
        m if m >= 1e6 => format!("{} 000 km", (m / 1e6).round()),
        m if m >= 1e3 => format!("{} km", two(m / 1e3)),
        m if m >= 1.0 => format!("{} m", two(m)),
        m if m >= 0.01 => format!("{} cm", two(m * 100.0)),
        m if m >= 1e-4 => format!("{} mm", two(m * 1000.0)),
        m if m >= 1e-9 => "less than a hair".into(),
        _ => "less than an atom".into(),
    }
}

/// A switch that slides. Pale if it is on but nothing needs it.
fn toggle(ui: &mut Ui, on: bool, awake: bool, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(38.0, 24.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, on, name));
    let fill = match (on, awake) {
        (true, true) => theme::GREEN,
        (true, false) => Color32::from_rgb(0xB9, 0xDC, 0xC6),
        _ => Color32::from_rgb(0xC9, 0xCF, 0xCA),
    };
    let body = Rect::from_center_size(rect.center(), Vec2::new(36.0, 20.0));
    ui.painter().rect_filled(body, CornerRadius::same(10), fill);
    let x = if on { body.right() - 10.0 } else { body.left() + 10.0 };
    ui.painter().circle(Pos2::new(x, body.center().y), 8.0, Color32::WHITE, Stroke::NONE);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Why nothing goes on.
pub fn reason(halt: Halt, names: &[&str]) -> String {
    match halt {
        Halt::Merger(a, b) => format!(
            "{} and {} are so close that nothing keeps them apart any more. They merge now, and shake space \
             so hard that these rules cannot say what is left or where it flies.",
            names[a], names[b]
        ),
        Halt::Torn(a, b) => format!(
            "{1} tears {0} apart. What comes next is a stream of hot gas and rubble, and \
             that is not built here.",
            names[a], names[b]
        ),
        Halt::Heavy(a) => format!(
            "{} is too heavy for a neutron star. Above about 2.2 Suns nothing holds it up, and it falls in \
             to become a black hole.",
            names[a]
        ),
        Halt::Beyond(a, b) => format!(
            "{} is so fast and so close to {} that these rules fail. They hold only the first step beyond \
             Newton, and here it takes all of them.",
            names[a], names[b]
        ),
        Halt::Inside(a) => format!(
            "{} has so much mass in so little room that nothing could hold it up. It would fall in and \
             become a black hole.",
            names[a]
        ),
    }
}

/// Why time runs slower than it was asked to, if it does, or why it stands still.
pub fn slower<'a>(w: &World, name: impl Fn(usize) -> &'a str) -> Option<String> {
    let light_first = |a: usize, b: usize| {
        let (a, b) = if w.body(a).mass <= w.body(b).mass { (a, b) } else { (b, a) };
        (name(a), name(b))
    };
    let (why, until) = match w.stuck().or(w.slowed())? {
        Busy::Touch(a, b) => {
            let (a, b) = light_first(a, b);
            (format!("{a} bounces, slides or rolls on {b}"), " until it lies still")
        }
        Busy::Held(a, b) => {
            let (a, b) = (name(a), name(b));
            (format!("{a} is held to {b} by something very stiff, and trembles or swings"), "")
        }
        Busy::Round(a, b) => {
            let (a, b) = light_first(a, b);
            (format!("{a} goes round or past {b} very quickly"), "")
        }
    };
    Some(if w.stuck().is_some() {
        format!("Stopped. {why}, and even the shortest steps are too long for that. Undo, or take one away.")
    } else {
        format!(
            "{why}. To stay right, each step is only {}, so time runs slower{until}.",
            format::time(w.step_size())
        )
    })
}

/// `look` is what a person looks at.
pub fn show(w: &mut World, setup: &Setup, names: &[&str], look: Option<usize>, ui: &mut Ui) -> Edit {
    let mut edit = Edit::None;
    ui.heading("Effects");
    let said = |ui: &mut Ui, text: String| {
        ui.add(egui::Label::new(RichText::new(text).color(theme::ink(theme::ACCELERATION))).wrap());
    };
    // Without a choice, the first that belongs to something larger: that one is
    // the easier to picture.
    let look = look.or_else(|| w.ids().find(|&i| w.above(i).is_some())).or_else(|| w.ids().next());
    if let Some(halt) = w.halt() {
        said(ui, format!("Stopped. {} Rewind, undo or change something.", reason(halt, names)));
    } else if w.stuck().is_some() {
        said(ui, slower(w, |i| names[i]).unwrap_or_default());
    } else if let Some(look) = look {
        status(w, names, look, ui);
        if let Some(text) = slower(w, |i| names[i]) {
            ui.add(egui::Label::new(RichText::new(text).small()).wrap());
        }
        if w.soon().is_some() {
            said(ui, "Two come very close. If they meet, the scene has to stop.".into());
        }
    }
    ui.add_space(4.0);
    if let Some(look) = look {
        edit = precision(w, names[look], look, ui).unwrap_or(edit);
    }
    compare(w, names, ui);
    ui.separator();
    let ahead = match w.ahead() {
        t if t < 7200.0 => format!("{t} s"),
        t => format::time(t),
    };
    ui.label(
        RichText::new(format!("How far each would move something in {ahead}")).small().color(theme::SOFT_INK),
    );
    // The one that the scene is about comes first after gravity.
    let mut order = Effect::ALL;
    order.sort_by_key(|&e| if e == setup.star { 0 } else { 1 + e as usize });
    let mut flip = None;
    for e in order {
        let off = w.switch(e) == Switch::Off;
        let contact = matches!(e, Effect::Loss | Effect::Friction);
        let size = w.sizes().effects[e as usize];
        let awake = if contact { w.touching() } else { w.kept().has(e) };
        let note = match (off, contact, awake) {
            (true, ..) => "You switched this off".to_owned(),
            (_, true, true) => "At work now".to_owned(),
            (_, true, false) => "Waits until things touch".to_owned(),
            (.., true) if size.part > 0.3 => "The main force here".to_owned(),
            (.., true) => shift(size.shift, size.pull),
            _ if size.pull == 0.0 => "Nothing here causes it".to_owned(),
            _ => format!("{}: too little, left out", shift(size.shift, size.pull)),
        };
        ui.horizontal(|ui| {
            if toggle(ui, !off, awake, name(e)).clicked() {
                flip = Some((e, if off { Switch::Auto } else { Switch::Off }));
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let ink = if off || !awake { theme::SOFT_INK } else { theme::INK };
                ui.label(RichText::new(name(e)).strong().color(ink));
                ui.add(egui::Label::new(RichText::new(what(e)).small().color(theme::SOFT_INK)).wrap());
                let ink = if off { theme::ink(theme::MOMENTUM) } else { ink };
                ui.add(egui::Label::new(RichText::new(note).small().color(ink)).wrap());
            });
        });
        ui.add_space(3.0);
    }
    if let Some((e, to)) = flip {
        w.set_switch(e, to);
        edit = Edit::New;
    }
    events(w, names, ui);
    ui.separator();
    ui.label(RichText::new("Not built yet").strong());
    let note = "Their size is known, and counts in what this scene promises.";
    ui.label(RichText::new(note).small().color(theme::SOFT_INK));
    for (u, size) in Unmodelled::ALL.into_iter().zip(w.sizes().others) {
        let size = if size.pull == 0.0 { "none".into() } else { shift(size.shift, size.pull) };
        ui.label(RichText::new(format!("{}: {size}", missing(u))).small());
    }
    edit
}

fn shift(metres: f64, pull: f64) -> String {
    if pull == 0.0 { "0".into() } else { length(metres) }
}

/// What the scene can promise at this moment, for what is looked at.
fn status(w: &World, names: &[&str], look: usize, ui: &mut Ui) {
    let error = w.error();
    let allowed = length(w.allowed(look));
    let world = match w.missed() {
        Set::NONE => String::new(),
        missed => {
            let names: Vec<_> = missed.each().map(without).collect();
            format!(", in a world without {}", names.join(" and "))
        }
    };
    let (ink, text) = if error <= 1.0 {
        let ink = if world.is_empty() { theme::GREEN } else { theme::ink(theme::MOMENTUM) };
        (ink, format!("{} is right to within {allowed}{world}", names[look]))
    } else {
        let largest = w.unmodelled().into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let why = if w.doubt() > largest.1 {
            "Tiny differences grow here, and nobody can say for sure what comes next.".to_owned()
        } else {
            format!("Not built yet: {}.", missing(largest.0))
        };
        let off = error * w.allowed(look);
        let near = w.ids().filter(|&i| i != look).map(|i| (w.place(i).at - w.place(look).at).length());
        let now = if off > 0.3 * near.fold(f64::INFINITY, f64::min) {
            format!("By now {} could be somewhere else on its way.", names[look])
        } else {
            format!("By now {} may be off by {}.", names[look], length(off))
        };
        let text = format!("No longer sure to within {allowed}. {now} {why}");
        (theme::ink(theme::ACCELERATION), text)
    };
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 5.0, ink);
        ui.add(egui::Label::new(RichText::new(text).color(ink)).wrap());
    });
}

/// Parts of its radius by which each thing may be off, from rough to fine.
const PARTS: [f64; 16] =
    [1.0, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 5e-3, 2e-3, 1e-3, 5e-4, 2e-4, 1e-4, 5e-5, 2e-5, 1e-5];

/// How exact it should be. One slider for all: each thing by its own size, and
/// the number is that of what is looked at.
fn precision(w: &mut World, name: &str, look: usize, ui: &mut Ui) -> Option<Edit> {
    let was = PARTS.iter().position(|&p| p <= 1.001 * w.part()).unwrap_or(PARTS.len() - 1);
    let (mut at, mut edit) = (was, None);
    ui.horizontal(|ui| {
        ui.label("Rough");
        ui.spacing_mut().slider_width = 90.0;
        let r = ui.add(egui::Slider::new(&mut at, 0..=PARTS.len() - 1).show_value(false));
        ui.label("Fine");
        if r.changed() && at != was {
            edit = Some(if r.dragged() && !r.drag_started() { Edit::More } else { Edit::New });
        }
    });
    if edit.is_some() {
        w.set_part(PARTS[at]);
    }
    let from = if w.above(look).is_some() { ", seen from what it belongs to" } else { "" };
    let note =
        format!("{name}: to within {}{from}. Tap another thing to see its number.", length(w.allowed(look)));
    ui.add(egui::Label::new(RichText::new(note).small().color(theme::SOFT_INK)).wrap());
    edit
}

/// Nature with every effect, as outlines beside this world. It costs as much as
/// the scene itself, so it runs only when asked for.
fn compare(w: &mut World, names: &[&str], ui: &mut Ui) {
    let on = w.compares();
    let ink = theme::ink(theme::MOMENTUM);
    let text = RichText::new("Compare with nature").color(if on { ink } else { theme::INK });
    if ui.add(egui::Button::new(text).selected(on)).clicked() {
        w.compare(!on);
    }
    if let Some((i, _, metres)) = w.off() {
        let text = if metres == 0.0 {
            "The purple outlines show where every effect of nature would take things from now on.".to_owned()
        } else {
            format!("The purple outlines are nature. {} is {} from there.", names[i], length(metres))
        };
        ui.add(egui::Label::new(RichText::new(text).small().color(ink)).wrap());
    }
}

/// The last things that happened to the list.
fn events(w: &World, names: &[&str], ui: &mut Ui) {
    let lines: Vec<String> = w
        .events()
        .iter()
        .rev()
        .map(|e| match e {
            Event::On { effect, .. } => format!("{} grew and came on", name(*effect)),
            Event::Broke { load, .. } => format!("Something broke at {load:.3e} N"),
            Event::One { kept, gone, .. } => format!("{} took in {}", names[*kept], names[*gone]),
        })
        .take(4)
        .collect();
    if lines.is_empty() {
        return;
    }
    ui.separator();
    ui.label(RichText::new("What happened").strong());
    for line in lines {
        ui.label(RichText::new(line).small());
    }
}
