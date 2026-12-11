//! The mod's host for the achievements: two windows of its own over the
//! game's (the notice, and the page), the keyboard through a low-level
//! hook while the game is in front, and the pad through XInput.
//!
//! The windows are layered, topmost and never activated: the game keeps
//! the focus. The notice's lets every click through; the page's takes the
//! clicks on the page itself (its see-through pixels let them through).
//! While the page shows, the keys go to it and not to the game; a pad's
//! buttons reach the game as well, as the mod cannot hold them back.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::sync::{Mutex, PoisonError};

use larp_achievements::{self as page, Host, Image, LastInput, Painter};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, ClientToScreen,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, ToUnicodeEx, VK_CAPITAL, VK_CONTROL, VK_LMENU, VK_MENU,
    VK_RMENU, VK_SHIFT,
};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_DOWN,
    XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP,
    XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB, XINPUT_GAMEPAD_RIGHT_SHOULDER,
    XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y, XINPUT_STATE,
};
use windows_sys::Win32::UI::WindowsAndMessaging as wm;

/// What the achievements asked to show.
struct Shown {
    anchor: u8,
    toast: Option<Painter>,
    slide: u32,
    board: Option<Painter>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown {
    anchor: 0,
    toast: None,
    slide: 0,
    board: None,
});
static TOAST_WINDOW: AtomicIsize = AtomicIsize::new(0);
static BOARD_WINDOW: AtomicIsize = AtomicIsize::new(0);
static LAST_INPUT: AtomicU8 = AtomicU8::new(0);
const REPAINT_TOAST: u32 = wm::WM_APP + 1;
const REPAINT_BOARD: u32 = wm::WM_APP + 2;
/// From the keyboard hook: the page's key, the reveal key, a typed
/// character (in `wparam`). The hook only posts these, so that it answers
/// at once: Windows drops a hook that is slow, and the page's work
/// (reading icons, painting) is not.
const PAGE_KEY: u32 = wm::WM_APP + 3;
const REVEAL_KEY: u32 = wm::WM_APP + 4;
const TYPED: u32 = wm::WM_APP + 5;

fn post(window: &AtomicIsize, message: u32) {
    post_with(window, message, 0);
}

fn post_with(window: &AtomicIsize, message: u32, wparam: WPARAM) {
    let hwnd = window.load(Ordering::Relaxed);
    if hwnd != 0 {
        // SAFETY: a window of ours; a message without pointers.
        unsafe { wm::PostMessageW(hwnd as HWND, message, wparam, 0) };
    }
}

pub struct Mod {
    pub folder: PathBuf,
}

impl Host for Mod {
    fn name(&self) -> &str {
        "Local Achievements"
    }
    fn default_key(&self) -> u8 {
        0x76 // F7
    }
    fn title_id(&self) -> u32 {
        // The only title the mod knows the stub of.
        0x7952_987A
    }
    fn file(&self, name: &str) -> Option<PathBuf> {
        Some(self.folder.join(name))
    }
    fn default_position(&self) -> u8 {
        1 // top, in the middle
    }
    fn credit(&self) -> Option<String> {
        Some(format!(
            "Local Achievements {} · by Kindeeer",
            env!("CARGO_PKG_VERSION")
        ))
    }
    fn game_language(&self) -> Option<String> {
        // VODKA's and LarpCity's language setting, when the launcher sets one.
        std::env::var("LARP_GAME_LANGUAGE")
            .ok()
            .filter(|l| !l.is_empty() && !l.eq_ignore_ascii_case("auto"))
    }
    fn key(&self, name: &str) -> Option<u8> {
        page::keys::key(name)
    }
    fn key_name(&self, vk: u8) -> String {
        page::keys::key_name(vk)
    }
    fn last_input(&self) -> Option<LastInput> {
        match LAST_INPUT.load(Ordering::Relaxed) {
            1 => Some(LastInput::KeyboardMouse),
            2 => Some(LastInput::Pad),
            3 => Some(LastInput::PlayStationPad),
            _ => None,
        }
    }
    fn note_input(&self, input: LastInput) {
        LAST_INPUT.store(
            match input {
                LastInput::KeyboardMouse => 1,
                LastInput::Pad => 2,
                LastInput::PlayStationPad => 3,
            },
            Ordering::Relaxed,
        );
    }
    fn set_toast_anchor(&self, anchor: u8) {
        SHOWN.lock().unwrap_or_else(PoisonError::into_inner).anchor = anchor;
    }
    fn show_toast(&self, painter: Painter) {
        SHOWN.lock().unwrap_or_else(PoisonError::into_inner).toast = Some(painter);
        post(&TOAST_WINDOW, REPAINT_TOAST);
    }
    fn slide_toast(&self, pixels: u32) {
        SHOWN.lock().unwrap_or_else(PoisonError::into_inner).slide = pixels;
    }
    fn hide_toast(&self) {
        SHOWN.lock().unwrap_or_else(PoisonError::into_inner).toast = None;
        post(&TOAST_WINDOW, REPAINT_TOAST);
    }
    fn show_board(&self, painter: Painter) {
        SHOWN.lock().unwrap_or_else(PoisonError::into_inner).board = Some(painter);
        post(&BOARD_WINDOW, REPAINT_BOARD);
    }
    fn hide_board(&self) {
        SHOWN.lock().unwrap_or_else(PoisonError::into_inner).board = None;
        post(&BOARD_WINDOW, REPAINT_BOARD);
    }
}

