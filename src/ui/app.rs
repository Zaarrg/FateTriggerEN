// App state and actions. Slow work runs through `run`, which moves it off the UI thread.
use super::jobs::{self, GameInfo, Outcome};
use crate::game::{self, files::unreadable};
use crate::log;
use crate::patch::Analysis;
use crate::settings::Settings;
use crate::translation::resolve::Stats;
use anyhow::Result;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use std::path::PathBuf;
use std::sync::Arc;

pub struct FateApp {
    pub settings: Settings,
    pub info: Option<GameInfo>,
    pub analysis: Option<Arc<Analysis>>,
    pub stats: Option<Stats>,
    pub busy: Option<&'static str>,
    /// A quiet refresh is running; buttons stay enabled.
    pub refreshing: bool,
    pub status: Option<(bool, String)>,
    pub game_running: bool,
    /// Version of the latest GitHub release, once the background check has answered.
    pub latest_release: Option<String>,
    pub fps_input: Entity<InputState>,
    pub url_input: Entity<InputState>,
}

impl FateApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut settings = Settings::load();
        if !settings.game_root.as_deref().is_some_and(game::is_game_root) {
            settings.game_root = game::detect();
        }
        let fps = settings.lobby_fps.to_string();
        let url = settings.update_url.clone();
        let mut app = Self {
            settings,
            info: None,
            analysis: None,
            stats: None,
            busy: None,
            refreshing: false,
            status: None,
            game_running: game::is_running(),
            latest_release: None,
            fps_input: cx.new(|cx| InputState::new(window, cx).default_value(fps)),
            url_input: cx.new(|cx| InputState::new(window, cx).default_value(url)),
        };
        // Re-render on every keystroke so the FPS hint follows the field.
        cx.subscribe(&app.fps_input, |_, _, _: &InputEvent, cx| cx.notify()).detach();
        app.refresh(cx);
        app.check_release(cx);
        app
    }

    /// Asks GitHub for the latest release in the background; failures (offline) are ignored.
    fn check_release(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let latest = cx.background_executor().spawn(async { crate::release::latest() }).await;
            log::info(match &latest {
                Ok(version) => format!("Latest release: v{version}"),
                Err(error) => format!("Release check failed: {error:#}"),
            });
            if let Ok(version) = latest {
                this.update(cx, |app, cx| {
                    app.latest_release = Some(version);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// The lobby FPS typed in the field, if it is a valid value.
    pub fn typed_fps(&self, cx: &App) -> Option<u32> {
        self.fps_input.read(cx).value().trim().parse::<u32>().ok().filter(|f| *f == 0 || (30..=1000).contains(f))
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.settings.game_root.clone()
    }

    /// Runs `job` in the background; `Busy` disables the buttons until it finishes.
    fn run(&mut self, label: &'static str, cx: &mut Context<Self>, job: impl FnOnce() -> Result<Outcome> + Send + 'static) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(label);
        self.status = None;
        log::info(format!("{label}: started, game running {}", game::is_running()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_executor().spawn(async move { job() }).await;
            this.update(cx, |app, cx| {
                app.busy = None;
                log::info(format!("{label}: ended"));
                app.finish(result, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn finish(&mut self, result: Result<Outcome>, cx: &mut Context<Self>) {
        match result {
            Ok(Outcome::Analysis(analysis, stats)) => {
                if !analysis.skipped.is_empty() {
                    self.fail(unreadable(&analysis.skipped).trim_start().to_string());
                }
                self.analysis = Some(analysis);
                self.stats = Some(stats);
            }
            Ok(Outcome::Installed(message, fps)) => {
                self.settings.installed_fps = Some(fps);
                if let Err(error) = self.settings.save() {
                    log::warn(format!("Could not save settings: {error:#}"));
                }
                self.finish(Ok(Outcome::Message(message)), cx);
            }
            Ok(Outcome::Message(message)) => {
                log::info(&message);
                self.status = Some((true, message));
                if let Some(analysis) = &self.analysis {
                    self.stats = jobs::stats(analysis).ok();
                }
                self.refresh(cx);
            }
            Err(error) => self.fail(format!("{error:#}")),
        }
    }

    /// Shows an error in the status bar and logs it.
    fn fail(&mut self, message: String) {
        log::error(&message);
        self.status = Some((false, message));
    }

    /// Re-reads the game state in the background without blocking the buttons.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.game_running = game::is_running();
        let Some(root) = self.root() else { return };
        if self.refreshing {
            return;
        }
        self.refreshing = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let info = cx.background_executor().spawn(async move { jobs::load_info(&root) }).await;
            this.update(cx, |app, cx| {
                app.refreshing = false;
                app.info = Some(info);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn browse(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = rfd::FileDialog::new().set_title("Select the Fate Trigger folder (contains S1Game)").pick_folder() else { return };
        if !game::is_game_root(&dir) {
            self.fail(format!("{} does not contain S1Game\\Binaries\\Win64\\S1Game-Win64-Shipping.exe.", dir.display()));
            return;
        }
        self.settings.game_root = Some(dir);
        self.analysis = None;
        self.stats = None;
        self.save_settings(cx);
        self.refresh(cx);
    }

    /// Stores the input fields in settings.json. Returns the lobby FPS, or None if it is not a number.
    pub fn save_settings(&mut self, cx: &mut Context<Self>) -> Option<u32> {
        let fps = self.typed_fps(cx);
        if fps.is_none() {
            self.status = Some((false, "Lobby FPS must be 0 (game default) or a number from 30 to 1000.".into()));
        }
        self.settings.lobby_fps = fps.unwrap_or(self.settings.lobby_fps);
        self.settings.update_url = self.url_input.read(cx).value().trim().to_string();
        if let Err(error) = self.settings.save() {
            self.fail(format!("Could not save settings: {error:#}"));
        }
        fps
    }

    pub fn scan(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        self.run("Scanning game files", cx, move || jobs::analyze(&root));
    }

    pub fn install(&mut self, cx: &mut Context<Self>) {
        let (Some(root), Some(fps)) = (self.root(), self.save_settings(cx)) else { return };
        let analysis = self.analysis.clone();
        self.run("Installing patch", cx, move || {
            let analysis = match analysis {
                Some(analysis) => analysis,
                None => Arc::new(Analysis::read(&root)?),
            };
            jobs::install(&root, &analysis, fps)
        });
    }

    pub fn remove(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        self.run("Removing patch", cx, move || jobs::remove(&root));
    }

    pub fn set_language(&mut self, field: &'static str, language: &'static str, cx: &mut Context<Self>) {
        let Some(root) = self.root() else { return };
        self.run("Changing language", cx, move || jobs::set_language(&root, field, language).map(Outcome::Message));
    }

    pub fn restore_latest(&mut self, cx: &mut Context<Self>) {
        let (Some(root), Some(backup)) = (self.root(), self.info.as_ref().and_then(|i| i.latest_backup.clone())) else { return };
        self.run("Restoring backup", cx, move || jobs::restore_backup(&root, &backup));
    }

    pub fn export_new(&mut self, cx: &mut Context<Self>) {
        let Some(analysis) = self.analysis.clone() else { return };
        self.run("Writing new.json", cx, move || jobs::export_new(&analysis));
    }

    pub fn merge_new(&mut self, cx: &mut Context<Self>) {
        self.run("Merging new.json", cx, jobs::merge_new);
    }

    pub fn update(&mut self, cx: &mut Context<Self>) {
        self.save_settings(cx);
        let url = match self.settings.update_url.trim() {
            "" => crate::settings::DEFAULT_UPDATE_URL.to_string(),
            url => url.to_string(),
        };
        self.run("Checking for translation update", cx, move || jobs::update(&url));
    }
}
