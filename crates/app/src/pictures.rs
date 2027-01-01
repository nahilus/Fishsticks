//! `fishsticks --pictures FOLDER [ID...]` takes the pictures for the catalog:
//! every scene after a few seconds, without the controls. See
//! docs/app/catalog.md.

use crate::app::Fishsticks;
use crate::catalog::PICTURE;
use crate::lab::LABS;
use eframe::egui::{self, ColorImage, Ui, ViewportCommand};
use fs_scene::PRESETS;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Points of the window, and pixels to a point.
const WINDOW: [f32; 2] = [560.0, 350.0];
const FINE: f32 = 2.0;

/// Seconds of watching before the picture, and how much closer to look. A scene
/// that shows little after two seconds, or is small in its view, has its own.
const USUAL: (f64, f64) = (2.0, 1.0);
const OTHERS: &[(&str, f64, f64)] = &[
    ("ship", 2.0, 1.6),
    ("two-balls", 1.5, 1.3),
    ("truck", 2.0, 1.2),
    ("boat", 2.0, 1.5),
    ("astronauts", 2.0, 1.3),
    ("skydiver", 4.0, 3.0),
    ("towed", 2.0, 1.7),
    ("bouncing", 2.0, 1.5),
    ("belt", 2.0, 1.5),
    ("bump", 1.5, 1.8),
    ("drop", 1.2, 1.0),
    ("orbit", 5.0, 1.5),
    ("solar-system", 4.0, 1.3),
    ("spring", 2.0, 1.5),
    ("twins", 2.0, 1.6),
    ("lightning", 2.0, 1.3),
    ("crash", 2.0, 1.8),
    ("pulse", 0.5, 1.0),
    ("joined", 0.8, 1.0),
    ("harmonics", 9.0, 1.0),
    ("pipe", 2.0, 1.15),
    ("electrons", 25.0, 1.0),
    ("hole-picture", 12.0, 1.0),
    ("why-fall", 0.6, 1.0),
    ("straight", 3.2, 1.0),
    ("fall-in", 5.0, 1.0),
    ("ripples", 8.0, 1.0),
    ("tunnel", 1.6, 1.0),
    ("corral", 4.0, 1.0),
    ("spin", 9.0, 1.0),
    ("shells", 1.0, 1.0),
    ("uranium", 20.0, 1.0),
    ("shields", 6.0, 1.0),
    ("cloud", 9.0, 1.0),
    ("moon", 2.5, 1.0),
    ("tides", 6.0, 1.0),
    ("expanding", 4.0, 1.0),
    ("one-space", 7.0, 1.25),
    ("dead-stars", 6.0, 1.15),
    ("floating-balls", 1.6, 1.2),
    ("small-world", 9.0, 1.1),
    ("space-pool", 1.7, 1.0),
    ("figure-eight", 4.0, 1.0),
    ("into-the-stands", 2.8, 1.1),
    ("flat-bend", 5.0, 1.0),
    ("let-go", 0.8, 1.2),
    ("crossing", 2.4, 1.6),
    ("lost-wheel", 5.0, 1.1),
    ("space-station", 4.0, 1.0),
    ("measure-gravity", 0.0, 1.05),
    ("mercury", 14.0, 1.0),
    ("orbit-clocks", 6.0, 1.0),
    ("past-the-sun", 1.0, 1.0),
];

pub struct Shoot {
    folder: PathBuf,
    /// Scenes to come. The last is next.
    left: Vec<&'static str>,
    now: Option<&'static str>,
    /// Frames since the scene was opened.
    frames: u32,
    taken: (Sender<Arc<ColorImage>>, Receiver<Arc<ColorImage>>),
}

impl Shoot {
    fn new(folder: PathBuf, only: &[String]) -> Self {
        let all = PRESETS.iter().map(|p| p.id).chain(LABS.iter().map(|l| l.id));
        let mut left: Vec<_> = all.filter(|id| only.is_empty() || only.iter().any(|o| o == id)).collect();
        left.reverse();
        Self { folder, left, now: None, frames: 0, taken: channel() }
    }
}

