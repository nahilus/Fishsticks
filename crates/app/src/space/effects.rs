//! The list of effects: how much each would matter, a switch for each, and how
//! far the picture may be from the truth. See docs/app/effects.md.

use super::setups::Setup;
use crate::lab::Edit;
use crate::{format, theme};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, RichText, Sense, Stroke, Ui, Vec2};
use fs_core::math::{log10_floor, pow};
use fs_space::{Effect, Event, Set, Switch, Unmodelled, World};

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

pub fn show(w: &mut World, setup: &Setup, names: &[&str], ui: &mut Ui) -> Edit {
    let mut edit = Edit::None;
    ui.heading("Effects");
    if let Some([a, b]) = w.stuck() {
        let text = format!(
            "Stopped: {} and {} are so close that they move too fast to follow. Undo, or take one away.",
            names[a], names[b]
        );
        ui.label(RichText::new(text).color(theme::ink(theme::ACCELERATION)));
    } else {
        status(w, ui);
    }
    ui.add_space(4.0);
    edit = precision(w, ui).unwrap_or(edit);
    ui.separator();
    let ahead = match setup.ahead {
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

/// What the scene can promise at this moment.
fn status(w: &World, ui: &mut Ui) {
    let missed = w.missed();
    let (error, wanted) = (w.error(), w.precision());
    let good = error <= wanted && missed == Set::NONE;
    let (ink, text) = if missed != Set::NONE {
        let names: Vec<_> = missed.each().map(without).collect();
        let text = format!(
            "Not how nature does it: without {}, things are up to {} from where they would be. The purple \
             outlines show where.",
            names.join(" and "),
            length(w.off()),
        );
        (theme::ink(theme::MOMENTUM), text)
    } else if good {
        (theme::GREEN, format!("Right to within {}", length(wanted)))
    } else {
        let largest = w.unmodelled().into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        let why = if w.doubt() > largest.1 {
            "Tiny differences have grown here, and nobody can say what comes next.".to_owned()
        } else {
            format!("The reason: {} is not built yet.", missing(largest.0))
        };
        let text = format!(
            "No longer right to within {}. By now it may be off by {}. {why}",
            length(wanted),
            length(error)
        );
        (theme::ink(theme::ACCELERATION), text)
    };
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 5.0, ink);
        ui.add(egui::Label::new(RichText::new(text).color(ink)).wrap());
    });
}

/// How exact it should be, by powers of ten.
fn precision(w: &mut World, ui: &mut Ui) -> Option<Edit> {
    let mut power = f64::from(log10_floor(w.precision() * 1.0001));
    let was = power;
    let mut edit = None;
    ui.horizontal(|ui| {
        ui.label("How exact?");
        let slider = egui::Slider::new(&mut power, was_range(w)).step_by(1.0).show_value(false);
        let r = ui.add(slider);
        ui.label(RichText::new(length(w.precision())).strong());
        if r.changed() && (power - was).abs() > 0.5 {
            edit = Some(if r.dragged() && !r.drag_started() { Edit::More } else { Edit::New });
        }
    });
    if edit.is_some() {
        w.set_precision(pow(10.0, power));
    }
    edit
}

/// From a millionth of the space between things to a part of it.
fn was_range(w: &World) -> std::ops::RangeInclusive<f64> {
    let ids: Vec<usize> = w.ids().collect();
    let far = ids.iter().map(|&i| (w.place(i).at - w.place(ids[0]).at).length()).fold(0.0, f64::max);
    let top = f64::from(log10_floor(far.max(1e-3))) - 1.0;
    let now = f64::from(log10_floor(w.precision() * 1.0001));
    (top - 6.0).min(now)..=top.max(now)
}

/// The last things that happened to the list.
fn events(w: &World, names: &[&str], ui: &mut Ui) {
    let lines: Vec<String> = w
        .events()
        .iter()
        .rev()
        .map(|e| match e {
            Event::On { effect, .. } => format!("{} grew and came on", name(*effect)),
            Event::Moved { by, .. } => format!("Everything was set right by {}", length(*by)),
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
