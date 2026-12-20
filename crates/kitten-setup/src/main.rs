#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../../kitten-harness/src/languages.rs"]
mod languages;
#[cfg(windows)]
mod locale;
#[cfg(any(windows, test))]
mod payload;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod screen;

#[cfg(windows)]
fn main() -> eframe::Result {
    screen::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Ce programme d’installation est destiné à Windows.");
}
