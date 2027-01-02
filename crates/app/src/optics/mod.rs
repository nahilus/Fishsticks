//! Light as labs: rays on a bench, waves behind slits and lenses, soap films,
//! filters, and some of everyday life. See docs/engine/light.md.

pub(crate) mod colour;
mod film;
mod filters;
mod fish;
mod headlights;
mod lake;
mod photo;
mod rainbow;
mod rays;
mod table;

use crate::camera::Camera;
use crate::lab::Lab;
use crate::theme;
use eframe::egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Painter, Pos2, Rect, Shape, Stroke, TextureHandle,
    TextureOptions, Vec2,
};
use fs_core::V3;
use fs_optics::Ray;

pub use film::soap;
pub use filters::filters;
pub use fish::fish;
pub use headlights::headlights;
pub use lake::lake;
pub use photo::photo;
pub use rainbow::rainbow;
pub use rays::{fibre, mirror, prism, refraction, telescope};
pub use table::{blue_sky, dark_ring, ether, grating, lens_waves, one_slit, speckle, two_arms, two_slits};

/// A dark room, in which light shows.
pub(crate) const NIGHT: Color32 = Color32::from_rgb(0x14, 0x1A, 0x1C);
pub(crate) const CHALK: Color32 = Color32::from_rgb(0xD8, 0xE2, 0xDC);
pub(crate) const FAINT: Color32 = Color32::from_rgb(0x7C, 0x8B, 0x86);

/// From metres to points on the screen.
pub(crate) struct Paper<'a> {
    pub(crate) painter: &'a Painter,
    pub(crate) rect: Rect,
    pub(crate) camera: &'a Camera,
}

impl Paper<'_> {
    pub(crate) fn at(&self, r: V3) -> Pos2 {
        let [x, y] = self.camera.to_screen(r);
        self.rect.min + Vec2::new(x as f32, y as f32)
    }

    /// Darkness between two corners.
    pub(crate) fn night(&self, a: V3, b: V3) -> Rect {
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
    pub(crate) fn within(&self, room: Rect) -> Painter {
        self.painter.with_clip_rect(room.intersect(self.painter.clip_rect()))
    }
}

pub(crate) fn words(painter: &Painter, at: Pos2, anchor: Align2, text: impl Into<String>, colour: Color32) {
    painter.text(at, anchor, text.into(), FontId::proportional(13.0 * letters(painter)), colour);
}

/// Letters shrink a little where the paper is small, as on a phone, so that fewer
/// of them run into each other.
pub(crate) fn letters(painter: &Painter) -> f32 {
    (painter.clip_rect().width() / 520.0).clamp(0.65, 1.0)
}

/// A broken line.
pub(crate) fn dashes(painter: &Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.extend(Shape::dashed_line(&[a, b], stroke, 5.0, 4.0));
}

/// A picture made of dots, kept from frame to frame. Copies draw their own.
#[derive(Default)]
pub(crate) struct Slide(Option<TextureHandle>);

impl Clone for Slide {
    fn clone(&self) -> Self {
        Self(None)
    }
}

impl Slide {
    /// `dots` go row by row from the top.
    pub(crate) fn show(&mut self, painter: &Painter, onto: Rect, size: [usize; 2], dots: Vec<Color32>) {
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

/// From one flash of a lamp to the next, in seconds: 25 cm of light.
const FLASHES: f64 = 0.25 / 299_792_458.0;

/// Light on its way, with flashes that show how fast it goes. `bright` gives
/// the brightness of a ray, or nothing to leave it out.
fn light(p: &Paper, painter: &Painter, rays: &[Ray], now: f64, bright: impl Fn(&Ray) -> Option<f64>) {
    for r in rays {
        let Some(bright) = bright(r).filter(|&b| b > 0.0) else { continue };
        let tint = colour::pure(r.wave);
        let (a, b) = (p.at(r.from), p.at(r.to));
        painter.line_segment([a, b], Stroke::new(2.0, colour::added(tint, bright)));
        let takes = r.takes();
        if bright < 0.15 || takes == 0.0 {
            continue;
        }
        let mut left = ((now - r.start - takes) / FLASHES).ceil().max(0.0) * FLASHES;
        while left <= now - r.start {
            let at = a + (b - a) * ((now - r.start - left) / takes) as f32;
            painter.circle_filled(at, 3.4, colour::added(tint.map(|x| x * 0.5 + 0.35), bright));
            left += FLASHES;
        }
    }
}

/// Something that can be dragged.
pub(crate) fn handle(painter: &Painter, at: Pos2) {
    painter.circle(at, 8.0, theme::YELLOW, Stroke::new(2.0, theme::INK));
}

/// An eye that looks along `way`, on the screen.
pub(crate) fn eye(painter: &Painter, at: Pos2, way: Vec2) {
    let way = way.normalized();
    painter.circle(at, 13.0, Color32::WHITE, Stroke::new(2.0, theme::INK));
    painter.circle_filled(at + way * 6.0, 6.5, Color32::from_rgb(0x3C, 0x7D, 0xA9));
    painter.circle_filled(at + way * 8.0, 3.4, theme::INK);
}

fn square(x: f64) -> f64 {
    x * x
}

fn boxed(lab: impl Lab + 'static) -> Box<dyn Lab> {
    Box::new(lab)
}
