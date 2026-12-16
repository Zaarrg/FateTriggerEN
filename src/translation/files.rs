// Translation files, all next to the exe (portable):
// - base.json: shipped translations, optionally updated from the update URL
// - user.json: the user's own translations, never written by the app except by "merge"
// - new.json:  texts the game has but no file translates yet, with empty values to fill in
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const BASE: &str = "base.json";
pub const USER: &str = "user.json";
pub const NEW: &str = "new.json";

#[derive(Serialize, Deserialize, Default)]
pub struct TextFile {
    /// Increases with every published base.json; used to decide whether a download is newer.
    #[serde(default)]
    pub revision: u64,
    /// Game version the file was made for (information only).
    #[serde(default)]
    pub game_version: String,
    /// Chinese source text -> English.
    #[serde(default)]
    pub texts: BTreeMap<String, String>,
}

impl TextFile {
    /// Loads a file, or an empty one if it does not exist.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.is_file() {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(path)?;
        serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| format!("{} is not valid", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, serde_json::to_string_pretty(self)?)?;
        std::fs::rename(&temporary, path)?;
        Ok(())
    }

    /// Entries with a non-empty translation.
    pub fn filled(&self) -> impl Iterator<Item = (&String, &String)> {
        self.texts.iter().filter(|(_, en)| !en.trim().is_empty())
    }
}

/// Moves every filled entry of new.json into user.json. Returns how many were moved.
pub fn merge_new(dir: &Path) -> Result<usize> {
    let mut new = TextFile::load(&dir.join(NEW))?;
    let mut user = TextFile::load(&dir.join(USER))?;
    let filled: Vec<_> = new.filled().map(|(zh, en)| (zh.clone(), en.clone())).collect();
    for (zh, en) in &filled {
        user.texts.insert(zh.clone(), en.clone());
        new.texts.remove(zh);
    }
    if !filled.is_empty() {
        user.save(&dir.join(USER))?;
        new.save(&dir.join(NEW))?;
    }
    Ok(filled.len())
}

/// Downloads base.json from `url` and replaces the local one if its revision is newer.
pub fn update_base(dir: &Path, url: &str) -> Result<String> {
    ensure!(!url.trim().is_empty(), "No translation update URL set.");
    let body = ureq::get(url.trim()).call()?.body_mut().read_to_string()?;
    let remote: TextFile = serde_json::from_str(&body).context("Downloaded file is not a valid base.json")?;
    let local = TextFile::load(&dir.join(BASE))?;
    if remote.revision <= local.revision {
        return Ok(format!("Translations are up to date (revision {}).", local.revision));
    }
    remote.save(&dir.join(BASE))?;
    Ok(format!("Downloaded translations revision {} ({} texts).", remote.revision, remote.texts.len()))
}
