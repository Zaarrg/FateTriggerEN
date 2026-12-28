// The game's paks, opened with the pak key found in the exe.
use super::{EXE, PAKS, keys};
use crate::formats::crypto::Key;
use crate::formats::pak::{self, Footer, Pak};
use crate::log;
use crate::patch::PAK_NAME;
use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub struct GameFiles {
    pub key: Key,
    /// Footer of a game pak, whose version and compression names written paks copy.
    pub footer: Footer,
    /// Pak files that could not be read, fully or in part (name and reason), e.g. unfinished
    /// downloads or other mods.
    pub skipped: Vec<String>,
    paks: Vec<Pak>,
}

impl GameFiles {
    /// Opens every pak except our override pak; unreadable ones are skipped and listed in `skipped`.
    /// `exe` is the content of the game exe.
    pub fn open(root: &Path, exe: &[u8]) -> Result<Self> {
        let folder = root.join(PAKS);
        let mut paths: Vec<_> = std::fs::read_dir(&folder)
            .with_context(|| format!("Cannot open {}", folder.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pak") && !p.ends_with(PAK_NAME))
            .collect();
        paths.sort();
        log::info(format!("Opening {} pak files in {}", paths.len(), folder.display()));
        let mut skipped = Vec::new();
        let mut skip = |path: &Path, error: anyhow::Error| {
            let text = format!("{} ({error:#})", path.file_name().unwrap_or_default().to_string_lossy());
            log::warn(format!("Unreadable pak: {text}, {}", describe(path)));
            skipped.push(text);
        };
        let mut footers = Vec::new();
        for path in paths {
            match File::open(&path).map_err(Into::into).and_then(|mut file| pak::read_footer(&mut file)) {
                Ok(footer) => {
                    log::info(format!("Pak {}: version {}, encrypted {}, index {} bytes at {}", path.file_name().unwrap_or_default().to_string_lossy(), footer.version, footer.encrypted_index, footer.index_size, footer.index_offset));
                    footers.push((path, footer));
                }
                Err(error) => skip(&path, error),
            }
        }
        // Another mod's pak may use its own key, so try until one matches a key in the exe.
        let found = footers.iter().filter(|(_, f)| f.encrypted_index).find_map(|(_, f)| Some((keys::find_pak_key(exe, &f.first_block).ok()?, f.clone())));
        log::info(format!("Pak key found: {}", found.is_some()));
        let mut paks = Vec::new();
        if let Some((key, _)) = &found {
            for (path, _) in &footers {
                match Pak::open(path, key) {
                    Ok(pak) => {
                        log::info(format!("Opened {}: {} files", pak.name, pak.entries.len()));
                        paks.push(pak);
                    }
                    Err(error) => skip(path, error),
                }
            }
        }
        let Some((key, footer)) = found else { bail!("Could not find the pak key in this game version.{}", unreadable(&skipped)) };
        Ok(Self { key, footer, skipped, paks })
    }

    pub fn read_exe(root: &Path) -> Result<Vec<u8>> {
        std::fs::read(root.join(EXE)).context("Cannot read the game exe")
    }

    /// Reads a file by game-relative path. Later paks win, like the game's mount order.
    pub fn read(&mut self, path: &str) -> Result<Vec<u8>> {
        for pak in self.paks.iter_mut().rev() {
            if let Some(i) = pak.entries.iter().position(|e| e.path == path) {
                let entry = pak.entries.swap_remove(i);
                let data = pak.read(&entry);
                pak.entries.push(entry);
                return data;
            }
        }
        bail!("{path} not found in the game paks.{}", unreadable(&self.skipped))
    }

    /// Calls `visit` with every file whose path passes `filter`. A file in several paks (hotfixes
    /// ship as `patch_*_p.pak`) is visited once, from the last pak that can read it. Unreadable
    /// files are left out and noted in `skipped`.
    pub fn for_each(&mut self, filter: impl Fn(&str) -> bool, mut visit: impl FnMut(&str, &[u8])) {
        let mut seen = HashSet::new();
        for pak in self.paks.iter_mut().rev() {
            let entries = std::mem::take(&mut pak.entries);
            let mut damaged = Vec::new();
            for entry in entries.iter().filter(|e| filter(&e.path)) {
                if seen.contains(&entry.path) {
                    continue;
                }
                match pak.read(entry) {
                    Ok(data) => {
                        seen.insert(entry.path.clone());
                        visit(&entry.path, &data);
                    }
                    Err(error) => damaged.push(format!("{}: {error:#}", entry.path)),
                }
            }
            if let Some(first) = damaged.first() {
                damaged.iter().for_each(|file| log::warn(format!("Unreadable file in {}: {file}", pak.name)));
                self.skipped.push(format!("{} ({} damaged files inside, first {first})", pak.name, damaged.len()));
            }
            pak.entries = entries;
        }
    }
}

/// Size and outer bytes of a file: all zeros at the end usually means an unfinished download.
fn describe(path: &Path) -> String {
    let read = || -> Result<String> {
        let mut file = File::open(path)?;
        let len = file.metadata()?.len();
        let (mut first, mut last) = (Vec::new(), Vec::new());
        file.by_ref().take(16).read_to_end(&mut first)?;
        file.seek(SeekFrom::Start(len.saturating_sub(221)))?;
        file.read_to_end(&mut last)?;
        Ok(format!("{len} bytes, starts {}, ends {}", hex::encode(first), hex::encode(last)))
    };
    read().unwrap_or_else(|error| format!("cannot be read: {error:#}"))
}

/// Sentence naming the skipped paks, or nothing if every pak was readable.
pub fn unreadable(skipped: &[String]) -> String {
    if skipped.is_empty() {
        return String::new();
    }
    format!(
        " Could not read all pak files, so some texts may be missing and the untranslated count may be inaccurate: {}. If these are game files (pakchunk* or patch_*), repair the game in WeGame and try again.",
        skipped.join(", ")
    )
}
