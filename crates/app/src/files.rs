//! Saving and opening scenes, and links that hold a whole scene.
//! A scene is stored as a script. See docs/app/commands.md.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use eframe::egui;
use std::future::Future;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Largest script a link may unpack to, so that a bad link cannot fill memory.
const LARGEST: usize = 4 << 20;

pub struct Files {
    send: Sender<Result<String, String>>,
    receive: Receiver<Result<String, String>>,
}

impl Default for Files {
    fn default() -> Self {
        let (send, receive) = channel();
        Self { send, receive }
    }
}

impl Files {
    /// Ask for a file. Its text arrives later through `arrived`.
    pub fn open(&self, ctx: &egui::Context) {
        let (send, ctx) = (self.send.clone(), ctx.clone());
        let picked = dialog().pick_file();
        run(async move {
            let Some(file) = picked.await else { return };
            let text = String::from_utf8(file.read().await)
                .map_err(|_| format!("{} is not a Fishsticks scene.", file.file_name()));
            let _ = send.send(text);
            ctx.request_repaint();
        });
    }

    pub fn save(&self, ctx: &egui::Context, title: &str, script: String) {
        let (send, ctx) = (self.send.clone(), ctx.clone());
        let plain = |c: char| if c.is_alphanumeric() || " -".contains(c) { c } else { '_' };
        let name: String = title.chars().map(plain).collect();
        let picked = dialog().set_file_name(format!("{name}.fish")).save_file();
        run(async move {
            let Some(file) = picked.await else { return };
            if let Err(e) = file.write(script.as_bytes()).await {
                let _ = send.send(Err(format!("The scene was not saved: {e}")));
                ctx.request_repaint();
            }
        });
    }

    /// A file that was opened since the last call, or what went wrong.
    pub fn arrived(&self) -> Option<Result<String, String>> {
        self.receive.try_recv().ok()
    }
}

fn dialog() -> rfd::AsyncFileDialog {
    rfd::AsyncFileDialog::new().add_filter("Fishsticks scene", &["fish"])
}

#[cfg(target_arch = "wasm32")]
fn run(work: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(work);
}

#[cfg(not(target_arch = "wasm32"))]
fn run(work: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || pollster::block_on(work));
}

/// The part of a link after `#`.
pub fn pack(script: &str) -> String {
    format!("s={}", URL_SAFE_NO_PAD.encode(miniz_oxide::deflate::compress_to_vec(script.as_bytes(), 9)))
}

pub fn unpack(part: &str) -> Option<String> {
    let bytes = URL_SAFE_NO_PAD.decode(part.strip_prefix("s=")?).ok()?;
    let text = miniz_oxide::inflate::decompress_to_vec_with_limit(&bytes, LARGEST).ok()?;
    String::from_utf8(text).ok()
}

/// Whether this runs inside another page, which may block downloads and hide
/// the address.
pub fn framed() -> bool {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window().is_some_and(|w| w.parent().ok().flatten().is_none_or(|p| p != w));
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// The address of this page, without its `#` part. A desktop window has none.
pub fn page() -> Option<String> {
    if framed() {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    return web_sys::window()?.location().href().ok()?.split('#').next().map(str::to_owned);
    #[cfg(not(target_arch = "wasm32"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_holds_the_whole_script() {
        let script = "create ball Red -r 0.25\nrun 10 s\n".repeat(40);
        let part = pack(&script);
        assert!(part.len() < script.len() / 4);
        assert_eq!(unpack(&part).as_deref(), Some(script.as_str()));
    }

    #[test]
    fn a_damaged_link_is_refused() {
        for bad in ["", "twins", "s=", "s=!!", "s=AAAA"] {
            assert_eq!(unpack(bad), None, "{bad}");
        }
    }
}
