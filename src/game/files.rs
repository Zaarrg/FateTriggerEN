// The game's paks, opened with the pak key found in the exe.
use super::{EXE, PAKS, keys};
use crate::formats::crypto::Key;
use crate::formats::pak::{self, Footer, Pak};
use crate::patch::PAK_NAME;
use anyhow::{Context, Result};
use std::fs::File;
use std::path::Path;

pub struct GameFiles {
    pub key: Key,
    paks: Vec<Pak>,
}

impl GameFiles {
    /// Opens every base pak (not our override pak). `exe` is the content of the game exe.
    pub fn open(root: &Path, exe: &[u8]) -> Result<Self> {
        let mut paths: Vec<_> = std::fs::read_dir(root.join(PAKS))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pak") && !p.ends_with(PAK_NAME))
            .collect();
        paths.sort();
        let first = paths.first().context("No pak files found")?;
        let key = keys::find_pak_key(exe, &pak::read_footer(&mut File::open(first)?)?.first_block)?;
        let paks = paths.iter().map(|p| Pak::open(p, &key)).collect::<Result<_>>()?;
        Ok(Self { key, paks })
    }

    pub fn read_exe(root: &Path) -> Result<Vec<u8>> {
        std::fs::read(root.join(EXE)).context("Cannot read the game exe")
    }

    /// Footer of the first pak, whose version and compression names written paks copy.
    pub fn footer(&self) -> &Footer {
        &self.paks[0].footer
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
        anyhow::bail!("{path} not found in the game paks")
    }

    /// Calls `visit` with every file whose path passes `filter`.
    pub fn for_each(&mut self, filter: impl Fn(&str) -> bool, mut visit: impl FnMut(&str, &[u8])) -> Result<()> {
        for pak in &mut self.paks {
            let entries = std::mem::take(&mut pak.entries);
            for entry in entries.iter().filter(|e| filter(&e.path)) {
                visit(&entry.path, &pak.read(entry)?);
            }
            pak.entries = entries;
        }
        Ok(())
    }
}
