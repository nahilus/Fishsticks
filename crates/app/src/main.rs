//! Fishsticks, for desktop and browser. See docs/app/.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod ask;
mod camera;
mod camera3;
mod canvas;
mod catalog;
mod console;
mod fields;
mod files;
mod fluids;
mod format;
mod formula;
mod gas;
mod handles;
mod heat;
mod hotbar;
mod icons;
mod keyboard;
mod lab;
mod learn;
mod make;
mod mind;
mod modern;
mod notebook;
mod nuclei;
mod optics;
mod panels;
#[cfg(not(target_arch = "wasm32"))]
mod pictures;
mod plots;
mod sight;
mod solids;
mod space;
mod spacetime;
mod stars;
mod theme;
mod timeline;
#[cfg(not(target_arch = "wasm32"))]
mod update;
mod vectors;
mod waves;

use app::Fishsticks;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let mut words = std::env::args().skip(1);
    // The name of a scene, or a saved file.
    let scene = words.next();
    if scene.as_deref() == Some("--pictures") {
        let folder = words.next().unwrap_or_else(|| "crates/app/pictures".into());
        return pictures::run(folder.into(), &words.collect::<Vec<_>>());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Fishsticks")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([360.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "fishsticks",
        options,
        Box::new(|cc| Ok(Box::new(Fishsticks::new(cc, scene.as_deref())))),
    )?;
    update::start_next();
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        let window = web_sys::window().expect("a browser window");
        let document = window.document().expect("a page");
        let canvas = document.get_element_by_id("fishsticks").expect("the canvas");
        let canvas = canvas.dyn_into::<web_sys::HtmlCanvasElement>().expect("a canvas");
        let note = document.get_element_by_id("note");
        // The part of the address after # names a scene or holds one.
        let scene = window.location().hash().ok().map(|h| h.trim_start_matches('#').to_owned());
        let runner = eframe::WebRunner::new();
        let start = runner.start(
            canvas,
            Default::default(),
            Box::new(move |cc| Ok(Box::new(Fishsticks::new(cc, scene.as_deref())))),
        );
        let result = start.await;
        if let Some(note) = note {
            match result {
                Ok(()) => note.remove(),
                Err(_) => note.set_text_content(Some(
                    "Fishsticks needs WebGPU or WebGL2, and this browser offers neither.",
                )),
            }
        }
    });
}
