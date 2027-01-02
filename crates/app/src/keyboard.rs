//! The on-screen keyboard of phones and tablets.
//!
//! eframe types through a hidden text field beside the canvas, and the keyboard
//! opens when that field takes the focus. iPhones allow that only during the
//! tap itself, not a frame later.

use eframe::egui;

/// A text box that a tap has just opened asks for the keyboard one pass later,
/// which is after the tap. Run that pass now. `before` had the focus at the
/// start of this pass.
pub fn open_in_time(ctx: &egui::Context, before: Option<egui::Id>) {
    let now = ctx.memory(|m| m.focused());
    if now.is_some() && now != before && ctx.input(|i| i.has_touch_screen()) {
        ctx.request_discard("a text box needs the keyboard during the tap");
    }
}

/// How far to lift the page so that a line of text at `y` stays clear of the
/// keyboard, given how far it is lifted now. All in points.
///
/// A page inside another page is not told how high the keyboard is, so this
/// keeps to the part that is free on small phones.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn lift(y: f32, high: f32, now: f32) -> f32 {
    // On its side, a phone has little left above the keyboard.
    let free = if high < 450.0 { 0.25 } else { 0.45 };
    let seen = y - now;
    if (0.0..=free * high).contains(&seen) { now } else { (y - 0.2 * high).max(0.0) }
}

#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub struct Keyboard {
    lifted: f32,
    ready: bool,
}

#[cfg(target_arch = "wasm32")]
impl Keyboard {
    /// Before eframe hands the focus to its hidden text field.
    pub fn follow(&mut self, ctx: &egui::Context, ime: Option<&egui::output::IMEOutput>) {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else { return };
        if !self.ready {
            self.ready = prepare(&document, ctx).is_some();
        }
        let (touch, focused, held, high) = ctx.input(|i| {
            let held = i.pointer.any_down() || i.any_touches();
            (i.has_touch_screen(), i.focused, held, i.content_rect().height())
        });
        let to = match ime.filter(|_| touch && focused) {
            Some(ime) => lift(ime.cursor_rect.center().y, high, self.lifted),
            // What is under a finger stays there until it lets go.
            None if held => self.lifted,
            None => 0.0,
        };
        if to == self.lifted {
            return;
        }
        self.lifted = to;
        // Moves the canvas and the text field alike. eframe reads where the
        // canvas is at every touch.
        if let Some(body) = document.body() {
            let css =
                if to == 0.0 { "none".into() } else { format!("translateY({}px)", -to * ctx.zoom_factor()) };
            body.style().set_property("transform", &css).ok();
        }
    }
}

/// Keep the phone from correcting formulas and names, and notice when the
/// keyboard is closed with its own button.
#[cfg(target_arch = "wasm32")]
fn prepare(document: &web_sys::Document, ctx: &egui::Context) -> Option<()> {
    use eframe::wasm_bindgen::{JsCast, closure::Closure};
    let field = document.query_selector("#fishsticks ~ input").ok()??;
    for name in ["autocorrect", "autocomplete"] {
        field.set_attribute(name, "off").ok()?;
    }
    field.set_attribute("spellcheck", "false").ok()?;
    let ctx = ctx.clone();
    let closed = Closure::<dyn Fn()>::new(move || ctx.request_repaint());
    field.add_event_listener_with_callback("blur", closed.as_ref().unchecked_ref()).ok()?;
    // It lives as long as the page.
    closed.forget();
    Some(())
}

#[cfg(test)]
mod tests {
    use super::lift;

    #[test]
    fn text_stays_above_the_keyboard() {
        // High enough already.
        assert_eq!(lift(200.0, 660.0, 0.0), 0.0);
        // Low down, on a phone held upright and on its side.
        for (y, high, free) in [(640.0, 660.0, 0.45), (420.0, 660.0, 0.45), (200.0, 390.0, 0.25)] {
            let by = lift(y, high, 0.0);
            assert!((0.0..=free * high).contains(&(y - by)));
            // It then stays put while the text is typed.
            assert_eq!(lift(y, high, by), by);
        }
        // From a low box to one at the top.
        assert_eq!(lift(30.0, 660.0, 400.0), 0.0);
    }
}