// ------------------------------------------------------------ the game's window

fn own_process(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    // SAFETY: a window handle (possibly stale); the id is written to `pid`.
    unsafe { wm::GetWindowThreadProcessId(hwnd, &mut pid) };
    pid == std::process::id()
}

fn ours(hwnd: HWND) -> bool {
    let h = hwnd as isize;
    h != 0
        && (h == TOAST_WINDOW.load(Ordering::Relaxed) || h == BOARD_WINDOW.load(Ordering::Relaxed))
}

/// The game's window: this process's largest visible top-level window.
fn game_window() -> Option<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, best: LPARAM) -> i32 {
        // SAFETY: `best` is the `(HWND, i64)` handed to `EnumWindows` below.
        let best = unsafe { &mut *(best as *mut (HWND, i64)) };
        // SAFETY: plain queries of a window handle EnumWindows gave.
        unsafe {
            if !own_process(hwnd) || ours(hwnd) || wm::IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let mut r: RECT = std::mem::zeroed();
            wm::GetClientRect(hwnd, &mut r);
            let area = i64::from(r.right - r.left) * i64::from(r.bottom - r.top);
            if area > best.1 {
                *best = (hwnd, area);
            }
        }
        1
    }
    let mut best: (HWND, i64) = (std::ptr::null_mut(), 0);
    // SAFETY: the callback reads `best` only during the call.
    unsafe { wm::EnumWindows(Some(each), &mut best as *mut _ as LPARAM) };
    (best.1 > 0).then_some(best.0)
}

/// The game window's client area on the screen: left, top, width, height.
fn game_area() -> Option<(i32, i32, u32, u32)> {
    let hwnd = game_window()?;
    // SAFETY: plain queries of the game's window.
    unsafe {
        let mut r: RECT = std::mem::zeroed();
        wm::GetClientRect(hwnd, &mut r);
        let mut p = POINT { x: 0, y: 0 };
        ClientToScreen(hwnd, &mut p);
        let (w, h) = (
            (r.right - r.left).max(0) as u32,
            (r.bottom - r.top).max(0) as u32,
        );
        (w > 0 && h > 0).then_some((p.x, p.y, w, h))
    }
}

/// Whether the game (or a window of ours) is in front.
fn game_in_front() -> bool {
    // SAFETY: a plain query.
    let front = unsafe { wm::GetForegroundWindow() };
    !front.is_null() && own_process(front)
}

// ------------------------------------------------------------ painting

