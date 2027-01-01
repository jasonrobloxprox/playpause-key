//! PlayPause Key: turns one key into the media Play/Pause key.
//!
//! Two roles share this one exe:
//! - `--background`: the part that stays running. It owns the key and the tray icon, and sleeps in between.
//! - no arguments: the settings window. It exits when closed, so its memory is given back.
#![windows_subsystem = "windows"]

mod background;
mod config;
mod settings;

use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, WM_APP};

#[link(name = "user32")]
#[link(name = "gdi32")]
#[link(name = "shell32")]
#[link(name = "advapi32")]
#[link(name = "kernel32")]
extern "system" {}

/// Re-read the settings file. The background part answers with its STATUS_ value.
pub const MSG_RELOAD: u32 = WM_APP + 1;
/// Let go of the key while the settings window waits for a new one.
pub const MSG_RELEASE: u32 = WM_APP + 2;

/// Open the settings window. The only message a less privileged copy may send to an administrator one.
pub const MSG_OPEN: u32 = WM_APP + 3;

/// Does nothing. Shows whether this copy may send messages at all.
pub const MSG_PING: u32 = WM_APP + 4;

pub const STATUS_OFF: isize = 1;
pub const STATUS_WORKING: isize = 2;
pub const STATUS_TAKEN: isize = 3;

pub const BACKGROUND_CLASS: &str = "PlayPauseKey.Background";
pub const SETTINGS_CLASS: &str = "PlayPauseKey.Settings";

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn find(class: &str) -> windows_sys::Win32::Foundation::HWND {
    unsafe { FindWindowW(wide(class).as_ptr(), std::ptr::null()) }
}

/// Starts this same exe in its other role.
pub fn start_self(args: &[&str]) {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).args(args).spawn();
    }
}

fn main() {
    // Only load DLLs from System32, so a fake one dropped beside the exe is ignored.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32); }
    if std::env::args().any(|a| a == "--background") { background::run() } else { settings::run() }
}
