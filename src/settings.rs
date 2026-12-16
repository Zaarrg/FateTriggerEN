// App settings and the folder all app files live in.
use crate::release::repository;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const FILE: &str = "settings.json";
/// The published base.json (raw file, not the GitHub page).
pub const DEFAULT_UPDATE_URL: &str = concat!("https://raw.githubusercontent.com/", repository!(), "/master/base.json");

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    #[serde(default)]
    pub game_root: Option<PathBuf>,
    /// Lobby frame-rate cap written into the patch; 0 keeps the game default.
    #[serde(default)]
    pub lobby_fps: u32,
    /// Lobby FPS the installed patch was built with, to tell when a reinstall is needed.
    #[serde(default)]
    pub installed_fps: Option<u32>,
    /// Where "Check for update" downloads the latest base.json from; empty means the default.
    #[serde(default)]
    pub update_url: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self { game_root: None, lobby_fps: 0, installed_fps: None, update_url: DEFAULT_UPDATE_URL.into() }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut settings: Self = std::fs::read_to_string(data_dir().join(FILE)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if settings.update_url.trim().is_empty() {
            settings.update_url = DEFAULT_UPDATE_URL.into();
        }
        settings
    }

    pub fn save(&self) -> Result<()> {
        std::fs::write(data_dir().join(FILE), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

/// The folder next to the exe. While running from a cargo `target` folder, the project folder instead.
pub fn data_dir() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())).unwrap_or_else(|| ".".into());
    exe_dir
        .ancestors()
        .find(|dir| dir.join("Cargo.toml").is_file() && exe_dir.starts_with(dir.join("target")))
        .map(PathBuf::from)
        .unwrap_or(exe_dir)
}

pub fn backups_dir() -> PathBuf {
    data_dir().join("backups")
}