/// Puts `pixels` (premultiplied BGRA, `w` x `h`) on `hwnd` at `(x, y)`.
fn put(hwnd: HWND, x: i32, y: i32, w: u32, h: u32, pixels: &[u32]) {
    // SAFETY: GDI objects made and freed here; the DIB holds `w * h` pixels.
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(
            dc,
            &info,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if !bitmap.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u32>(), (w * h) as usize);
            let old = SelectObject(dc, bitmap);
            let at = POINT { x, y };
            let size = SIZE {
                cx: w as i32,
                cy: h as i32,
            };
            let from = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            wm::UpdateLayeredWindow(
                hwnd,
                screen,
                &at,
                &size,
                dc,
                &from,
                0,
                &blend,
                wm::ULW_ALPHA,
            );
            SelectObject(dc, old);
            DeleteObject(bitmap);
            wm::SetWindowPos(
                hwnd,
                wm::HWND_TOPMOST,
                0,
                0,
                0,
                0,
                wm::SWP_NOMOVE | wm::SWP_NOSIZE | wm::SWP_NOACTIVATE | wm::SWP_SHOWWINDOW,
            );
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

/// An image's pixel at `i` as premultiplied BGRA: opaque where its mask
/// has it, clear elsewhere.
fn bgra(image: &Image, i: usize) -> u32 {
    if image.mask.as_ref().is_some_and(|m| !m[i]) {
        return 0;
    }
    let [r, g, b] = image.pixels[i];
    0xFF00_0000 | u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}

fn hide(hwnd: HWND) {
    // SAFETY: a window of ours.
    unsafe { wm::ShowWindow(hwnd, wm::SW_HIDE) };
}

fn repaint_toast(hwnd: HWND) {
    let (painter, anchor, slide) = {
        let shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        (shown.toast.clone(), shown.anchor, shown.slide)
    };
    let (Some(painter), true, Some((left, top, w, h))) = (painter, game_in_front(), game_area())
    else {
        return hide(hwnd);
    };
    let Some(image) = painter(w, h) else {
        return hide(hwnd);
    };
    let inset = (28 * h).div_ceil(1080);
    if image.width + inset > w || image.height + inset > h {
        return hide(hwnd);
    }
    let (right, middle) = (w - image.width - inset, (w - image.width) / 2);
    let (y0, bottom) = (inset, h - image.height - inset);
    let (x, y) = match anchor {
        1 => (middle, y0),
        2 => (middle, bottom),
        3 => (right, bottom),
        _ => (right, y0),
    };
    // The slide (0 shown, `FULL_SLIDE` gone): in from the right at the
    // right, from above at the top middle, from below at the bottom middle.
    const FULL_SLIDE: i64 = 1120;
    let slide = i64::from(slide).min(FULL_SLIDE);
    let off = |span: u32| (i64::from(span) * slide + FULL_SLIDE - 1) / FULL_SLIDE;
    let (x, y) = (i64::from(x), i64::from(y));
    let (x, y) = match anchor {
        1 => (x, y - off(image.height + inset)),
        2 => (x, y + off(image.height + inset)),
        _ => (x + slide, y),
    };
    // What of it is inside the game.
    let (x0, y0) = (x.max(0), y.max(0));
    let x1 = (x + i64::from(image.width)).min(i64::from(w));
    let y1 = (y + i64::from(image.height)).min(i64::from(h));
    if x1 <= x0 || y1 <= y0 {
        return hide(hwnd);
    }
    let (shown_w, shown_h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    let (from_col, from_row) = ((x0 - x) as u32, (y0 - y) as u32);
    let mut pixels = Vec::with_capacity((shown_w * shown_h) as usize);
    for row in from_row..from_row + shown_h {
        for col in from_col..from_col + shown_w {
            pixels.push(bgra(&image, (row * image.width + col) as usize));
        }
    }
    put(
        hwnd,
        left + x0 as i32,
        top + y0 as i32,
        shown_w,
        shown_h,
        &pixels,
    );
}

fn repaint_board(hwnd: HWND) {
    let painter = SHOWN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .board
        .clone();
    let (Some(painter), true, Some((left, top, w, h))) = (painter, game_in_front(), game_area())
    else {
        return hide(hwnd);
    };
    let Some(image) = painter(w, h) else {
        return hide(hwnd);
    };
    // The whole game area, the page in its middle: a click maps to the page
    // as it would on the game's own window.
    let (x0, y0) = (
        w.saturating_sub(image.width) / 2,
        h.saturating_sub(image.height) / 2,
    );
    let mut pixels = vec![0u32; (w * h) as usize];
    for row in 0..image.height.min(h) {
        for col in 0..image.width.min(w) {
            pixels[((y0 + row) * w + x0 + col) as usize] =
                bgra(&image, (row * image.width + col) as usize);
        }
    }
    put(hwnd, left, top, w, h, &pixels);
}

// ------------------------------------------------------------ the keyboard

/// Keys held now, by virtual-key code (as the hook saw them).
static HELD: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];

fn held(vk: u16) -> bool {
    HELD[usize::from(vk as u8)].load(Ordering::Relaxed)
}

/// The character a key types, as the game's keyboard layout has it.
fn typed(vk: u32, scan: u32) -> Option<u16> {
    let mut state = [0u8; 256];
    for (i, s) in state.iter_mut().enumerate() {
        if HELD[i].load(Ordering::Relaxed) {
            *s = 0x80;
        }
    }
    let altgr = held(VK_RMENU);
    for (on, vk) in [
        (held(0xA0) || held(0xA1) || held(VK_SHIFT), VK_SHIFT),
        (held(0xA2) || held(0xA3) || altgr, VK_CONTROL),
        (held(VK_LMENU) || altgr, VK_MENU),
    ] {
        if on {
            state[usize::from(vk as u8)] = 0x80;
        }
    }
    // SAFETY: a plain query of the toggle.
    if unsafe { GetKeyState(i32::from(VK_CAPITAL)) } & 1 != 0 {
        state[usize::from(VK_CAPITAL as u8)] = 0x01;
    }
    let mut out = [0u16; 4];
    // SAFETY: the foreground window's layout; buffers of their stated size;
    // flag 4 leaves the keyboard's dead-key state alone.
    let n = unsafe {
        let front = wm::GetForegroundWindow();
        let layout = GetKeyboardLayout(wm::GetWindowThreadProcessId(front, std::ptr::null_mut()));
        ToUnicodeEx(
            vk,
            scan,
            state.as_ptr(),
            out.as_mut_ptr(),
            out.len() as i32,
            4,
            layout,
        )
    };
    (n == 1).then_some(out[0])
}

unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == wm::HC_ACTION as i32 && game_in_front() && !crate::built_in() {
        // SAFETY: for HC_ACTION, `lparam` is the key's KBDLLHOOKSTRUCT.
        let k = unsafe { &*(lparam as *const wm::KBDLLHOOKSTRUCT) };
        let vk = k.vkCode as u8;
        let down = matches!(wparam as u32, wm::WM_KEYDOWN | wm::WM_SYSKEYDOWN);
        let was = HELD[usize::from(vk)].swap(down, Ordering::Relaxed);
        let alt_alone = held(VK_LMENU) && !held(VK_RMENU);
        if page::page_key() == Some(vk) {
            if down && !was {
                LAST_INPUT.store(1, Ordering::Relaxed);
                post(&BOARD_WINDOW, PAGE_KEY);
            }
            return 1;
        }
        if page::reveal_key() == Some(vk) && !(0x30..=0x5A).contains(&vk) {
            if down && !was {
                post(&BOARD_WINDOW, REVEAL_KEY);
            }
            return 1;
        }
        // While the page shows, every key is the page's (Alt+Tab and the
        // like are left alone).
        if page::board_open() && !alt_alone && !matches!(vk, 0x5B | 0x5C) {
            if down {
                LAST_INPUT.store(1, Ordering::Relaxed);
                // Delete types nothing: it is sent as DEL (clears a
                // selected search).
                let ch = if vk == 0x2E {
                    Some(0x7F)
                } else {
                    typed(k.vkCode, k.scanCode)
                };
                if let Some(ch) = ch {
                    post_with(&BOARD_WINDOW, TYPED, ch as WPARAM);
                }
            }
            return 1;
        }
    }
    // SAFETY: passing the event on, as every hook must.
    unsafe { wm::CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

// ------------------------------------------------------------ the pad

type GetState = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

/// `XInputGetStateEx` (`xinput1_4.dll`'s ordinal 100, with the guide button),
/// or `XInputGetState`.
fn get_state() -> Option<GetState> {
    static FOUND: std::sync::OnceLock<Option<GetState>> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
        let name: Vec<u16> = "xinput1_4.dll\0".encode_utf16().collect();
        // SAFETY: a system DLL, and exports whose signature is XInputGetState's.
        unsafe {
            let module = LoadLibraryW(name.as_ptr());
            if module.is_null() {
                return None;
            }
            GetProcAddress(module, 100 as *const u8)
                .or_else(|| GetProcAddress(module, c"XInputGetState".as_ptr().cast()))
                .map(|f| std::mem::transmute::<_, GetState>(f))
        }
    })
}