pub fn run(folder: PathBuf, only: &[String]) -> eframe::Result {
    let size = [WINDOW[0] * FINE, WINDOW[1] * FINE];
    let viewport = egui::ViewportBuilder::default().with_inner_size(size).with_decorations(false);
    // Not the size of the last window, or each run would be closer up than the one before.
    let options = eframe::NativeOptions { viewport, persist_window: false, ..Default::default() };
    let shoot = Shoot::new(folder, only);
    let make = |cc: &eframe::CreationContext<'_>| {
        cc.egui_ctx.set_zoom_factor(FINE);
        let mut app = Fishsticks::new(cc, None);
        app.shoot = Some(shoot);
        app.panel = None;
        (app.shown.names, app.shown.clocks) = (false, false);
        Ok(Box::new(app) as Box<dyn eframe::App>)
    };
    eframe::run_native("fishsticks", options, Box::new(make))
}

/// One frame: open the next scene, wait until it has settled, or keep what was
/// taken.
pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    let Some(mut shoot) = app.shoot.take() else { return };
    if let (Ok(image), Some(id)) = (shoot.taken.1.try_recv(), shoot.now) {
        let to = shoot.folder.join(format!("{id}.png"));
        match save(&image, &to) {
            Ok(()) => println!("{}", to.display()),
            Err(e) => eprintln!("{}: {e}", to.display()),
        }
        shoot.now = None;
    }
    if shoot.now.is_none() {
        shoot.now = shoot.left.pop();
        shoot.frames = 0;
        match shoot.now {
            Some(id) => app.open_scene(id),
            None => ctx.send_viewport_cmd(ViewportCommand::Close),
        }
    }
    let own = OTHERS.iter().find(|o| Some(o.0) == shoot.now);
    let (wait, closer) = own.map_or(USUAL, |o| (o.1, o.2));
    if let (0, Some(id)) = (shoot.frames, shoot.now) {
        // Seen from the skydiver nothing moves, but forces show.
        app.shown.forces = id == "skydiver";
        let clock = app.clock();
        let steps = (wait * clock.speed() / clock.step_size()).round() as u64;
        clock.play(false);
        clock.seek(clock.first() + steps);
    }
    shoot.frames += 1;
    // By now the scene has been fitted to the window.
    if shoot.frames == 3 {
        let middle = app.camera.size.map(|s| s / 2.0);
        app.camera.zoom(closer, middle);
    }
    // Arrows take a moment to find their scale.
    if shoot.frames == 40 {
        let taken = shoot.taken.0.clone();
        ctx.request_screenshot(move |image| drop(taken.send(image)));
    }
    app.shoot = Some(shoot);
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| app.scene(ui));
    ctx.request_repaint();
}

/// Smaller, each pixel the mean of those it covers.
fn shrink(image: &ColorImage) -> Vec<u8> {
    let [w, h] = PICTURE;
    let [from_w, from_h] = image.resolution();
    let mut out = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let rows = y * from_h / h..((y + 1) * from_h).div_ceil(h);
            let columns = x * from_w / w..((x + 1) * from_w).div_ceil(w);
            let all = rows.flat_map(|r| columns.clone().map(move |c| image.pixels()[r * from_w + c]));
            let (sum, n) = all.fold(([0u32; 3], 0u32), |(s, n), p| {
                ([s[0] + u32::from(p.r()), s[1] + u32::from(p.g()), s[2] + u32::from(p.b())], n + 1)
            });
            out.extend(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    out
}

fn save(image: &ColorImage, to: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(to)?);
    let mut encoder = png::Encoder::new(file, PICTURE[0] as u32, PICTURE[1] as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::High);
    encoder.write_header()?.write_image_data(&shrink(image))?;
    Ok(())
}
