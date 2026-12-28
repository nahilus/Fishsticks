//! Offering a newer version of the desktop app. Nothing is downloaded, and the
//! app never closes, unless the person says so. See docs/app/updates.md.

use crate::app::Fishsticks;
use crate::icons::{self, Icon};
use crate::lab::LABS;
use crate::{panels, theme};
use eframe::egui::{self, Align2, RichText, Ui};
use fs_scene::command::write_script;
use fs_update::{Failure, Source, Update, Version};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

const HOME: &str = "https://github.com/nahilus/Fishsticks/releases";
const KEY: &str = include_str!("../../update/key.pub");

/// What to start once this window has closed and everything is stored.
static NEXT: Mutex<Option<(PathBuf, Vec<String>)>> = Mutex::new(None);

enum News {
    Offer(Update),
    Got(u64),
    Done(Result<(), Failure>),
}

#[derive(Default)]
enum State {
    #[default]
    Quiet,
    Offered(Update),
    /// Bytes so far.
    Coming(Update, u64),
    /// It is in place, and runs the next time the app is opened.
    Ready(Version),
    Failed(Update, Failure),
}

pub struct Updates {
    state: State,
    app: Option<PathBuf>,
    send: Sender<News>,
    receive: Receiver<News>,
}

impl Default for Updates {
    fn default() -> Self {
        let (send, receive) = channel();
        Self { state: State::Quiet, app: None, send, receive }
    }
}

/// `FISHSTICKS_UPDATES` names another place, for trying it out. What lies there
/// has to be signed all the same.
fn source() -> Source {
    Source { home: std::env::var("FISHSTICKS_UPDATES").unwrap_or(HOME.into()), key: KEY.into() }
}

fn now() -> Version {
    Version::read(env!("CARGO_PKG_VERSION")).expect("three numbers in Cargo.toml")
}

impl Updates {
    /// Look once, when the app opens. Only a program that was built for a release
    /// does: one from `cargo run` should not be replaced.
    pub fn look(&mut self, ctx: &egui::Context) {
        if option_env!("FISHSTICKS_RELEASE").is_none() {
            return;
        }
        let Some(app) = fs_update::this_app() else { return };
        self.app = Some(app.clone());
        let (send, ctx) = (self.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            // Before an offer, because an update makes the same folder again.
            fs_update::tidy(&app);
            if let Some(update) = source().newer_than(now()) {
                let _ = send.send(News::Offer(update));
                ctx.request_repaint();
            }
        });
    }

    fn listen(&mut self) {
        for news in self.receive.try_iter() {
            self.state = match (news, std::mem::take(&mut self.state)) {
                (News::Offer(update), _) => State::Offered(update),
                (News::Got(n), State::Coming(update, so_far)) => State::Coming(update, so_far + n),
                (News::Done(Ok(())), State::Coming(update, _)) => State::Ready(update.version),
                (News::Done(Err(why)), State::Coming(update, _)) => State::Failed(update, why),
                (_, state) => state,
            };
        }
    }

    fn install(&mut self, update: Update, ctx: &egui::Context) {
        let Some(app) = self.app.clone() else { return };
        self.state = State::Coming(update.clone(), 0);
        let (send, ctx) = (self.send.clone(), ctx.clone());
        std::thread::spawn(move || {
            let tell = |news| {
                let _ = send.send(news);
                ctx.request_repaint();
            };
            let done = source().install(&update, &app, |n| tell(News::Got(n)));
            tell(News::Done(done));
        });
    }
}

/// Start the new app, if the person asked for it. Called after the window has
/// closed, so that what was learnt is stored before the new one reads it.
pub fn start_next() {
    let next = NEXT.lock().ok().and_then(|mut n| n.take());
    if let Some((app, words)) = next {
        let _ = fs_update::start(&app, &words);
    }
}

/// A small card at the top, out of the way of the scene.
pub fn show(app: &mut Fishsticks, ctx: &egui::Context, canvas: egui::Rect) {
    app.updates.listen();
    if matches!(app.updates.state, State::Quiet) {
        return;
    }
    let wide = (canvas.width() - 40.0).min(300.0);
    // Between the corners, which hold buttons, or below them in a narrow window.
    let (left, right) = (canvas.left() + 345.0, canvas.right() - 75.0);
    let at = if right - left > wide + 24.0 {
        egui::pos2(f32::midpoint(left, right), canvas.top() + 10.0)
    } else {
        canvas.center_top() + egui::vec2(0.0, 170.0)
    };
    egui::Area::new(egui::Id::unique("update")).pivot(Align2::CENTER_TOP).fixed_pos(at).show(ctx, |ui| {
        panels::card().show(ui, |ui| {
            ui.set_width(wide);
            card(app, ui);
        });
    });
}