const GUIDE: u16 = crate::ps::GUIDE;

/// The pad: a PlayStation pad's if one is read (`ps`), else XInput's; and
/// whether it is a PlayStation pad.
fn pad() -> Option<(XINPUT_GAMEPAD, bool)> {
    if let Some(ps) = crate::ps::state() {
        return Some((ps, true));
    }
    let get = get_state()?;
    (0..4).find_map(|slot| {
        // SAFETY: room for the state.
        let mut state: XINPUT_STATE = unsafe { std::mem::zeroed() };
        (unsafe { get(slot, &mut state) } == 0).then_some((state.Gamepad, false))
    })
}

/// A tick of the page's input: the pad, and the keys held.
fn tick() {
    static WAS_DOWN: AtomicBool = AtomicBool::new(false);
    static WAS_MOVED: AtomicBool = AtomicBool::new(false);
    static LAST_BUTTONS: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
    let state = pad();
    let buttons = state.map_or(0, |(g, _)| g.wButtons);
    if buttons & GUIDE != 0 {
        page::pad_button_held();
    }
    // A stick or a trigger moved past its dead zone counts as the pad used,
    // as a button does (on going over, so a drifting stick does not take
    // the prompts back from the keyboard).
    let moved = state.is_some_and(|(g, _)| {
        [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY]
            .iter()
            .any(|&v| i32::from(v).abs() > 12_000)
            || g.bLeftTrigger > 64
            || g.bRightTrigger > 64
    });
    let pressed = buttons != LAST_BUTTONS.swap(buttons, Ordering::Relaxed) && buttons != 0;
    if pressed || (moved && !WAS_MOVED.swap(true, Ordering::Relaxed)) {
        let playstation = state.is_some_and(|(_, ps)| ps);
        LAST_INPUT.store(if playstation { 3 } else { 2 }, Ordering::Relaxed);
    }
    if !moved {
        WAS_MOVED.store(false, Ordering::Relaxed);
    }
    let down = page::pad_button_down();
    if WAS_DOWN.swap(down, Ordering::Relaxed) != down && down && game_in_front() {
        page::page_key_pressed();
    }
    if !page::board_open() {
        return;
    }
    let searching = page::board_searching();
    let keys = [
        (0x26u16, page::NAV_UP),
        (0x28, page::NAV_DOWN),
        (0x21, page::NAV_PAGE_UP),
        (0x22, page::NAV_PAGE_DOWN),
        (0x0D, page::NAV_CONFIRM),
        (0x20, page::NAV_CONFIRM),
        (0x1B, page::NAV_BACK),
        (0x09, page::NAV_FILTER),
    ];
    let mut bits = keys
        .iter()
        .filter(|(vk, _)| !(searching && *vk == 0x20) && held(*vk))
        .fold(0, |all, (_, nav)| all | nav);
    if let Some((g, _)) = state {
        for (button, nav) in [
            (XINPUT_GAMEPAD_DPAD_UP, page::NAV_UP),
            (XINPUT_GAMEPAD_DPAD_DOWN, page::NAV_DOWN),
            (XINPUT_GAMEPAD_DPAD_LEFT, page::NAV_LEFT),
            (XINPUT_GAMEPAD_DPAD_RIGHT, page::NAV_RIGHT),
            (XINPUT_GAMEPAD_LEFT_SHOULDER, page::NAV_FILTER_BACK),
            (XINPUT_GAMEPAD_RIGHT_SHOULDER, page::NAV_FILTER),
            (XINPUT_GAMEPAD_A, page::NAV_CONFIRM),
            (XINPUT_GAMEPAD_B, page::NAV_BACK),
            (XINPUT_GAMEPAD_X, page::NAV_ERASE),
            (XINPUT_GAMEPAD_Y, page::NAV_SEARCH),
            (XINPUT_GAMEPAD_LEFT_THUMB, page::NAV_CAPS),
            (XINPUT_GAMEPAD_START, page::NAV_MENU),
        ] {
            if g.wButtons & button != 0 {
                bits |= nav;
            }
        }
        let stick = |v: i16| f32::from(v) / 32767.0;
        for (on, nav) in [
            (stick(g.sThumbLY) > 0.5, page::NAV_UP),
            (stick(g.sThumbLY) < -0.5, page::NAV_DOWN),
            (stick(g.sThumbLX) < -0.5, page::NAV_LEFT),
            (stick(g.sThumbLX) > 0.5, page::NAV_RIGHT),
            (g.bLeftTrigger > 128, page::NAV_PAGE_UP),
            (g.bRightTrigger > 128, page::NAV_PAGE_DOWN),
        ] {
            if on {
                bits |= nav;
            }
        }
    }
    page::board_input(bits);
}

