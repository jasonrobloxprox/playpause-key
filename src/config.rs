//! `settings.ini` next to the exe, and "start with Windows".
//!
//! Normally that is a registry value. An administrator copy in Program Files uses a scheduled task instead,
//! the only way to start as administrator without a prompt. Never from another folder: normal programs could
//! swap the exe there and be started as administrator.
use crate::wide;
use std::{fs, io, os::windows::process::CommandExt, path::PathBuf, process::Command, ptr::null_mut};
use windows_sys::Win32::{
    System::{Registry::*, SystemInformation::GetSystemDirectoryW, Threading::CREATE_NO_WINDOW},
    UI::Shell::{IsUserAnAdmin, SHGetFolderPathW, CSIDL_PROGRAM_FILES},
};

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

const TASK: &str = "PlayPause Key";

fn protected_folder() -> bool {
    let mut b = [0u16; 260];
    let ok = unsafe { SHGetFolderPathW(null_mut(), CSIDL_PROGRAM_FILES as i32, null_mut(), 0, b.as_mut_ptr()) } == 0;
    let dir = String::from_utf16_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(0)]);
    ok && !dir.is_empty() && std::env::current_exe().unwrap_or_default().starts_with(dir)
}

fn schtasks(args: &[&str]) -> Option<Vec<u8>> {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 260) } as usize;
    let exe = PathBuf::from(String::from_utf16_lossy(&b[..n])).join("schtasks.exe");
    let out = Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    out.status.success().then_some(out.stdout)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Whether the administrator task exists. Only looked for where it can have been made.
fn has_task() -> bool {
    protected_folder() && schtasks(&["/Query", "/TN", TASK]).is_some()
}

/// Starts the background part through the task, so it gets administrator rights without a prompt.
pub fn run_task() -> bool {
    has_task() && schtasks(&["/Run", "/TN", TASK]).is_some()
}

fn create_task() -> bool {
    let exe = std::env::current_exe().unwrap_or_default();
    let env = |n| std::env::var(n).unwrap_or_default();
    let user = escape(&format!("{}\\{}", env("USERDOMAIN"), env("USERNAME")));
    // No time limit (the default stops a task after 3 days), runs on battery, normal priority.
    let xml = format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts PlayPause Key as administrator at sign-in, so the key also works in administrator apps.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
  <Actions Context="Author"><Exec><Command>"{}"</Command><Arguments>--background</Arguments></Exec></Actions>
</Task>"#, escape(&exe.display().to_string()));
    // Kept next to the exe, not in Temp, where another program could change it before it is read.
    let file = exe.with_file_name("startup-task.xml");
    let bytes: Vec<u8> = [0xFEFF].into_iter().chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let ok = fs::write(&file, bytes).is_ok() && schtasks(&["/Create", "/F", "/TN", TASK, "/XML", &file.to_string_lossy()]).is_some();
    let _ = fs::remove_file(file);
    ok
}

/// True only if Windows would start this copy, so a moved folder shows as off.
pub fn starts_with_windows() -> bool {
    has_task() || in_registry()
}

fn in_registry() -> bool {
    let mut buf = [0u16; 1024];
    let mut size = 2048u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(VALUE).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut size)
    };
    r == 0 && buf[..size as usize / 2] == command()[..]
}

pub fn set_start_with_windows(on: bool) -> bool {
    if protected_folder() && unsafe { IsUserAnAdmin() } != 0 {
        // One way of starting at a time: drop the registry value, also one left by a copy in another folder.
        set_registry(false);
        return if on { create_task() } else { !has_task() || schtasks(&["/Delete", "/F", "/TN", TASK]).is_some() };
    }
    set_registry(on)
}

fn set_registry(on: bool) -> bool {
    let (run, value, cmd) = (wide(RUN), wide(VALUE), command());
    unsafe {
        if on {
            RegSetKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), value.as_ptr(), REG_SZ, cmd.as_ptr().cast(), cmd.len() as u32 * 2) == 0
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), value.as_ptr()) == 0
        }
    }
}