fn card(app: &mut Fishsticks, ui: &mut Ui) {
    let title = match &app.updates.state {
        State::Offered(_) => "Update available",
        State::Coming(..) => "Updating",
        State::Ready(_) => "Update ready",
        State::Failed(..) => "The update did not work",
        State::Quiet => return,
    };
    let coming = matches!(app.updates.state, State::Coming(..));
    let mut close = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            close = !coming && icons::button(ui, Icon::Close, "Not now").clicked();
        });
    });
    if close {
        app.updates.state = State::Quiet;
        return;
    }
    let small = |ui: &mut Ui, text: &str| {
        ui.add(egui::Label::new(RichText::new(text).small().color(theme::SOFT_INK)).wrap());
    };
    let yes = |ui: &mut Ui, text: &str| {
        ui.add(egui::Button::new(RichText::new(text).strong()).fill(theme::PICKED)).clicked()
    };
    let (mut install, mut leave) = (None, false);
    match &app.updates.state {
        State::Offered(update) => {
            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| ui.label(&update.news));
            small(ui, &format!("Version {}. You have {}.", update.version, now()));
            if yes(ui, &format!("Update, {} MB", mega(update.size))) {
                install = Some(update.clone());
            }
        }
        State::Coming(update, so_far) => {
            let part = *so_far as f32 / update.size.max(1) as f32;
            let text = format!("{} of {} MB", mega(*so_far), mega(update.size));
            ui.add(egui::ProgressBar::new(part).text(text));
            small(ui, "You can keep going.");
        }
        State::Ready(version) => {
            small(ui, &format!("Version {version} opens the next time you start Fishsticks."));
            leave = yes(ui, "Restart now");
            if app.lesson.is_some() {
                small(ui, "Restarting ends this lesson.");
            } else if app.lab.is_some() {
                small(ui, "Restarting starts this scene over.");
            } else {
                small(ui, "Restarting keeps this scene.");
            }
        }
        State::Failed(update, why) => {
            let moved = app.updates.app.as_deref().is_some_and(fs_update::must_be_moved);
            small(
                ui,
                match why {
                    Failure::Network => "The download stopped. Check the connection.",
                    Failure::Damaged => "The download was damaged, so it was not used.",
                    Failure::Folder if moved => {
                        "Move Fishsticks to your Applications folder, open it there and update again."
                    }
                    Failure::Folder => {
                        "Fishsticks may not change the folder it is in. You can download it instead."
                    }
                },
            );
            ui.horizontal(|ui| {
                if *why != Failure::Folder && yes(ui, "Try again") {
                    install = Some(update.clone());
                }
                ui.hyperlink_to("Download page", format!("{HOME}/tag/v{}", update.version));
            });
        }
        State::Quiet => {}
    }
    if let Some(update) = install {
        app.updates.install(update, ui.ctx());
    }
    if leave {
        match open_now(app) {
            Ok(word) => {
                if let (Some(place), Ok(mut next)) = (app.updates.app.clone(), NEXT.lock()) {
                    *next = Some((place, vec![word]));
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            // Rather than lose the scene.
            Err(why) => app.notice = Some(format!("Fishsticks did not restart. {why}")),
        }
    }
}

/// What to say on the command line to open the same scene again.
fn open_now(app: &Fishsticks) -> Result<String, String> {
    if let Some(bench) = &app.lab {
        return Ok(LABS.iter().find(|l| l.title == bench.title).map_or("", |l| l.id).into());
    }
    let file = std::env::temp_dir().join("fishsticks-restart.fish");
    std::fs::write(&file, write_script(&app.scene_now())?).map_err(|e| e.to_string())?;
    Ok(file.to_string_lossy().into_owned())
}

fn mega(bytes: u64) -> u64 {
    bytes.div_ceil(1_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restart_opens_the_same_scene() {
        let mut app = Fishsticks::start(Some("rainbow"));
        assert_eq!(open_now(&app).as_deref(), Ok("rainbow"));
        app = Fishsticks::start(Some("pendulum"));
        app.session.restyle(|s| s.title = "Mine".into());
        let again = Fishsticks::start(Some(&open_now(&app).unwrap()));
        assert_eq!((again.session.scene().title.as_str(), &again.notice), ("Mine", &None));
        assert_eq!(again.session.world().body_ids().count(), app.session.world().body_ids().count());
    }
}
