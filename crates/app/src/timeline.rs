//! The dark bar at the bottom. The present is in the middle, and time squeezes
//! together towards the edges, so the whole run is always in reach.
//! See docs/app/timeline.md.

use crate::app::Fishsticks;
use crate::icons::{self, Icon};
use crate::lab::Clock;
use crate::{format, theme};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, RichText, Sense, Stroke, Ui, Vec2};

/// Where a moment `d` steps from now is drawn, from -1 to 1.
fn squeeze(d: f64, near: f64) -> f64 {
    d / (d.abs() + near)
}

fn stretch(x: f64, near: f64) -> f64 {
    let x = x.clamp(-0.995, 0.995);
    near * x / (1.0 - x.abs())
}

/// The same time without zeros at the end: 1.500 s is 1.5 s, and 100 s stays.
fn short(time: &str) -> String {
    match time.split_once(' ') {
        Some((n, unit)) if n.contains('.') => {
            format!("{} {unit}", n.trim_end_matches('0').trim_end_matches('.'))
        }
        _ => time.to_owned(),
    }
}

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    let frame = egui::Frame::NONE.fill(theme::DARK).inner_margin(egui::Margin::symmetric(12, 8));
    egui::Panel::bottom("timeline").frame(frame).show_separator_line(false).show(ui, |ui| {
        ui.visuals_mut().override_text_color = Some(Color32::from_rgb(0xE8, 0xEE, 0xEA));
        let usual = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 40.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = usual;
            controls(app.clock(), ui);
            bar(app.clock(), ui);
        });
    });
}

fn controls(s: &mut dyn Clock, ui: &mut Ui) {
    let ink = Color32::from_rgb(0xE8, 0xEE, 0xEA);
    ui.spacing_mut().item_spacing.x = 3.0;
    if icons::button_in(ui, Icon::Restart, "Back to the start", ink, s.step_number() > s.first()).clicked() {
        s.play(false);
        s.seek(s.first());
    }
    if icons::button_in(ui, Icon::Back, "One step back (left arrow)", ink, true).clicked() {
        s.play(false);
        s.seek(s.step_number().saturating_sub(1));
    }
    let (icon, hint) =
        if s.playing() { (Icon::Pause, "Pause (Space)") } else { (Icon::Play, "Play (Space)") };
    let (rect, play) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::click());
    play.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    ui.painter().circle_filled(rect.center(), if play.hovered() { 20.0 } else { 19.0 }, theme::GREEN);
    icon.paint(ui.painter(), rect.shrink(9.0), Color32::WHITE, Color32::WHITE);
    if play.on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        s.play(!s.playing());
    }
    if icons::button_in(ui, Icon::Forward, "One step forward (right arrow)", ink, true).clicked() {
        s.play(false);
        s.step();
    }
    // Millions of times faster means little. Days in a second does.
    let name = |speed: f64| match speed {
        _ if speed >= 86400.0 => format!("{}/s", format::time(speed)),
        _ => format!("{}×", format::number(speed)),
    };
    let speed = egui::Button::new(RichText::new(name(s.speed())).size(12.5).color(ink))
        .fill(Color32::from_rgb(0x38, 0x45, 0x40))
        .min_size(Vec2::new(38.0, 26.0));
    let speed = ui.add(speed).on_hover_text("Speed, compared with real time");
    let usual = s.usual_speed();
    egui::Popup::menu(&speed).show(|ui| {
        ui.visuals_mut().override_text_color = Some(theme::INK);
        for by in [0.1, 0.25, 0.5, 1.0, 2.0, 4.0] {
            if ui.selectable_label(s.speed() == usual * by, name(usual * by)).clicked() {
                s.set_speed(usual * by);
            }
        }
    });
    ui.add_space(6.0);
}

