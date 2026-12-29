// The translation override pak:
// - en-US Game.locres with the missing entries added, also as `en` for other English Windows locales
// - zh-Hans Game.locres with English in place of Chinese, for text resolved through the native culture
// - WindowsEngine.ini starting the game in en-US (the game only switches after login, and text read
//   before that stays in the startup language), plus the lobby frame-rate CVar when set
// - the international language tables in place of the CN ones, which only allow Chinese voices and
//   make the game reset any other voice language in the save
use crate::formats::locres::LocRes;
use crate::formats::{crypto::Key, pak, uasset};
use crate::game::{self, files::GameFiles};
use crate::log;
use crate::translation::files::TextFile;
use crate::translation::resolve::{self, Plan};
use crate::translation::scan::{self, Texts};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const PAK_NAME: &str = "FateTriggerEN-Windows_P.pak";
const EN_LOCRES: &str = "S1Game/Content/Localization/Game/en-US/Game.locres";
const EN_FALLBACK_LOCRES: &str = "S1Game/Content/Localization/Game/en/Game.locres";
const ZH_LOCRES: &str = "S1Game/Content/Localization/Game/zh-Hans/Game.locres";
const ENGINE_INI: &str = "S1Game/Config/Windows/WindowsEngine.ini";
const FPS_CVAR: &str = "r.UserSettings.Lobby.MaxFPS";
/// Which voice languages exist, and which one belongs to each text language.
const VOICE_TABLES: [&str; 2] = ["DT_IllnAudioCultureSupportCfg", "DT_IllnLanguageSupportCfg"];
const TABLES: &str = "S1Game/Content/DataTable";
const CN_TABLES: &str = "S1Game/Content/L10N/Locale_Cn/DataTable";

/// Everything read from the game that a patch needs. Building a patch from it is fast.
pub struct Analysis {
    found: Texts,
    zh: Texts,
    en: Texts,
    en_locres: Vec<u8>,
    zh_locres: Vec<u8>,
    engine_ini: Vec<u8>,
    voice_tables: BTreeMap<String, Vec<u8>>,
    key: Key,
    footer: pak::Footer,
    /// Pak files that could not be read, see `GameFiles::skipped`.
    pub skipped: Vec<String>,
}

impl Analysis {
    /// Reads the keys, the locres files and scans all DataTables and widgets (slow: tens of seconds).
    pub fn read(root: &Path) -> Result<Self> {
        let exe = GameFiles::read_exe(root)?;
        log::info(format!("Read game exe, {} bytes, game version {}", exe.len(), game::version(root)));
        let mut files = GameFiles::open(root, &exe)?;
        let en_locres = files.read(EN_LOCRES)?;
        let zh_locres = files.read(ZH_LOCRES)?;
        let zh = LocRes::read(&zh_locres)?.texts();
        let en = LocRes::read(&en_locres)?.texts();
        log::info(format!("Game text tables: {} English, {} Chinese entries", en.len(), zh.len()));
        let engine_ini = files.read(ENGINE_INI)?;
        let voice_tables = voice_tables(&mut files).unwrap_or_else(|error| {
            log::warn(format!("Voice languages not unlocked: {error:#}"));
            BTreeMap::new()
        });
        let found = scan::scan(&mut files);
        log::info(format!("Scanned game files: {} Chinese texts", found.len()));
        Ok(Self { found, zh, en, en_locres, zh_locres, engine_ini, voice_tables, key: files.key, footer: files.footer, skipped: files.skipped })
    }

    #[cfg(test)]
    pub fn found(&self) -> &Texts {
        &self.found
    }

    pub fn plan(&self, base: &TextFile, user: &TextFile) -> Plan {
        resolve::resolve(&self.found, &self.zh, &self.en, base, user)
    }

    /// Builds the override pak. `lobby_fps` 0 leaves the game's frame-rate setting alone.
    pub fn build(&self, plan: &Plan, lobby_fps: u32) -> Result<Vec<u8>> {
        let mut en = LocRes::read(&self.en_locres)?;
        let mut zh = LocRes::read(&self.zh_locres)?;
        for (key, english) in self.en.iter().filter(|(key, _)| self.zh.contains_key(*key)) {
            zh.set(&key.0, &key.1, &self.zh[key], english);
        }
        for (ns, key, source, english) in &plan.entries {
            en.set(ns, key, source, english);
            zh.set(ns, key, source, english);
        }
        let en = en.write();
        let mut ini = with_line(&self.engine_ini, "Internationalization", "Culture=en-US");
        ini = with_line(&ini, "Internationalization", "Language=en-US");
        if lobby_fps > 0 {
            ini = with_line(&ini, "ConsoleVariables", &format!("{FPS_CVAR}={lobby_fps}"));
        }
        let mut files = BTreeMap::from([
            (EN_LOCRES.to_string(), en.clone()),
            (EN_FALLBACK_LOCRES.to_string(), en),
            (ZH_LOCRES.to_string(), zh.write()),
            (ENGINE_INI.to_string(), ini),
        ]);
        files.extend(self.voice_tables.clone());
        Ok(pak::write(&files, &self.key, &self.footer))
    }
}

/// The game's international voice tables, moved to where the CN client reads its own.
pub fn voice_tables(files: &mut GameFiles) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut moved = BTreeMap::new();
    for table in VOICE_TABLES {
        let (header, data) = (files.read(&format!("{TABLES}/{table}.uasset"))?, files.read(&format!("{TABLES}/{table}.uexp"))?);
        let cn = files.read(&format!("{CN_TABLES}/{table}.uasset"))?;
        moved.insert(format!("{CN_TABLES}/{table}.uasset"), uasset::move_to(&header, data.len(), &cn).with_context(|| table.to_string())?);
        moved.insert(format!("{CN_TABLES}/{table}.uexp"), data);
    }
    Ok(moved)
}

pub fn pak_path(root: &Path) -> PathBuf {
    root.join(game::PAKS).join(PAK_NAME)
}

pub fn is_installed(root: &Path) -> bool {
    pak_path(root).is_file()
}

pub fn install(root: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(!game::is_running(), "Close Fate Trigger first.");
    let path = pak_path(root);
    let temporary = path.with_extension("tmp");
    log::info(format!("Writing patch, {} bytes, to {}", bytes.len(), path.display()));
    std::fs::write(&temporary, bytes).with_context(|| format!("Could not write {}", temporary.display()))?;
    std::fs::rename(&temporary, &path).context("Could not place the patch in the Paks folder")?;
    ensure!(std::fs::read(&path)? == bytes, "Patch readback mismatch.");
    Ok(())
}

pub fn remove(root: &Path) -> Result<()> {
    ensure!(!game::is_running(), "Close Fate Trigger first.");
    let path = pak_path(root);
    if path.is_file() {
        std::fs::remove_file(&path).with_context(|| format!("Could not delete {}", path.display()))?;
    }
    Ok(())
}

/// Puts `line` (`Name=Value`) first in `[section]`, replacing a value of the same name and
/// creating the section if needed.
fn with_line(ini: &[u8], section: &str, line: &str) -> Vec<u8> {
    let text = String::from_utf8_lossy(ini);
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let name = line.split('=').next().unwrap_or(line);
    let mut lines: Vec<&str> = text.split(newline).filter(|l| !l.starts_with(&format!("{name}="))).collect();
    let header = format!("[{section}]");
    match lines.iter().position(|l| l.trim() == header) {
        Some(i) => lines.insert(i + 1, line),
        None => lines.extend([header.as_str(), line, ""]),
    }
    lines.join(newline).into_bytes()
}
