//! The part that stays running: one hidden window, one tray icon, and the key.
use crate::*;
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::*, Threading::CreateMutexW},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

static KEY: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);
static LAST_DOWN: AtomicU32 = AtomicU32::new(0);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static HOOK: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

const MSG_TRAY: u32 = WM_APP + 10;
const HOTKEY_ID: i32 = 1;
const SESSION_CHANGE: u32 = 0x02B1;
const SESSION_UNLOCK: usize = 8;
/// Slower than any Windows key-repeat setting. A longer gap means the release was missed
/// (the PC was locked or asleep), so the press is a new one.
const REPEAT_GAP_MS: u32 = 1500;

pub fn run() {
    unsafe {
        let only = CreateMutexW(null(), 0, wide("Local\\PlayPauseKey").as_ptr());
        // Null: an administrator copy is running and this one may not touch its lock.
        if only.is_null() || GetLastError() == ERROR_ALREADY_EXISTS { return }
        let class = wide(BACKGROUND_CLASS);
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: Some(window_proc), hInstance: instance, lpszClassName: class.as_ptr(), ..zeroed() };
        RegisterClassW(&wc);
        TASKBAR_CREATED.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Relaxed);
        // Never shown. A real window, not a message-only one, because those miss broadcasts (resume, Explorer restart).
        let w = CreateWindowExW(0, class.as_ptr(), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        WINDOW.store(w as isize, Relaxed);
        // When running as administrator, Windows blocks messages from normal programs, Explorer included.
        for m in [MSG_OPEN, TASKBAR_CREATED.load(Relaxed)] { ChangeWindowMessageFilterEx(w, m, MSGFLT_ALLOW, null_mut()); }
        // Rust's toolchain ships no import library for this DLL, hence the lookup by name.
        let wts = LoadLibraryW(wide("wtsapi32.dll").as_ptr());
        if let Some(f) = GetProcAddress(wts, c"WTSRegisterSessionNotification".as_ptr().cast()) {
            let f: unsafe extern "system" fn(HWND, u32) -> i32 = std::mem::transmute(f);
            f(w, 0);
        }
        tray(w, NIM_ADD, apply(w));
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { DispatchMessageW(&m); }
    }
}

/// RegisterHotKey can't own these cleanly: modifiers on their own, lock keys (the light would still
/// change) and F12 (reserved for debuggers).
fn needs_hook(key: u32) -> bool {
    matches!(key as u16, VK_LSHIFT..=VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL | VK_NUMLOCK | VK_SCROLL | VK_F12)
}

unsafe fn release(w: HWND) {
    let hook = HOOK.swap(0, Relaxed);
    if hook != 0 { UnhookWindowsHookEx(hook as _); }
    UnregisterHotKey(w, HOTKEY_ID);
    HELD.store(false, Relaxed);
}

/// Takes the key named in the settings file, letting go of the old one first.
unsafe fn apply(w: HWND) -> isize {
    release(w);
    let c = config::load();
    KEY.store(c.key, Relaxed);
    if !c.on { return STATUS_OFF }
    let ok = if needs_hook(c.key) {
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), GetModuleHandleW(null()), 0);
        HOOK.store(hook as isize, Relaxed);
        !hook.is_null()
    } else {
        RegisterHotKey(w, HOTKEY_ID, MOD_NOREPEAT, c.key) != 0
    };
    if ok { STATUS_WORKING } else { STATUS_TAKEN }
}

/// Runs for every keystroke while a hook is used, so it only compares numbers and returns.
unsafe extern "system" fn hook_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(lp as *const KBDLLHOOKSTRUCT);
        let (key, up) = (KEY.load(Relaxed), k.flags & LLKHF_UP != 0);
        // On AltGr layouts Windows sends a made-up Left Ctrl (scan code 0x21D) with every Right Alt.
        if key == VK_RMENU as u32 && k.vkCode == VK_LCONTROL as u32 && k.scanCode == 0x21D && (!up || HELD.load(Relaxed)) {
            return 1;
        }
        if k.vkCode == key {
            if !up {
                let gap = k.time.wrapping_sub(LAST_DOWN.swap(k.time, Relaxed));
                if !HELD.swap(true, Relaxed) || gap > REPEAT_GAP_MS {
                    PostMessageW(WINDOW.load(Relaxed) as HWND, WM_HOTKEY, HOTKEY_ID as usize, 0);
                }
                return 1;
            }
            // A release whose press we never saw belongs to someone else: let it through.
            if HELD.swap(false, Relaxed) { return 1 }
        }
    }
    CallNextHookEx(null_mut(), code, wp, lp)
}

