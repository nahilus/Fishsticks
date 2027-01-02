//! Fetching the model that understands questions. It is not part of the app: the
//! first question asks whether to download it, and the app works without it. See
//! docs/app/ask.md.

use crate::theme;
use eframe::egui;
use fs_ask::{Mind, QUESTION, Thought};
use std::sync::mpsc::{Receiver, Sender, channel};

enum News {
    /// There is one to download, of this many bytes.
    Offer(usize),
    Got(usize),
    Here(Box<Mind>),
    Failed,
}

#[derive(Default)]
enum State {
    /// Nobody has looked yet.
    #[default]
    Unknown,
    /// None was found so far.
    Absent,
    Offered(usize),
    /// Bytes so far, and all of them.
    Coming(usize, usize),
    Here(Box<Mind>),
}

pub struct Reader {
    state: State,
    failed: bool,
    /// The person has been asked whether to download it.
    asked: bool,
    send: Sender<News>,
    receive: Receiver<News>,
}

impl Default for Reader {
    fn default() -> Self {
        let (send, receive) = channel();
        Self { state: State::Unknown, failed: false, asked: false, send, receive }
    }
}

impl Reader {
    /// Look for the model, and take in what has come. Says whether it is now
    /// here and was not before.
    pub fn listen(&mut self, ctx: &egui::Context) -> bool {
        if matches!(self.state, State::Unknown) {
            self.state = State::Absent;
            look(self.send.clone(), ctx.clone());
        }
        let mut new = false;
        for news in self.receive.try_iter() {
            match (news, &mut self.state) {
                (News::Offer(size), s) => *s = State::Offered(size),
                (News::Got(n), State::Coming(so_far, _)) => *so_far += n,
                (News::Got(_), _) => {}
                (News::Here(m), s) => (*s, new) = (State::Here(m), true),
                (News::Failed, s) => {
                    self.failed = true;
                    *s = if let State::Coming(_, size) = *s { State::Offered(size) } else { State::Absent };
                }
            }
        }
        new
    }

    pub fn mind(&self) -> Option<&Mind> {
        if let State::Here(m) = &self.state { Some(m) } else { None }
    }

    pub fn begin(&self, question: &str) -> Option<Thought> {
        Some(self.mind()?.begin(&fs_ask::letters(&format!("{QUESTION}{question}"))))
    }

    /// At the first question, ask before anything is downloaded.
    pub fn permission(&mut self, ctx: &egui::Context) {
        let State::Offered(size) = self.state else { return };
        if self.asked {
            return;
        }
        let answer = egui::Modal::new(egui::Id::unique("download the model"));
        let frame = crate::panels::card().inner_margin(16);
        let answer = answer.frame(frame).show(ctx, |ui| {
            ui.set_width(300.0_f32.min(ctx.content_rect().width() - 60.0));
            ui.heading("Download the search model?");
            ui.add_space(4.0);
            let why = "To understand questions in your own words, Fishsticks needs a small language model, \
                       EmbeddingGemma 2. It is downloaded once and runs on this device, so your questions stay \
                       here.";
            ui.add(egui::Label::new(why).wrap());
            ui.add_space(4.0);
            ui.label(egui::RichText::new(format!("Size: {} MB", mega(size))).strong());
            ui.add_space(8.0);
            let yes = egui::RichText::new(format!("Download {} MB", mega(size))).strong();
            if ui.add(egui::Button::new(yes).fill(theme::PICKED)).clicked() {
                return Some(true);
            }
            ui.button("Not now, search by keyword").clicked().then_some(false)
        });
        // A click beside it, or Escape, is a no.
        match answer.inner.or(answer.should_close().then_some(false)) {
            Some(true) => self.download(size, ctx),
            Some(false) => {}
            None => return,
        }
        self.asked = true;
    }

    fn download(&mut self, size: usize, ctx: &egui::Context) {
        self.state = State::Coming(0, size);
        self.failed = false;
        fetch(self.send.clone(), ctx.clone());
    }

