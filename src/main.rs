// Fate Trigger EN: switches the game's text language to English and installs a translation
// override pak. Keys are found in the game exe on every run, so it works after updates.
#![windows_subsystem = "windows"]

mod formats;
mod game;
mod log;
mod patch;
mod release;
mod settings;
mod translation;
mod ui;
#[cfg(test)]
mod tests;

fn main() {
    log::init(settings::data_dir());
    ui::run();
}
