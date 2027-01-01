//! The settings window. Plain Windows buttons (so Tab, Space and screen readers work), drawn in Catppuccin Mocha.
use crate::*;
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::Relaxed}, time::Duration};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const BASE: u32 = 0x1E1E2E;
const SURFACE: u32 = 0x313244;
const SURFACE_HI: u32 = 0x45475A;
const TEXT: u32 = 0xCDD6F4;
const DIM: u32 = 0xA6ADC8;
const MAUVE: u32 = 0xCBA6F7;
const GREEN: u32 = 0xA6E3A1;
const YELLOW: u32 = 0xF9E2AF;
const RED: u32 = 0xF38BA8;
const CRUST: u32 = 0x11111B;

const KEY: i32 = 10;
const ON: i32 = 11;
const STARTUP: i32 = 12;
const QUIT: i32 = 13;
/// id, x, y, width, height at 100% scale.
const BUTTONS: [(i32, i32, i32, i32, i32); 4] =
    [(KEY, 24, 46, 312, 64), (ON, 24, 164, 312, 44), (STARTUP, 24, 216, 312, 44), (QUIT, 24, 276, 312, 40)];
const SIZE: (i32, i32) = (360, 360);

static STARTS: AtomicBool = AtomicBool::new(false);
static STATUS: AtomicIsize = AtomicIsize::new(0);
static WAITING: AtomicBool = AtomicBool::new(false);
/// lParam and key of the last press while waiting for a new key.
static PRESSED: AtomicU32 = AtomicU32::new(0);
static PROBLEM: AtomicU32 = AtomicU32::new(0);
const PROBLEM_SAVE: u32 = 1;
const PROBLEM_STARTUP: u32 = 2;
const PROBLEM_KEY: u32 = 3;