    /// Below an answer: the offer again after a no, or how far the download is.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        match self.state {
            State::Offered(size) if self.asked => {
                ui.separator();
                let why = if self.failed {
                    "The download did not work. Check the connection and try again."
                } else {
                    "This was found by keyword. The search model also understands other words for the same thing."
                };
                ui.add(egui::Label::new(egui::RichText::new(why).small()).wrap());
                if ui.button(format!("Download it, {} MB", mega(size))).clicked() {
                    self.download(size, ui.ctx());
                }
            }
            State::Coming(so_far, size) => {
                let part = so_far as f32 / size.max(1) as f32;
                let text = format!("{} of {} MB", mega(so_far), mega(size));
                ui.label(egui::RichText::new("Downloading the search model").small());
                ui.add(egui::ProgressBar::new(part).text(text));
            }
            _ => {}
        }
    }
}

fn mega(bytes: usize) -> f64 {
    (bytes as f64 / 1e6).round()
}

/// `size`, a file in the folder, holds the number of bytes and of parts.
fn sizes(text: &str) -> Option<(usize, usize)> {
    let (bytes, parts) = text.trim().split_once(' ')?;
    Some((bytes.parse().ok()?, parts.parse().ok()?))
}

/// Where a desktop finds it to download. `FISHSTICKS_MIND` names another place.
#[cfg(not(target_arch = "wasm32"))]
const HOME: &str = "https://github.com/nahilus/Fishsticks/releases/download/search-model-1";

#[cfg(not(target_arch = "wasm32"))]
mod disk {
    use super::{HOME, News, sizes};
    use fs_ask::Mind;
    use std::path::{Path, PathBuf};
    use ureq::tls::{RootCerts, TlsConfig};

    /// Where a download is kept for the next time.
    fn kept() -> Option<PathBuf> {
        Some(dirs::data_local_dir()?.join("fishsticks").join("mind"))
    }

    fn open(folder: &Path) -> Option<Mind> {
        let (size, parts) = sizes(&std::fs::read_to_string(folder.join("size")).ok()?)?;
        let mut bytes = Vec::with_capacity(size);
        for i in 0..parts {
            bytes.extend(std::fs::read(folder.join(i.to_string())).ok()?);
        }
        Mind::unpack(&bytes)
    }

    fn get(name: &str) -> Option<Vec<u8>> {
        let home = std::env::var("FISHSTICKS_MIND").unwrap_or(HOME.into());
        // Trust what the computer trusts: schools often put their own certificate
        // between it and the internet.
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
        let ask = ureq::get(format!("{home}/{name}")).config().tls_config(tls).build();
        let mut answer = ask.call().ok()?;
        answer.body_mut().with_config().limit(64 << 20).read_to_vec().ok()
    }

    fn size() -> Option<(usize, usize)> {
        sizes(std::str::from_utf8(&get("size")?).ok()?)
    }

    /// Beside the program or from an earlier download, or else one to offer.
    pub fn look() -> Option<News> {
        let beside = || Some(std::env::current_exe().ok()?.parent()?.join("mind"));
        let here = [beside(), kept()].into_iter().flatten().find_map(|f| open(&f));
        here.map(|m| News::Here(Box::new(m))).or_else(|| Some(News::Offer(size()?.0)))
    }

