//! The row of things to build with. Drag one onto the scene, or tap it and then
//! tap a place. Above it is a short bar for whatever is selected.
//! See docs/app/scene-editing.md.

use crate::app::{Fishsticks, Panel};
use crate::icons::{self, Icon};
use crate::make::{Join, Shape, Tool};
use crate::{panels, theme};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Key, Order, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use fs_bodies::Solid;
use fs_core::{Observer, Spacetime, V3};

const SLOTS: [(Tool, Icon); 10] = [
    (Tool::Add(Shape::Ball), Icon::Ball),
    (Tool::Add(Shape::Box), Icon::Box),
    (Tool::Add(Shape::Beam), Icon::Beam),
    (Tool::Add(Shape::Disc), Icon::Disc),
    (Tool::Add(Shape::Hoop), Icon::Hoop),
    (Tool::Add(Shape::Triangle), Icon::Triangle),
    (Tool::Add(Shape::Hexagon), Icon::Hexagon),
    (Tool::Join(Join::Spring), Icon::Spring),
    (Tool::Join(Join::Rod), Icon::Rod),
    (Tool::Join(Join::Pin), Icon::Pin),
];
const KEYS: [Key; 10] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
    Key::Num0,
];

/// Why a tool cannot be used in this scene.
fn barred(app: &Fishsticks, tool: Tool) -> Option<&'static str> {
    if app.session.world().spacetime() == Spacetime::Galilean {
        return None;
    }
    match tool {
        Tool::Join(_) => {
            Some("Springs, rods and pins act at once over a distance, so they cannot exist near light speed.")
        }
        Tool::Add(shape) if shape != Shape::Ball => {
            Some("Nothing is rigid near light speed. Only balls are offered here.")
        }
        _ => None,
    }
}

pub fn keys(app: &mut Fishsticks, ctx: &egui::Context) {
    for (key, (tool, _)) in KEYS.into_iter().zip(SLOTS) {
        if ctx.input(|i| i.key_pressed(key)) {
            app.take(tool);
        }
    }
}

impl Fishsticks {
    /// Take a tool in hand, or put it back if it already is.
    fn take(&mut self, tool: Tool) {
        if let Some(why) = barred(self, tool) {
            self.notice = Some(why.into());
            return;
        }
        self.notice = None;
        self.tool = if self.tool == tool { Tool::Select } else { tool };
        self.grip = None;
    }
}

pub fn show(app: &mut Fishsticks, ctx: &egui::Context, canvas: Rect) {
    let middle = |bottom: f32| Pos2::new(canvas.center().x, bottom);
    let area = |id: &'static str, bottom: f32| {
        egui::Area::new(egui::Id::unique(id)).pivot(Align2::CENTER_BOTTOM).fixed_pos(middle(bottom))
    };
    let mut bottom = canvas.bottom() - 10.0;
    app.bar = Rect::NOTHING;
    if app.shows_hotbar() {
        app.bar = slots(app, ctx, canvas.width(), area("hotbar", bottom));
        bottom = app.bar.top() - 7.0;
    }
    let mut row = |app: &mut Fishsticks, id, fill: &mut dyn FnMut(&mut Fishsticks, &mut Ui)| {
        let shown = area(id, bottom).show(ctx, |ui| {
            panels::card().inner_margin(egui::Margin::symmetric(10, 4)).show(ui, |ui| {
                ui.set_max_width(canvas.width() - 44.0);
                fill(app, ui);
            });
        });
        app.bar = app.bar.union(shown.response.rect);
        bottom = shown.response.rect.top() - 7.0;
    };
    if app.line.open {
        row(app, "command", &mut |app, ui| {
            ui.set_width((canvas.width() - 60.0).min(620.0));
            crate::console::show(app, ui);
        });
    }
    if let Some(hint) = app.tool.hint(app.grip.is_some()) {
        row(app, "hint", &mut |app, ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(app.tool.name()).strong());
                ui.add(egui::Label::new(RichText::new(hint).small()).wrap());
                if icons::button(ui, Icon::Close, "Put it back (Esc)").clicked() {
                    (app.tool, app.grip) = (Tool::Select, None);
                }
            });
        });
    } else if !app.selected.is_empty() {
        row(app, "selection", &mut chosen);
    } else if app.nothing_yet() && app.drag.is_none() {
        row(app, "start", &mut |_, ui| {
            ui.label(RichText::new("Drag something up into the scene").color(theme::SOFT_INK));
        });
    }
    if let Some(notice) = app.notice.clone() {
        row(app, "notice", &mut |app, ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(RichText::new(&notice).small()).wrap());
                if icons::button(ui, Icon::Close, "Close").clicked() {
                    app.notice = None;
                }
            });
        });
    }
    carry(app, ctx, canvas);
}