pub fn run() {
    unsafe {
        let open = find(SETTINGS_CLASS);
        if !open.is_null() {
            ShowWindow(open, SW_RESTORE);
            SetForegroundWindow(open);
            return;
        }
        if find(BACKGROUND_CLASS).is_null() {
            if !config::run_task() { start_self(&["--background"]) }
            for _ in 0..150 {
                if !find(BACKGROUND_CLASS).is_null() { break }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        let running = find(BACKGROUND_CLASS);
        if !running.is_null() && !may_control(running) {
            // It runs as administrator and this copy doesn't: let it open the window itself.
            AllowSetForegroundWindow(u32::MAX);
            PostMessageW(running, MSG_OPEN, 0, 0);
            return;
        }
        let (class, instance) = (wide(SETTINGS_CLASS), GetModuleHandleW(null()));
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc), hInstance: instance, lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW), hIcon: LoadIconW(instance, 1 as _),
            hbrBackground: CreateSolidBrush(bgr(BASE)), ..zeroed()
        };
        RegisterClassW(&wc);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let w = CreateWindowExW(0, class.as_ptr(), wide("PlayPause Key").as_ptr(), style, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, null_mut(), null_mut(), instance, null());
        for (id, ..) in BUTTONS {
            CreateWindowExW(0, wide("BUTTON").as_ptr(), null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32, 0, 0, 0, 0, w, id as _, instance, null());
        }
        dark_title_bar(w);
        let dpi = GetDpiForWindow(w);
        let mut r = RECT { left: 0, top: 0, right: SIZE.0 * dpi as i32 / 96, bottom: SIZE.1 * dpi as i32 / 96 };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
        let mut area: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        SetWindowPos(w, null_mut(), (area.left + area.right - ww) / 2, (area.top + area.bottom - wh) / 2, ww, wh, SWP_NOZORDER);
        place_buttons(w);
        reload(w);
        ShowWindow(w, SW_SHOW);
        SetForegroundWindow(w);
        SetFocus(GetDlgItem(w, KEY));
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if WAITING.load(Relaxed) && matches!(m.message, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP) {
                new_key(w, &m);
            } else if IsDialogMessageW(w, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
}

/// Windows refuses messages sent to a more privileged program.
unsafe fn may_control(w: HWND) -> bool {
    SetLastError(0);
    PostMessageW(w, MSG_PING, 0, 0) != 0 || GetLastError() != ERROR_ACCESS_DENIED
}

unsafe fn dark_title_bar(w: HWND) {
    let dwm = LoadLibraryW(wide("dwmapi.dll").as_ptr());
    if let Some(f) = GetProcAddress(dwm, c"DwmSetWindowAttribute".as_ptr().cast()) {
        let f: unsafe extern "system" fn(HWND, u32, *const u32, u32) -> i32 = std::mem::transmute(f);
        f(w, 20, &1, 4); // dark mode
        f(w, 35, &bgr(BASE), 4); // title bar colour (Windows 11)
    }
}

unsafe fn place_buttons(w: HWND) {
    let dpi = GetDpiForWindow(w) as i32;
    for (id, x, y, bw, bh) in BUTTONS {
        SetWindowPos(GetDlgItem(w, id), null_mut(), x * dpi / 96, y * dpi / 96, bw * dpi / 96, bh * dpi / 96, SWP_NOZORDER);
    }
}

unsafe fn tell_background(msg: u32) -> isize {
    let mut answer = 0usize;
    SendMessageTimeoutW(find(BACKGROUND_CLASS), msg, 0, 0, SMTO_ABORTIFHUNG, 2000, &mut answer);
    answer as isize
}

/// Applies the settings file and redraws everything from it.
unsafe fn reload(w: HWND) {
    WAITING.store(false, Relaxed);
    STATUS.store(tell_background(MSG_RELOAD), Relaxed);
    refresh(w);
}

unsafe fn refresh(w: HWND) {
    let c = config::load();
    STARTS.store(config::starts_with_windows(), Relaxed);
    let yes = |b| if b { "on" } else { "off" };
    // The button text is what screen readers say.
    for (id, text) in [
        (KEY, if WAITING.load(Relaxed) { "Press a key, or Escape to cancel".into() } else { format!("Play/Pause key: {}. Change", c.name) }),
        (ON, format!("Remap: {}", yes(c.on))),
        (STARTUP, format!("Start with Windows: {}", yes(STARTS.load(Relaxed)))),
        (QUIT, "Quit".into()),
    ] {
        SetWindowTextW(GetDlgItem(w, id), wide(&text).as_ptr());
    }
    RedrawWindow(w, null(), null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
}

/// Waiting for a new key. The choice is made on release, using the last key pressed, because on
/// AltGr layouts a made-up Left Ctrl arrives before Right Alt.
unsafe fn new_key(w: HWND, m: &MSG) {
    let (scan, extended) = ((m.lParam >> 16 & 0xFF) as u32, m.lParam >> 24 & 1 == 1);
    let key = match m.wParam as u16 {
        VK_SHIFT => MapVirtualKeyW(scan, MAPVK_VSC_TO_VK_EX),
        VK_CONTROL => if extended { VK_RCONTROL as u32 } else { VK_LCONTROL as u32 },
        VK_MENU => if extended { VK_RMENU as u32 } else { VK_LMENU as u32 },
        k => k as u32,
    };
    if matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        PRESSED.store(key, Relaxed);
        return;
    }
    let pressed = PRESSED.swap(0, Relaxed);
    // Print Screen only ever reports its release. Any other lone release is left over from before.
    if pressed == 0 && key != VK_SNAPSHOT as u32 { return }
    let key = if pressed == 0 { key } else { pressed };
    PROBLEM.store(0, Relaxed);
    if key == VK_MEDIA_PLAY_PAUSE as u32 || key >= 0xE5 {
        PROBLEM.store(PROBLEM_KEY, Relaxed);
    } else if key != VK_ESCAPE as u32 {
        let name = key_name(key, scan, extended);
        if config::save(&config::Config { key, name, on: true }).is_err() { PROBLEM.store(PROBLEM_SAVE, Relaxed) }
    }
    reload(w);
}

unsafe fn key_name(key: u32, scan: u32, extended: bool) -> String {
    match key as u16 {
        VK_LMENU => return "Left Alt".into(),
        VK_RMENU => return "Right Alt".into(),
        VK_LCONTROL => return "Left Ctrl".into(),
        VK_RCONTROL => return "Right Ctrl".into(),
        VK_LSHIFT => return "Left Shift".into(),
        VK_RSHIFT => return "Right Shift".into(),
        _ => {}
    }
    let mut buf = [0u16; 64];
    let n = GetKeyNameTextW((scan << 16 | (extended as u32) << 24) as i32, buf.as_mut_ptr(), 64);
    if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { format!("Key 0x{key:02X}") }
}

unsafe fn clicked(w: HWND, id: i32) {
    let mut c = config::load();
    PROBLEM.store(0, Relaxed);
    match id {
        KEY => {
            if WAITING.load(Relaxed) { return reload(w) }
            tell_background(MSG_RELEASE);
            PRESSED.store(0, Relaxed);
            WAITING.store(true, Relaxed);
            return refresh(w);
        }
        ON => {
            c.on = !c.on;
            if config::save(&c).is_err() { PROBLEM.store(PROBLEM_SAVE, Relaxed) }
        }
        STARTUP => if !config::set_start_with_windows(!config::starts_with_windows()) { PROBLEM.store(PROBLEM_STARTUP, Relaxed) },
        QUIT => {
            PostMessageW(find(BACKGROUND_CLASS), WM_CLOSE, 0, 0);
            DestroyWindow(w);
            return;
        }
        _ => return,
    }
    reload(w);
}

unsafe extern "system" fn window_proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if wp >> 16 == BN_CLICKED as usize && lp != 0 => clicked(w, (wp & 0xFFFF) as i32),
        // Escape closes the window, as in any dialog.
        WM_COMMAND if wp == IDCANCEL as usize => { DestroyWindow(w); }
        WM_DRAWITEM => draw_button(&*(lp as *const DRAWITEMSTRUCT)),
        WM_PAINT => paint(w),
        MSG_RELOAD => reload(w),
        // Switched to another window while waiting: give the old key back.
        WM_ACTIVATE if wp & 0xFFFF == WA_INACTIVE as usize && WAITING.load(Relaxed) => reload(w),
        WM_DPICHANGED => {
            let r = &*(lp as *const RECT);
            SetWindowPos(w, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            place_buttons(w);
            refresh(w);
        }
        WM_DESTROY => {
            if WAITING.load(Relaxed) { tell_background(MSG_RELOAD); }
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(w, msg, wp, lp),
    }
    0
}

// ---- Drawing ----

/// 0xRRGGBB to the order GDI wants.
fn bgr(c: u32) -> u32 { (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 }

unsafe fn text(dc: HDC, s: &str, px: i32, bold: bool, colour: u32, mut r: RECT, format: u32) {
    let weight = if bold { 600 } else { 400 };
    let font = CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, CLEARTYPE_QUALITY as u32, 0, wide("Segoe UI").as_ptr());
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, bgr(colour));
    let s = wide(s);
    DrawTextW(dc, s.as_ptr(), -1, &mut r, format | DT_NOPREFIX);
    SelectObject(dc, old);
    DeleteObject(font);
}