unsafe fn play_pause() {
    let mut i: [INPUT; 2] = zeroed();
    for (n, i) in i.iter_mut().enumerate() {
        i.r#type = INPUT_KEYBOARD;
        i.Anonymous.ki.wVk = VK_MEDIA_PLAY_PAUSE;
        i.Anonymous.ki.dwFlags = KEYEVENTF_EXTENDEDKEY | if n == 1 { KEYEVENTF_KEYUP } else { 0 };
    }
    SendInput(2, i.as_ptr(), size_of::<INPUT>() as i32);
}

unsafe fn tray(w: HWND, action: NOTIFY_ICON_MESSAGE, status: isize) -> isize {
    let mut n: NOTIFYICONDATAW = zeroed();
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = w;
    n.uID = 1;
    if action != NIM_DELETE {
        n.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.uCallbackMessage = MSG_TRAY;
        let id = if status == STATUS_WORKING { 1 } else { 2 };
        // LR_SHARED: Windows keeps one copy, so nothing leaks when this runs again.
        n.hIcon = LoadImageW(GetModuleHandleW(null()), id as _, IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED) as HICON;
        let what = match status { STATUS_WORKING => "plays/pauses media", STATUS_OFF => "remap is off", _ => "is in use by another app" };
        let name: String = config::load().name.chars().take(40).collect();
        let tip = wide(&format!("PlayPause Key: {name} {what}"));
        n.szTip[..tip.len()].copy_from_slice(&tip);
    }
    Shell_NotifyIconW(action, &n);
    status
}

unsafe fn menu(w: HWND) {
    let m = CreatePopupMenu();
    let mut c = config::load();
    AppendMenuW(m, MF_STRING, 1, wide("Settings").as_ptr());
    AppendMenuW(m, MF_STRING | if c.on { MF_CHECKED } else { 0 }, 2, wide("Remap on").as_ptr());
    AppendMenuW(m, MF_SEPARATOR, 0, null());
    AppendMenuW(m, MF_STRING, 3, wide("Quit").as_ptr());
    SetMenuDefaultItem(m, 1, 0);
    let mut p: POINT = zeroed();
    GetCursorPos(&mut p);
    SetForegroundWindow(w); // without this the menu stays open when you click elsewhere
    let pick = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, w, null());
    DestroyMenu(m);
    match pick {
        1 => start_self(&[]),
        2 => {
            c.on = !c.on;
            let _ = config::save(&c);
            tray(w, NIM_MODIFY, apply(w));
            PostMessageW(find(SETTINGS_CLASS), MSG_RELOAD, 0, 0);
        }
        3 => {
            PostMessageW(find(SETTINGS_CLASS), WM_CLOSE, 0, 0);
            DestroyWindow(w);
        }
        _ => {}
    }
}

unsafe extern "system" fn window_proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => play_pause(),
        MSG_RELOAD => return tray(w, NIM_MODIFY, apply(w)),
        MSG_RELEASE => release(w),
        MSG_OPEN => start_self(&[]),
        // Windows can drop a hook around sleep or lock without saying so. Taking the key again is cheap.
        WM_POWERBROADCAST if wp == PBT_APMRESUMEAUTOMATIC as usize => { tray(w, NIM_MODIFY, apply(w)); }
        SESSION_CHANGE if wp == SESSION_UNLOCK => { tray(w, NIM_MODIFY, apply(w)); }
        MSG_TRAY => match lp as u32 {
            WM_LBUTTONUP => start_self(&[]),
            WM_RBUTTONUP => menu(w),
            _ => {}
        },
        WM_DESTROY => {
            release(w);
            tray(w, NIM_DELETE, STATUS_OFF);
            PostQuitMessage(0);
        }
        // Explorer restarted and lost every tray icon.
        _ if msg == TASKBAR_CREATED.load(Relaxed) => { tray(w, NIM_ADD, apply(w)); }
        _ => return DefWindowProcW(w, msg, wp, lp),
    }
    0
}
