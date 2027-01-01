//! `settings.ini` next to the exe, and the "start with Windows" registry value.
use crate::wide;
use std::{fs, io, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::System::Registry::*;

pub struct Config {
    /// Windows virtual-key code.
    pub key: u32,
    pub name: String,
    pub on: bool,
}

fn path() -> PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name("settings.ini")
}

pub fn load() -> Config {
    let mut c = Config { key: 0xA5, name: "Right Alt".into(), on: true };
    for line in fs::read_to_string(path()).unwrap_or_default().lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match (k.trim(), v.trim()) {
            ("key", v) => if let Ok(n @ 1..=254) = u32::from_str_radix(v.trim_start_matches("0x"), 16) { c.key = n },
            ("name", v) => c.name = v.into(),
            ("on", v) => c.on = v != "0",
            _ => {}
        }
    }
    c
}

pub fn save(c: &Config) -> io::Result<()> {
    fs::write(path(), format!("key=0x{:02X}\r\nname={}\r\non={}\r\n", c.key, c.name, c.on as u8))
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "PlayPauseKey";

fn command() -> Vec<u16> {
    wide(&format!("\"{}\" --background", std::env::current_exe().unwrap_or_default().display()))
}

/// True only if Windows would start this copy, so a moved folder shows as off.
pub fn starts_with_windows() -> bool {
    let mut buf = [0u16; 1024];
    let mut size = 2048u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(VALUE).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut size)
    };
    r == 0 && buf[..size as usize / 2] == command()[..]
}

pub fn set_start_with_windows(on: bool) -> bool {
    let (run, value, cmd) = (wide(RUN), wide(VALUE), command());
    unsafe {
        if on {
            RegSetKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), value.as_ptr(), REG_SZ, cmd.as_ptr().cast(), cmd.len() as u32 * 2) == 0
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), value.as_ptr()) == 0
        }
    }
}