/// An off-screen picture, so shapes get smooth edges and nothing flickers.
struct Canvas { dc: HDC, bitmap: HBITMAP, old: HGDIOBJ, px: *mut u32, w: i32, h: i32 }

impl Canvas {
    unsafe fn new(w: i32, h: i32) -> Canvas {
        let mut info: BITMAPINFO = zeroed();
        info.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
        let dc = CreateCompatibleDC(null_mut());
        let mut px = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut px, null_mut(), 0);
        let old = SelectObject(dc, bitmap);
        let c = Canvas { dc, bitmap, old, px: px.cast(), w, h };
        if !c.px.is_null() { std::slice::from_raw_parts_mut(c.px, (w * h) as usize).fill(BASE) }
        c
    }

    unsafe fn round(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, colour: u32) {
        if self.px.is_null() { return }
        for py in (y as i32).max(0)..((y + h).ceil() as i32).min(self.h) {
            for px in (x as i32).max(0)..((x + w).ceil() as i32).min(self.w) {
                let dx = (px as f32 + 0.5 - x - w / 2.0).abs() - w / 2.0 + radius;
                let dy = (py as f32 + 0.5 - y - h / 2.0).abs() - h / 2.0 + radius;
                let edge = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
                let cover = (0.5 - edge).clamp(0.0, 1.0);
                let p = self.px.add((py * self.w + px) as usize);
                let mix = |s: u32| {
                    let (a, b) = ((*p >> s & 0xFF) as f32, (colour >> s & 0xFF) as f32);
                    ((a + (b - a) * cover).round() as u32) << s
                };
                *p = mix(16) | mix(8) | mix(0);
            }
        }
    }

    unsafe fn finish(self, to: HDC, x: i32, y: i32) {
        GdiFlush();
        BitBlt(to, x, y, self.w, self.h, self.dc, 0, 0, SRCCOPY);
        SelectObject(self.dc, self.old);
        DeleteObject(self.bitmap);
        DeleteDC(self.dc);
    }
}