fn slots(app: &mut Fishsticks, ctx: &egui::Context, width: f32, area: egui::Area) -> Rect {
    // Ten slots fit the narrowest phone.
    let side = ((width - 42.0) / SLOTS.len() as f32).clamp(28.0, 50.0);
    let bar = area.show(ctx, |ui| {
        panels::card().inner_margin(5).show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.horizontal(|ui| {
                for (i, (tool, icon)) in SLOTS.into_iter().enumerate() {
                    if i == 7 {
                        let (gap, _) = ui.allocate_exact_size(Vec2::new(7.0, side), Sense::hover());
                        let line = Stroke::new(1.0, theme::EDGE);
                        ui.painter().vline(gap.center().x, gap.shrink(7.0).y_range(), line);
                    }
                    slot(app, ui, i, tool, icon, side);
                }
            });
        });
    });
    bar.response.rect
}

fn slot(app: &mut Fishsticks, ui: &mut Ui, index: usize, tool: Tool, icon: Icon, side: f32) {
    let why_not = barred(app, tool);
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
    let name = tool.name();
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, why_not.is_none(), &name));
    let held = app.tool == tool || app.drag == Some(tool);
    let paint = ui.painter();
    if held {
        paint.rect(
            rect.shrink(1.0),
            9.0,
            theme::PICKED,
            Stroke::new(2.0, theme::GREEN),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() && why_not.is_none() {
        paint.rect_filled(rect.shrink(1.0), 9.0, theme::INK.gamma_multiply(0.07));
    }
    let faint = if why_not.is_some() { 0.25 } else { 1.0 };
    let fill = if index < 7 { theme::ink(theme::body("", index)) } else { theme::CARD };
    let inner = rect.shrink(side * 0.2);
    icon.paint(paint, inner, theme::INK.gamma_multiply(faint), fill.gamma_multiply(faint));
    if side >= 46.0 && why_not.is_none() {
        let key = format!("{}", (index + 1) % 10);
        let at = rect.left_top() + Vec2::new(7.0, 8.0);
        paint.text(at, Align2::CENTER_CENTER, key, FontId::proportional(9.0), theme::SOFT_INK);
    }
    if response.clicked() {
        app.take(tool);
    }
    if response.drag_started() {
        match why_not {
            Some(why) => app.notice = Some(why.into()),
            None => {
                (app.tool, app.grip, app.notice) = (Tool::Select, None, None);
                app.drag = Some(tool);
            }
        }
    }
    let response = response.on_hover_cursor(CursorIcon::Grab);
    if app.drag.is_none() {
        response.on_hover_text(why_not.unwrap_or(&name));
    }
}

/// What is being dragged off the hotbar, and letting go of it.
fn carry(app: &mut Fishsticks, ctx: &egui::Context, canvas: Rect) {
    let Some(tool) = app.drag else { return };
    let (at, released, down) =
        ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_released(), i.pointer.any_down()));
    let Some(at) = at else { return };
    let free = canvas.contains(at) && !app.bar.contains(at);
    if released || !down {
        app.drag = None;
        if released && free {
            app.drop_tool(tool, at);
        }
        return;
    }
    ctx.set_cursor_icon(CursorIcon::Grabbing);
    let layer = egui::LayerId::new(Order::Tooltip, egui::Id::unique("carried"));
    let painter = ctx.layer_painter(layer);
    match tool {
        Tool::Add(shape) if free => ghost(app, &painter, shape, at),
        _ => {
            let icon = SLOTS.iter().find(|s| s.0 == tool).map_or(Icon::Ball, |s| s.1);
            let fill = theme::GREEN.gamma_multiply(0.4);
            icon.paint(&painter, Rect::from_center_size(at, Vec2::splat(30.0)), theme::INK, fill);
        }
    }
}