    pub fn fetch(mut got: impl FnMut(usize)) -> Option<Mind> {
        let folder = kept()?;
        std::fs::create_dir_all(&folder).ok()?;
        let (size, parts) = size()?;
        for i in 0..parts {
            let part = get(&i.to_string())?;
            got(part.len());
            std::fs::write(folder.join(i.to_string()), part).ok()?;
        }
        // Written last, so that half a download does not count as one.
        std::fs::write(folder.join("size"), format!("{size} {parts}")).ok()?;
        open(&folder)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn look(send: Sender<News>, ctx: egui::Context) {
    std::thread::spawn(move || {
        // Tests stay off the network.
        if !cfg!(test)
            && let Some(news) = disk::look()
        {
            let _ = send.send(news);
            ctx.request_repaint();
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch(send: Sender<News>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let tell = |news| {
            let _ = send.send(news);
            ctx.request_repaint();
        };
        let mind = disk::fetch(|n| tell(News::Got(n)));
        tell(mind.map_or(News::Failed, |m| News::Here(Box::new(m))));
    });
}

/// In a browser the model lies in the folder `mind` beside the page, and a copy is
/// kept in the browser's own storage for the next visit.
#[cfg(target_arch = "wasm32")]
mod browser {
    use super::sizes;
    use eframe::wasm_bindgen::{JsCast, JsValue};
    use fs_ask::Mind;
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Cache, Response};

    async fn wait<T: JsCast>(promise: Result<js_sys::Promise, JsValue>) -> Option<T> {
        JsFuture::from(promise.ok()?).await.ok()?.dyn_into().ok()
    }

    /// None where the page may keep nothing: it then works for this visit only.
    async fn storage() -> Option<Cache> {
        wait(Ok(web_sys::window()?.caches().ok()?.open("search-model"))).await
    }

    fn path(name: &str) -> String {
        format!("mind/{name}")
    }

    async fn bytes(answer: &Response) -> Option<Vec<u8>> {
        Some(
            wait::<js_sys::ArrayBuffer>(answer.array_buffer())
                .await
                .map(|b| js_sys::Uint8Array::new(&b))?
                .to_vec(),
        )
    }

    async fn kept(storage: &Cache, name: &str) -> Option<Vec<u8>> {
        bytes(&wait(Ok(storage.match_with_str(&path(name)))).await?).await
    }

    async fn get(name: &str) -> Option<Response> {
        let answer: Response = wait(Ok(web_sys::window()?.fetch_with_str(&path(name)))).await?;
        answer.ok().then_some(answer)
    }

    async fn keep(storage: Option<&Cache>, name: &str, answer: &Response) -> Option<()> {
        let copy = answer.clone().ok()?;
        JsFuture::from(storage?.put_with_str(&path(name), &copy)).await.ok()?;
        Some(())
    }

    pub async fn size() -> Option<(usize, usize)> {
        sizes(std::str::from_utf8(&bytes(&get("size").await?).await?).ok()?)
    }

    /// The copy from an earlier visit, unless the page now has another model.
    pub async fn open(now: Option<(usize, usize)>) -> Option<Mind> {
        let storage = storage().await?;
        let size = sizes(std::str::from_utf8(&kept(&storage, "size").await?).ok()?)?;
        if now.is_some_and(|n| n != size) {
            return None;
        }
        let mut all = Vec::with_capacity(size.0);
        for i in 0..size.1 {
            all.extend(kept(&storage, &i.to_string()).await?);
        }
        Mind::unpack(&all)
    }

    pub async fn fetch(got: impl Fn(usize)) -> Option<Mind> {
        let storage = storage().await;
        let (size, parts) = size().await?;
        let mut all = Vec::with_capacity(size);
        let mut whole = true;
        for i in 0..parts {
            let name = i.to_string();
            let answer = get(&name).await?;
            whole &= keep(storage.as_ref(), &name, &answer).await.is_some();
            let part = bytes(&answer).await?;
            got(part.len());
            all.extend(part);
        }
        // Kept last, so that half a download does not count as one.
        if whole {
            keep(storage.as_ref(), "size", &get("size").await?).await;
        }
        Mind::unpack(&all)
    }
}

#[cfg(target_arch = "wasm32")]
fn look(send: Sender<News>, ctx: egui::Context) {
    wasm_bindgen_futures::spawn_local(async move {
        let size = browser::size().await;
        let news = match browser::open(size).await {
            Some(m) => News::Here(Box::new(m)),
            None => match size {
                Some((bytes, _)) => News::Offer(bytes),
                None => return,
            },
        };
        let _ = send.send(news);
        ctx.request_repaint();
    });
}

#[cfg(target_arch = "wasm32")]
fn fetch(send: Sender<News>, ctx: egui::Context) {
    wasm_bindgen_futures::spawn_local(async move {
        let tell = |news| {
            let _ = send.send(news);
            ctx.request_repaint();
        };
        let mind = browser::fetch(|n| tell(News::Got(n))).await;
        tell(mind.map_or(News::Failed, |m| News::Here(Box::new(m))));
    });
}
