// Work the UI runs on a background thread. Every job returns an Outcome or an error message.
use crate::game::{self, files::{GameFiles, unreadable}, save};
use crate::log;
use crate::patch::{self, Analysis};
use crate::settings::{backups_dir, data_dir};
use crate::translation::files::{self, NEW, TextFile};
use crate::translation::resolve::Stats;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct GameInfo {
    pub version: String,
    pub text_language: Option<String>,
    pub voice_language: Option<String>,
    pub save_error: Option<String>,
    pub patch_installed: bool,
    pub latest_backup: Option<PathBuf>,
}

pub enum Outcome {
    Analysis(Arc<Analysis>, Stats),
    Message(String),
    /// Patch installed with this lobby FPS.
    Installed(String, u32),
}

pub fn load_info(root: &Path) -> GameInfo {
    let mut info = GameInfo {
        version: game::version(root),
        patch_installed: patch::is_installed(root),
        latest_backup: save::list_backups(&backups_dir()).into_iter().next(),
        ..Default::default()
    };
    match GameFiles::read_exe(root).and_then(|exe| save::Save::load(root, &exe)) {
        Ok(save) => {
            info.text_language = save.language(save::TEXT_FIELD).ok().map(Into::into);
            info.voice_language = save.language(save::VOICE_FIELD).ok().map(Into::into);
        }
        Err(error) => {
            log::warn(format!("Save file not read: {error:#}"));
            info.save_error = Some(format!("{error:#}"));
        }
    }
    log::info(format!("Game {}: text {:?}, voice {:?}, patch installed {}", info.version, info.text_language, info.voice_language, info.patch_installed));
    info
}

/// Translation files currently next to the exe.
fn texts() -> Result<(TextFile, TextFile)> {
    let (base, user) = (TextFile::load(&data_dir().join(files::BASE))?, TextFile::load(&data_dir().join(files::USER))?);
    log::info(format!("Translations: base.json revision {} with {} texts, user.json {} texts", base.revision, base.texts.len(), user.texts.len()));
    if base.texts.is_empty() {
        log::warn("base.json is missing or empty; it must be next to the exe");
    }
    Ok((base, user))
}

pub fn analyze(root: &Path) -> Result<Outcome> {
    let analysis = Analysis::read(root)?;
    let stats = stats(&analysis)?;
    Ok(Outcome::Analysis(Arc::new(analysis), stats))
}

/// Coverage of the scanned texts by the current translation files.
pub fn stats(analysis: &Analysis) -> Result<Stats> {
    let (base, user) = texts()?;
    Ok(analysis.plan(&base, &user).stats)
}

/// Builds and installs the patch, then switches the save's text language to English.
pub fn install(root: &Path, analysis: &Analysis, lobby_fps: u32) -> Result<Outcome> {
    let (base, user) = texts()?;
    let plan = analysis.plan(&base, &user);
    patch::install(root, &analysis.build(&plan, lobby_fps)?)?;
    let language = match set_language(root, save::TEXT_FIELD, "en-US") {
        Ok(_) => String::new(),
        Err(error) => {
            log::warn(format!("Text language not changed: {error:#}"));
            format!(" Text language not changed: {error:#}")
        }
    };
    let fps = if lobby_fps > 0 { format!(", lobby FPS {lobby_fps}") } else { String::new() };
    let message = format!("Patch installed: {} texts added{fps}. {} still untranslated.{language}{}", plan.entries.len(), plan.missing.len(), unreadable(&analysis.skipped));
    Ok(Outcome::Installed(message, lobby_fps))
}

pub fn remove(root: &Path) -> Result<Outcome> {
    patch::remove(root)?;
    Ok(Outcome::Message("Patch removed. The game uses its original files again.".into()))
}

/// Sets the text or voice language (`field`) in the save, keeping a backup.
pub fn set_language(root: &Path, field: &str, language: &str) -> Result<String> {
    let kind = if field == save::VOICE_FIELD { "Voice" } else { "Text" };
    let save = save::Save::load(root, &GameFiles::read_exe(root)?)?;
    if save.language(field)? == language {
        return Ok(format!("{kind} language is already {language}."));
    }
    let encoded = save.with_language(field, language)?;
    let backup = save::replace(&save.path, encoded.as_bytes(), &backups_dir(), &game::version(root), |c| save.is_unchanged(c))?;
    log::info(format!("{kind} language changed to {language}, backup {}", backup.display()));
    Ok(format!("{kind} language set to {language}. Start the game to use it."))
}

pub fn restore_backup(root: &Path, backup: &Path) -> Result<Outcome> {
    let bytes = std::fs::read(backup)?;
    crate::formats::crypto::from_hex(String::from_utf8_lossy(&bytes).trim()).context("Backup is not a save file")?;
    save::replace(&root.join(game::SAVE), &bytes, &backups_dir(), &game::version(root), |_| true)?;
    Ok(Outcome::Message(format!("Restored {}.", backup.file_name().unwrap_or_default().to_string_lossy())))
}

/// Writes every text no translation file covers to new.json, with empty values to fill in.
pub fn export_new(analysis: &Analysis) -> Result<Outcome> {
    let (base, user) = texts()?;
    let plan = analysis.plan(&base, &user);
    let file = TextFile { revision: 0, game_version: String::new(), texts: plan.missing.iter().map(|t| (t.clone(), String::new())).collect() };
    file.save(&data_dir().join(NEW))?;
    Ok(Outcome::Message(format!("Wrote {} untranslated texts to {}.{}", file.texts.len(), data_dir().join(NEW).display(), unreadable(&analysis.skipped))))
}

pub fn merge_new() -> Result<Outcome> {
    let moved = files::merge_new(&data_dir())?;
    Ok(Outcome::Message(format!("Moved {moved} filled texts from new.json to user.json. Install the patch again to use them.")))
}

pub fn update(url: &str) -> Result<Outcome> {
    log::info(format!("Downloading {url}"));
    Ok(Outcome::Message(files::update_base(&data_dir(), url)?))
}