// ------------------------------------------------------------ the windows

unsafe extern "system" fn toast_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        REPAINT_TOAST => {
            repaint_toast(hwnd);
            0
        }
        wm::WM_MOUSEACTIVATE => wm::MA_NOACTIVATE as LRESULT,
        wm::WM_NCHITTEST => wm::HTTRANSPARENT as LRESULT,
        // SAFETY: the default handling of a window of ours.
        _ => unsafe { wm::DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// The game area the windows were last put on, and whether the game was in
/// front, to repaint when either changes.
static PLACED: Mutex<Option<((i32, i32, u32, u32), bool)>> = Mutex::new(None);

unsafe extern "system" fn board_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        REPAINT_BOARD => {
            repaint_board(hwnd);
            return 0;
        }
        PAGE_KEY => {
            page::page_key_pressed();
            return 0;
        }
        REVEAL_KEY => {
            page::reveal_key_pressed();
            return 0;
        }
        TYPED => {
            page::window_message(hwnd, wm::WM_CHAR, wparam, 0);
            return 0;
        }
        wm::WM_TIMER => {
            tick();
            let now = (game_area().unwrap_or_default(), game_in_front());
            let mut placed = PLACED.lock().unwrap_or_else(PoisonError::into_inner);
            if placed.is_none_or(|p| p != now) {
                *placed = Some(now);
                drop(placed);
                repaint_board(hwnd);
                post(&TOAST_WINDOW, REPAINT_TOAST);
            }
            return 0;
        }
        wm::WM_MOUSEACTIVATE => return wm::MA_NOACTIVATE as LRESULT,
        _ => {}
    }
    if message != wm::WM_CHAR
        && let Some(r) = page::window_message(hwnd, message, wparam, lparam)
    {
        if matches!(message, wm::WM_MOUSEMOVE | wm::WM_LBUTTONDOWN) {
            LAST_INPUT.store(1, Ordering::Relaxed);
        }
        return r;
    }
    // SAFETY: the default handling of a window of ours.
    unsafe { wm::DefWindowProcW(hwnd, message, wparam, lparam) }
}

