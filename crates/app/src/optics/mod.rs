//! Light as labs: rays on a bench, waves behind slits and lenses, soap films,
//! polarising filters and telescopes. See docs/engine/light.md.

mod behind;
mod colour;
mod film;
mod filters;
mod rays;
mod stars;

use crate::camera::Camera;
use crate::lab::Lab;
use crate::theme;
use eframe::egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use fs_core::V3;

pub use behind::{lens_waves, one_slit, two_slits};
pub use film::soap;
pub use filters::filters;
pub use rays::{fibre, glare, lens, mirror, prism, refraction, telescope};
pub use stars::stars;

/// A dark room, in which light shows.
const NIGHT: Color32 = Color32::from_rgb(0x14, 0x1A, 0x1C);
const CHALK: Color32 = Color32::from_rgb(0xD8, 0xE2, 0xDC);
const FAINT: Color32 = Color32::from_rgb(0x7C, 0x8B, 0x86);

/// From metres to points on the screen.
struct Paper<'a> {
    painter: &'a Painter,
    rect: Rect,
    camera: &'a Camera,
}

impl Paper<'_> {
    fn at(&self, r: V3) -> Pos2 {
        let [x, y] = self.camera.to_screen(r);
        self.rect.min + Vec2::new(x as f32, y as f32)
    }

    /// Darkness between two corners.
    fn night(&self, a: V3, b: V3) -> Rect {
        let room = Rect::from_two_pos(self.at(a), self.at(b));
        self.painter.rect(
            room,
            CornerRadius::same(10),
            NIGHT,
            Stroke::new(1.5, theme::INK),
            eframe::egui::StrokeKind::Outside,
        );
        room
    }

    /// The same, but with a painter that stays inside.
    fn within(&self, room: Rect) -> Painter {
        self.painter.with_clip_rect(room.intersect(self.painter.clip_rect()))
    }
}

fn words(painter: &Painter, at: Pos2, anchor: Align2, text: impl Into<String>, colour: Color32) {
    painter.text(at, anchor, text.into(), FontId::proportional(13.0), colour);
}

/// A broken line.
fn dashes(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.extend(Shape::dashed_line(&[a, b], stroke, 5.0, 4.0));
}

/// A picture made of dots, kept from frame to frame. Copies draw their own.
#[derive(Default)]
struct Slide(Option<TextureHandle>);

impl Clone for Slide {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl Slide {
    /// `dots` go row by row from the top.
    fn show(&mut self, painter: &Painter, onto: Rect, size: [usize; 2], dots: Vec<Color32>) {
        let image = ColorImage::new(size, dots);
        let picture = match &mut self.0 {
            Some(p) => {
                p.set(image, TextureOptions::LINEAR);
                &*p
            }
            empty => empty.insert(painter.ctx().load_texture("light", image, TextureOptions::LINEAR)),
        };
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.add(Shape::image(picture.id(), onto, whole, Color32::WHITE));
    }
}

fn boxed(lab: impl Lab + 'static) -> Box<dyn Lab> {
    Box::new(lab)
}