fn bar(s: &mut dyn Clock, ui: &mut Ui) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click_and_drag());
    let paint = ui.painter_at(rect);
    let h = s.step_size();
    let now = s.step_number() as f64;
    // Two seconds of play take up half of each side.
    let near = 2.0 * s.speed() / h;
    let half = f64::from(rect.width()) / 2.0 - 6.0;
    let middle = rect.center();
    let line = rect.top() + 21.0;
    let x = |step: f64| middle.x + (half * squeeze(step - now, near)) as f32;

    let soft = Color32::from_rgb(0x4A, 0x59, 0x53);
    let first = s.first() as f64;
    paint.line_segment([Pos2::new(x(first), line), Pos2::new(x(1e18), line)], Stroke::new(3.0, soft));
    paint.line_segment(
        [Pos2::new(x(first), line), Pos2::new(x(s.head() as f64), line)],
        Stroke::new(3.0, theme::GREEN),
    );

    // Marks at round times, thinned where they crowd.
    let ten = fs_core::math::pow(10.0, f64::from(fs_core::math::log10_floor(near * h)));
    let mut taken: Vec<f32> = vec![middle.x];
    let small = FontId::proportional(10.5);
    for power in 0..6 {
        let gap = ten * fs_core::math::pow(10.0, f64::from(power));
        let from = ((s.time() / gap).round() - 6.0).max((s.time_of(first) / gap).ceil());
        for k in 0..13 {
            let t = (from + f64::from(k)) * gap;
            let px = x(s.step_at(t));
            if taken.iter().any(|p| (p - px).abs() < 58.0) || !rect.shrink(20.0).x_range().contains(px) {
                continue;
            }
            taken.push(px);
            paint.line_segment(
                [Pos2::new(px, line - 5.0), Pos2::new(px, line + 5.0)],
                Stroke::new(1.0, theme::SOFT_INK),
            );
            let faint = Color32::from_rgb(0x93, 0xA3, 0x9B);
            let text = short(&format::time(t));
            paint.text(Pos2::new(px, rect.top() + 7.0), Align2::CENTER_CENTER, text, small.clone(), faint);
        }
    }
    for &e in s.edits() {
        paint.circle_filled(Pos2::new(x(e as f64), line), 4.0, theme::YELLOW);
    }
    paint.circle_filled(Pos2::new(middle.x, line), 6.0, Color32::WHITE);
    let clock = format::time(s.time());
    paint.text(
        Pos2::new(middle.x, rect.top() + 7.0),
        Align2::CENTER_CENTER,
        clock,
        FontId::proportional(13.0),
        Color32::WHITE,
    );
    if s.behind() {
        let at = Pos2::new(rect.right() - 4.0, rect.bottom() - 5.0);
        let faint = Color32::from_rgb(0x93, 0xA3, 0x9B);
        paint.text(at, Align2::RIGHT_CENTER, "running late", small, faint);
    }

    if response.drag_started() || response.clicked() {
        s.play(false);
    }
    let longest = 4000.0;
    if response.clicked()
        && let Some(p) = response.interact_pointer_pos()
    {
        let d = stretch(f64::from(p.x - middle.x) / half, near);
        let to = (now + d).clamp(0.0, s.head() as f64 + longest);
        s.seek(to as u64);
    } else if response.dragged() {
        // Drag the strip of time under the marker.
        let d = -f64::from(response.drag_delta().x) / half * near * 2.0;
        s.seek((now + d).clamp(0.0, s.head() as f64 + longest).round() as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squeezing_can_be_undone() {
        for d in [-5000.0, -1.0, 0.0, 30.0, 9000.0] {
            assert!((stretch(squeeze(d, 500.0), 500.0) - d).abs() < 1e-6);
        }
    }

    #[test]
    fn marks_lose_only_zeros_that_say_nothing() {
        for (time, mark) in [("1.500 s", "1.5 s"), ("20.000 ms", "20 ms"), ("100 s", "100 s"), ("0 s", "0 s")]
        {
            assert_eq!(short(time), mark);
        }
    }
}