fn window(class: &str, proc: wm::WNDPROC, click_through: bool) -> HWND {
    let name: Vec<u16> = class.encode_utf16().chain([0]).collect();
    // SAFETY: a class and a window of ours, with NUL-terminated names.
    unsafe {
        let instance =
            windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let class_info = wm::WNDCLASSW {
            lpfnWndProc: proc,
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hCursor: wm::LoadCursorW(std::ptr::null_mut(), wm::IDC_ARROW),
            ..std::mem::zeroed()
        };
        wm::RegisterClassW(&class_info);
        let mut ex =
            wm::WS_EX_LAYERED | wm::WS_EX_TOPMOST | wm::WS_EX_TOOLWINDOW | wm::WS_EX_NOACTIVATE;
        if click_through {
            ex |= wm::WS_EX_TRANSPARENT;
        }
        wm::CreateWindowExW(
            ex,
            name.as_ptr(),
            name.as_ptr(),
            wm::WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    }
}

/// Makes the windows and runs their thread: the keyboard hook, a tick
/// every 16 ms, and the repaints the achievements ask for.
pub fn run() {
    std::thread::spawn(|| {
        let toast = window("LocalAchievementsNotice", Some(toast_proc), true);
        let board = window("LocalAchievementsPage", Some(board_proc), false);
        if toast.is_null() || board.is_null() {
            tracing::warn!("the windows could not be made; nothing will show");
            return;
        }
        TOAST_WINDOW.store(toast as isize, Ordering::Relaxed);
        BOARD_WINDOW.store(board as isize, Ordering::Relaxed);
        // The keyboard hook on a thread of its own that does nothing else,
        // so that it always answers in time.
        std::thread::spawn(|| {
            // SAFETY: a hook procedure of this module, run by this thread's
            // message loop below.
            unsafe {
                let module =
                    windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
                if wm::SetWindowsHookExW(wm::WH_KEYBOARD_LL, Some(keyboard), module, 0).is_null() {
                    tracing::warn!(
                        "the keyboard hook could not be set; the page's key will not work"
                    );
                    return;
                }
                let mut msg: wm::MSG = std::mem::zeroed();
                while wm::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    wm::DispatchMessageW(&msg);
                }
            }
        });
        // SAFETY: a timer on our window, run by this thread's message loop
        // below.
        unsafe {
            wm::SetTimer(board, 1, 16, None);
            let mut msg: wm::MSG = std::mem::zeroed();
            while wm::GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                wm::TranslateMessage(&msg);
                wm::DispatchMessageW(&msg);
            }
        }
    });
}