unsafe fn draw_button(d: &DRAWITEMSTRUCT) {
    let (w, h) = (d.rcItem.right, d.rcItem.bottom);
    let s = GetDpiForWindow(d.hwndItem) as f32 / 96.0;
    let px = |v: f32| (v * s).round() as i32;
    let (fw, fh) = (w as f32, h as f32);
    let c = Canvas::new(w, h);
    let config = config::load();
    let waiting = WAITING.load(Relaxed);
    let down = d.itemState & ODS_SELECTED != 0;
    let fill = if down { SURFACE_HI } else { SURFACE };
    let focus = d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0;
    let radius = 10.0 * s;
    if focus || (waiting && d.CtlID as i32 == KEY) {
        let line = 2.0 * s;
        c.round(0.0, 0.0, fw, fh, radius, MAUVE);
        c.round(line, line, fw - 2.0 * line, fh - 2.0 * line, radius - line, fill);
    } else {
        c.round(0.0, 0.0, fw, fh, radius, fill);
    }
    let inside = RECT { left: px(16.0), top: 0, right: w - px(16.0), bottom: h };
    const LEFT: u32 = DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
    const CENTRE: u32 = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
    match d.CtlID as i32 {
        KEY if waiting => text(c.dc, "Press a key…  (Esc to cancel)", px(16.0), true, MAUVE, inside, CENTRE),
        KEY => {
            text(c.dc, &config.name, px(22.0), true, TEXT, RECT { right: w - px(104.0), ..inside }, LEFT);
            let (bw, bh) = (76.0 * s, 32.0 * s);
            let (bx, by) = (fw - bw - 14.0 * s, (fh - bh) / 2.0);
            c.round(bx, by, bw, bh, 8.0 * s, MAUVE);
            text(c.dc, "Change", px(14.0), true, CRUST, RECT { left: bx as i32, top: by as i32, right: (bx + bw) as i32, bottom: (by + bh) as i32 }, CENTRE);
        }
        QUIT => text(c.dc, "Quit", px(14.0), true, RED, inside, CENTRE),
        id => {
            let (label, on) = if id == ON { ("Remap on", config.on) } else { ("Start with Windows", STARTS.load(Relaxed)) };
            text(c.dc, label, px(15.0), false, TEXT, inside, LEFT);
            let (tw, th) = (40.0 * s, 22.0 * s);
            let (tx, ty) = (fw - tw - 14.0 * s, (fh - th) / 2.0);
            c.round(tx, ty, tw, th, th / 2.0, if on { MAUVE } else { SURFACE_HI });
            let knob = 16.0 * s;
            let gap = (th - knob) / 2.0;
            c.round(if on { tx + tw - knob - gap } else { tx + gap }, ty + gap, knob, knob, knob / 2.0, if on { CRUST } else { DIM });
        }
    }
    c.finish(d.hDC, 0, 0);
}

unsafe fn paint(w: HWND) {
    let mut p: PAINTSTRUCT = zeroed();
    let dc = BeginPaint(w, &mut p);
    let s = GetDpiForWindow(w) as f32 / 96.0;
    let px = |v: f32| (v * s).round() as i32;
    let row = |x: f32, y: f32, h: f32| RECT { left: px(x), top: px(y), right: px(336.0), bottom: px(y + h) };
    text(dc, "Play/Pause key", px(13.0), false, DIM, row(24.0, 20.0, 20.0), DT_SINGLELINE | DT_VCENTER);
    let (dot, message) = match (PROBLEM.load(Relaxed), STATUS.load(Relaxed)) {
        (PROBLEM_SAVE, _) => (RED, "Couldn't save settings.ini next to the app"),
        (PROBLEM_STARTUP, _) => (RED, "Couldn't change the startup setting"),
        (PROBLEM_KEY, _) => (YELLOW, "That key can't be used. Pick another one"),
        _ if WAITING.load(Relaxed) => (YELLOW, "The remap is paused while you choose"),
        (_, STATUS_WORKING) => (GREEN, "Working"),
        (_, STATUS_OFF) => (DIM, "Remap is off. The key works as normal"),
        (_, STATUS_TAKEN) => (RED, "Another app is using this key. Pick another one"),
        _ => (RED, "Not running. Close this and open the app again"),
    };
    let d = px(8.0);
    let c = Canvas::new(d, d);
    c.round(0.0, 0.0, d as f32, d as f32, d as f32 / 2.0, dot);
    c.finish(dc, px(26.0), px(132.0));
    text(dc, message, px(13.0), false, TEXT, row(42.0, 124.0, 24.0), DT_SINGLELINE | DT_VCENTER);
    text(dc, "Closing this window keeps the remap running.", px(12.0), false, DIM, row(24.0, 324.0, 24.0), DT_SINGLELINE | DT_VCENTER | DT_CENTER);
    EndPaint(w, &p);
}