/// The thing as it will be, before it is there.
pub fn ghost(app: &Fishsticks, painter: &egui::Painter, shape: Shape, at: Pos2) {
    let scale = app.camera.scale;
    let fill = theme::GREEN.gamma_multiply(0.3);
    let stroke = Stroke::new(1.6, theme::GREEN);
    match shape.solid(shape.size(scale)) {
        Solid::Plate { corners } => {
            let point = |c: &V3| at + Vec2::new((c.x * scale) as f32, (-c.y * scale) as f32);
            painter.add(egui::Shape::convex_polygon(corners.iter().map(point).collect(), fill, stroke));
        }
        solid => {
            painter.circle(at, (solid.reach() * scale) as f32, fill, stroke);
        }
    }
}

/// Name, mass and what can be done with the selection.
fn chosen(app: &mut Fishsticks, ui: &mut Ui) {
    let usual = std::mem::replace(&mut ui.spacing_mut().interact_size.y, 32.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().interact_size.y = usual;
        ui.spacing_mut().item_spacing.x = 4.0;
        let one = if let &[id] = app.selected.as_slice() { Some(id) } else { None };
        match one {
            Some(id) => {
                let w = app.session.world();
                let name = RichText::new(w.name(id)).strong();
                let mut mass = w.mass(id);
                ui.add(egui::Label::new(name).truncate());
                if mass > 0.0 {
                    let speed = mass * 0.01;
                    let field = egui::DragValue::new(&mut mass)
                        .speed(speed)
                        .range(1e-30..=1e40)
                        .custom_formatter(|v, _| crate::format::number(v))
                        .suffix(" kg");
                    let field = ui.add(field).on_hover_text("Mass: drag sideways, or click to type");
                    if field.changed() {
                        let solid = app.session.world().solid(id).clone();
                        // One drag is one undo.
                        if !field.dragged() || field.drag_started() {
                            app.session.keep_for_undo();
                        }
                        app.session.adjust(|w| w.reshape(id, mass, solid));
                    }
                }
                let open = app.panel == Some(Panel::Object);
                let ink = if open { theme::GREEN } else { theme::INK };
                if icons::button_in(ui, Icon::Details, "All its values", ink, true).clicked() {
                    app.panel = if open { None } else { Some(Panel::Object) };
                }
                let here = app.camera.observer == Observer::at(id);
                if icons::button_in(ui, Icon::Eye, "See everything relative to this", theme::INK, !here)
                    .clicked()
                {
                    app.look_from(id.into());
                }
                if icons::button(ui, Icon::Copy, "Make another (Ctrl D)").clicked() {
                    app.duplicate();
                }
            }
            None => {
                ui.label(RichText::new(format!("{} objects", app.selected.len())).strong());
            }
        }
        let arrows = icons::button(ui, Icon::Arrows, "Your vectors on it");
        let list = egui::Popup::menu(&arrows).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        list.align(egui::RectAlign::TOP_START).show(|ui| {
            ui.set_width(250.0);
            ui.spacing_mut().button_padding = [9.0, 5.0].into();
            let tallest = (ui.ctx().content_rect().height() - 200.0).max(150.0);
            let list = egui::ScrollArea::vertical().max_height(tallest).min_scrolled_height(tallest);
            list.show(ui, |ui| crate::vectors::ticks(app, ui));
        });
        if icons::button_in(ui, Icon::Bin, "Remove (Delete)", BIN, true).clicked() {
            app.delete_selected();
        }
    });
}

const BIN: Color32 = Color32::from_rgb(0xB3, 0x3A, 0x2B);
