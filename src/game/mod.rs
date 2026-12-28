// Locating the Fate Trigger install and checking whether the game is running.
pub mod files;
pub mod keys;
pub mod save;

use crate::log;
use std::path::{Path, PathBuf};
use sysinfo::{ProcessesToUpdate, System};

pub const EXE: &str = r"S1Game\Binaries\Win64\S1Game-Win64-Shipping.exe";
pub const SAVE: &str = r"S1Game\Saved\localstorage.json";
pub const PAKS: &str = r"S1Game\Content\Paks";
const VERSION: &str = r"S1Game\LocalVersion.txt";

/// Parent folders a WeGame or manual install is usually placed in, relative to a drive root.
const INSTALL_PARENTS: [&str; 6] = [
    "",
    "Games",
    r"WeGameApps\rail_apps",
    r"Games\WeGameApps\rail_apps",
    r"Program Files\WeGameApps\rail_apps",
    r"Program Files (x86)\WeGameApps\rail_apps",
];

pub fn is_game_root(root: &Path) -> bool {
    root.join(EXE).is_file()
}

pub fn version(root: &Path) -> String {
    std::fs::read_to_string(root.join(VERSION)).map_or_else(|_| "unknown".into(), |v| v.trim().into())
}

/// Finds the install: the running game, the folders around this tool, then every drive.
/// Returns None when nothing or more than one install is found, so the user picks it.
pub fn detect() -> Option<PathBuf> {
    let mut found = Vec::new();
    let mut add = |path: PathBuf| {
        if is_game_root(&path) && !found.contains(&path) {
            found.push(path);
        }
    };
    if let Some(root) = running_root() {
        log::info(format!("Game folder from the running game: {}", root.display()));
        return Some(root);
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.to_path_buf())) {
        dir.ancestors().take(3).for_each(|d| add(d.to_path_buf()));
    }
    for drive in b'C'..=b'Z' {
        for parent in INSTALL_PARENTS {
            let dir = PathBuf::from(format!("{}:\\", drive as char)).join(parent);
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase().replace([' ', '_', '-'], "");
                if name.contains("fatetrigger") || name.contains("命运扳机") {
                    add(entry.path());
                }
            }
        }
    }
    log::info(format!("Game folders found: {found:?}"));
    (found.len() == 1).then(|| found.remove(0))
}

/// Install folder of the running game, from its exe path (`<root>\S1Game\Binaries\Win64\…exe`).
fn running_root() -> Option<PathBuf> {
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    let exe = system.processes().values().find(|p| p.name().to_string_lossy().to_lowercase().starts_with("s1game"))?.exe()?.to_path_buf();
    exe.ancestors().nth(4).map(PathBuf::from).filter(|root| is_game_root(root))
}

/// The game (S1Game-*) or its launcher (FateTrigger.exe). Name prefixes alone are not enough:
/// this tool's own exe is FateTriggerEN.exe.
pub fn is_running() -> bool {
    let own = sysinfo::get_current_pid().ok();
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    system.processes().values().filter(|p| Some(p.pid()) != own).any(|p| {
        let name = p.name().to_string_lossy().to_lowercase();
        name.starts_with("s1game") || name == "fatetrigger.exe"
    })
}
