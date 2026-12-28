// Step log for bug reports. Steps are kept in memory; the first warning, error or crash writes
// them all to FateTriggerEN.log next to the exe, and later steps are appended.
use std::fmt::Display;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "FateTriggerEN.log";

struct Log {
    start: Instant,
    /// Everything logged so far, until it is written.
    lines: String,
    /// Where to write, best first: the app folder may be read-only.
    targets: Vec<PathBuf>,
    written: Option<PathBuf>,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Starts logging and records crashes. Without this call (tests) nothing is logged.
pub fn init(folder: PathBuf) {
    let started = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    *lock() = Some(Log { start: Instant::now(), lines: String::new(), targets: vec![folder.join(FILE), std::env::temp_dir().join(FILE)], written: None });
    info(format!("Fate Trigger EN v{}, {}, unix time {started}", crate::release::CURRENT, sysinfo::System::long_os_version().unwrap_or_default()));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        error(format!("Crash: {panic}"));
        default(panic);
    }));
}

pub fn info(text: impl Display) {
    add("INFO ", text, false);
}

pub fn warn(text: impl Display) {
    add("WARN ", text, true);
}

pub fn error(text: impl Display) {
    add("ERROR", text, true);
}

/// The log file, once a problem has caused it to be written.
pub fn written() -> Option<PathBuf> {
    lock().as_ref()?.written.clone()
}

fn lock() -> MutexGuard<'static, Option<Log>> {
    LOG.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn add(level: &str, text: impl Display, write: bool) {
    let text = text.to_string();
    let mut guard = lock();
    let Some(log) = guard.as_mut() else { return };
    log.lines += &format!("[{:9.3}s] {level} {text}\r\n", log.start.elapsed().as_secs_f64());
    let saved = match &log.written {
        Some(path) => std::fs::OpenOptions::new().append(true).open(path).and_then(|mut file| file.write_all(log.lines.as_bytes())).is_ok(),
        None if write => {
            log.written = log.targets.iter().find(|path| std::fs::write(path, &log.lines).is_ok()).cloned();
            log.written.is_some()
        }
        None => false,
    };
    if saved {
        log.lines.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_all_steps_on_the_first_problem() {
        let dir = std::env::temp_dir().join(format!("fate-trigger-en-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        init(dir.clone());
        info("first step");
        let before = dir.join(FILE).exists();
        warn("a problem");
        info("later step");
        std::thread::spawn(|| panic!("test crash")).join().unwrap_err();
        let path = written().unwrap();
        *lock() = None;
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!before && path.starts_with(&dir));
        let order: Vec<_> = ["first step", "a problem", "later step", "test crash"].iter().map(|s| text.find(s).unwrap()).collect();
        assert!(order.is_sorted(), "{text}");
    }
}
