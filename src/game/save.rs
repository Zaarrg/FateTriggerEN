// Reading and editing S1Game\Saved\localstorage.json. Only the language value is changed;
// every other byte of the JSON stays as the game wrote it.
use crate::formats::crypto::{self, Key};
use crate::game::{self, keys};
use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TEXT_FIELD: &str = "PDCCCurTxtLanguage";
pub const VOICE_FIELD: &str = "PDCCCurAudioCulture";

pub struct Save {
    pub path: PathBuf,
    key: Key,
    original: String,
    plain: String,
}

impl Save {
    /// `exe` is the content of the game exe, searched for the save key.
    pub fn load(root: &Path, exe: &[u8]) -> Result<Self> {
        let path = root.join(game::SAVE);
        ensure!(path.is_file(), "No settings file yet. Launch the game through WeGame once, reach the menu, close it, then refresh.");
        let original = std::fs::read_to_string(&path)?.trim().to_string();
        let ciphertext = crypto::from_hex(&original)?;
        let key = keys::find_save_key(exe, &ciphertext)?;
        let plain = crypto::decode(&ciphertext, &key)?;
        ensure!(crypto::encode(&plain, &key) == original, "Round-trip check failed. Use an updated tool.");
        Ok(Self { path, key, original, plain })
    }

    pub fn language(&self, field: &str) -> Result<&str> {
        Ok(&self.plain[value_span(&self.plain, field)?])
    }

    /// Returns the new encrypted save text with `field` set to `language`, fully verified.
    pub fn with_language(&self, field: &str, language: &str) -> Result<String> {
        ensure!(!language.contains(['"', '\\']), "Invalid language code.");
        let span = value_span(&self.plain, field)?;
        let updated = format!("{}{language}{}", &self.plain[..span.start], &self.plain[span.end..]);
        let mut expected: Value = serde_json::from_str(&self.plain)?;
        expected[field]["Value"] = Value::from(language);
        ensure!(serde_json::from_str::<Value>(&updated)? == expected, "Unexpected settings change. Nothing written.");
        let encoded = crypto::encode(&updated, &self.key);
        ensure!(crypto::decode(&crypto::from_hex(&encoded)?, &self.key)? == updated, "New save verification failed.");
        Ok(encoded)
    }

    pub fn is_unchanged(&self, current: &[u8]) -> bool {
        String::from_utf8_lossy(current).trim() == self.original
    }
}

/// Backs up the save at `path`, then atomically replaces it with `bytes`.
/// `check` must accept the current file content, so edits never overwrite a newer save.
pub fn replace(path: &Path, bytes: &[u8], backups: &Path, version: &str, check: impl Fn(&[u8]) -> bool) -> Result<PathBuf> {
    ensure!(!game::is_running(), "Close Fate Trigger first.");
    let current = std::fs::read(path).unwrap_or_default();
    ensure!(check(&current), "The save changed since it was loaded. Refresh and try again.");
    std::fs::create_dir_all(backups)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let backup = backups.join(format!("localstorage_{stamp}_{version}.json"));
    std::fs::write(&backup, &current)?;
    ensure!(std::fs::read(&backup)? == current, "Backup verification failed. Nothing changed.");
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path).context("Could not replace the save file")?;
    if std::fs::read(path)? != bytes {
        std::fs::write(path, &current)?;
        bail!("Readback mismatch. Original settings restored.");
    }
    Ok(backup)
}

/// Byte range of the string in `"<field>":{"Value":"<here>"`, which must occur exactly once.
fn value_span(plain: &str, field: &str) -> Result<Range<usize>> {
    let prefix = format!("\"{field}\":{{\"Value\":\"");
    let mut found = plain.match_indices(&prefix);
    let (Some((index, _)), None) = (found.next(), found.next()) else {
        bail!("Language setting {field} not found in the expected place.");
    };
    let start = index + prefix.len();
    let end = start + plain[start..].find(['"', '\\']).context("Unterminated language value")?;
    ensure!(plain.as_bytes()[end] == b'"', "Unexpected language value.");
    Ok(start..end)
}

/// Backups in `dir`, newest first.
pub fn list_backups(dir: &Path) -> Vec<PathBuf> {
    let mut backups: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("localstorage_"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    backups.sort_by(|a, b| b.0.cmp(&a.0));
    backups.into_iter().map(|(_, path)| path).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Set FT_GAME to an install folder to run the whole edit on a temporary copy of its save (skipped while the game runs).
    #[test]
    fn edit_language_on_install_copy() {
        let Ok(root) = std::env::var("FT_GAME") else { return };
        if game::is_running() {
            return;
        }
        let exe = std::fs::read(Path::new(&root).join(game::EXE)).unwrap();
        let save = Save::load(Path::new(&root), &exe).unwrap();
        let dir = std::env::temp_dir().join("fate-trigger-en-test");
        let copy = dir.join("localstorage.json");
        std::fs::create_dir_all(&dir).unwrap();
        for (field, language) in [(TEXT_FIELD, "en-US"), (VOICE_FIELD, "en")] {
            let encoded = save.with_language(field, language).unwrap();
            std::fs::copy(&save.path, &copy).unwrap();
            replace(&copy, encoded.as_bytes(), &dir.join("backups"), "test", |c| save.is_unchanged(c)).unwrap();
            let plain = crypto::decode(&crypto::from_hex(&std::fs::read_to_string(&copy).unwrap()).unwrap(), &save.key).unwrap();
            let span = value_span(&save.plain, field).unwrap();
            assert_eq!(plain, format!("{}{language}{}", &save.plain[..span.start], &save.plain[span.end..]));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
