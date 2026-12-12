//! Holding the game's input while the list is open: the pad at rest and no
//! keys, as the game reads them, until what was held is let go after it
//! closes.
//!
//! The game reads its pad and keyboard through GameInput (`gameinput.dll`,
//! imported by ordinal 1). Its import is found in the game's own image (the
//! one holding the achievements stub), the input object made with it, and a
//! reading taken: the readings' table of methods is shared, and three of
//! its slots (the keys' count, the keys, the pad's state) get ours in front.
//! They are the slots of the game's GameInput interface, so this holds on
//! any runtime that gives the game that interface. Nothing else changes;
//! where anything does not look as expected, nothing is touched.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Memory::{
    MEMORY_BASIC_INFORMATION, PAGE_READWRITE, VirtualProtect, VirtualQuery,
};

/// The readings' slots: the keys' count, the keys, the pad's state.
const KEY_COUNT: usize = 0x70 / 8;
const KEY_STATE: usize = 0x78 / 8;
const PAD_STATE: usize = 0xb0 / 8;
/// The input object's: `GetCurrentReading`, and both objects' `Release`.
const CURRENT_READING: usize = 0x20 / 8;
const RELEASE: usize = 0x10 / 8;
/// GameInput's kinds: the keyboard, the gamepad.
const KIND_KEYBOARD: u32 = 0x10;
const KIND_GAMEPAD: u32 = 0x4_0000;
/// A pad's state: its buttons, then two triggers and four stick axes.
const PAD_BYTES: usize = 4 + 6 * 4;
/// The longest the input stays held after the list closes.
const DRAIN: Duration = Duration::from_millis(1500);

type Create = unsafe extern "system" fn(*mut *const c_void) -> i32;
type Current =
    unsafe extern "system" fn(*const c_void, u32, *const c_void, *mut *const c_void) -> i32;
type Release = unsafe extern "system" fn(*const c_void) -> u32;
type KeyCount = unsafe extern "system" fn(*const c_void) -> u32;
type KeyState = unsafe extern "system" fn(*const c_void, u32, *mut c_void) -> u32;
type PadState = unsafe extern "system" fn(*const c_void, *mut u8) -> bool;

static ORIGINAL_COUNT: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_KEYS: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_PAD: AtomicUsize = AtomicUsize::new(0);

/// Whether the pad, and the keys, are still held since the list closed.
static PAD_HELD: AtomicBool = AtomicBool::new(false);
static KEYS_HELD: AtomicBool = AtomicBool::new(false);
/// When the list was last seen open, in ms since `epoch()`.
static OPEN_AT: AtomicU64 = AtomicU64::new(0);

fn epoch() -> Instant {
    static AT: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *AT.get_or_init(Instant::now)
}

/// Whether a kind's input is held now; `held` is that kind's flag, cleared
/// by the caller when it sees that kind at rest.
fn holding(held: &AtomicBool) -> bool {
    let now = epoch().elapsed().as_millis() as u64;
    if larp_achievements::board_open_now() {
        OPEN_AT.store(now, Ordering::Relaxed);
        PAD_HELD.store(true, Ordering::Relaxed);
        KEYS_HELD.store(true, Ordering::Relaxed);
        return true;
    }
    if !held.load(Ordering::Relaxed) {
        return false;
    }
    if now.saturating_sub(OPEN_AT.load(Ordering::Relaxed)) > DRAIN.as_millis() as u64 {
        held.store(false, Ordering::Relaxed);
        return false;
    }
    true
}

unsafe extern "system" fn key_count(this: *const c_void) -> u32 {
    // SAFETY: the slot's own method, called as the game called it.
    let count = unsafe {
        std::mem::transmute::<usize, KeyCount>(ORIGINAL_COUNT.load(Ordering::Acquire))(this)
    };
    if holding(&KEYS_HELD) {
        if count == 0 && !larp_achievements::board_open_now() {
            KEYS_HELD.store(false, Ordering::Relaxed);
        }
        return 0;
    }
    count
}

unsafe extern "system" fn key_state(this: *const c_void, count: u32, out: *mut c_void) -> u32 {
    if holding(&KEYS_HELD) {
        return 0;
    }
    // SAFETY: as above.
    unsafe {
        std::mem::transmute::<usize, KeyState>(ORIGINAL_KEYS.load(Ordering::Acquire))(
            this, count, out,
        )
    }
}

unsafe extern "system" fn pad_state(this: *const c_void, out: *mut u8) -> bool {
    // SAFETY: as above.
    let ok = unsafe {
        std::mem::transmute::<usize, PadState>(ORIGINAL_PAD.load(Ordering::Acquire))(this, out)
    };
    if ok && !out.is_null() && holding(&PAD_HELD) {
        // SAFETY: the game passes room for a pad's state, just written.
        let state = unsafe { std::slice::from_raw_parts_mut(out, PAD_BYTES) };
        if !larp_achievements::board_open_now() && at_rest(state) {
            PAD_HELD.store(false, Ordering::Relaxed);
        }
        state.fill(0);
    }
    ok
}

/// Whether a pad's state has nothing pressed and its sticks and triggers
/// near rest.
fn at_rest(state: &[u8]) -> bool {
    let buttons = u32::from_le_bytes(state[..4].try_into().unwrap_or_default());
    buttons == 0
        && state[4..]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap_or_default()).abs())
            .all(|v| v < 0.25)
}

fn read_u32(at: usize) -> Option<u32> {
    let mut b = [0u8; 4];
    read_into(at, &mut b).then(|| u32::from_le_bytes(b))
}

fn read_u64(at: usize) -> Option<u64> {
    let mut b = [0u8; 8];
    read_into(at, &mut b).then(|| u64::from_le_bytes(b))
}

fn read_into(at: usize, buf: &mut [u8]) -> bool {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut got = 0usize;
    // SAFETY: reads this process's memory into `buf`; an unreadable page
    // fails the call instead of faulting.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            at as *const c_void,
            buf.as_mut_ptr().cast(),
            buf.len(),
            &mut got,
        )
    };
    ok != 0 && got == buf.len()
}

/// The base of the image holding `address`, if it starts with a PE header.
fn image_of(address: usize) -> Option<usize> {
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a query of this process's address space into `info`.
    let got = unsafe {
        VirtualQuery(
            address as *const c_void,
            &mut info,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    let base = info.AllocationBase as usize;
    (got != 0 && base != 0).then_some(())?;
    let mut mz = [0u8; 2];
    (read_into(base, &mut mz) && mz == *b"MZ").then_some(())?;
    let pe = base + read_u32(base + 0x3c)? as usize;
    (read_u32(pe)? == 0x4550).then_some(base)
}

/// Whether `address` is in committed, executable memory.
fn executable(address: usize) -> bool {
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, PAGE_EXECUTE, PAGE_EXECUTE_READ, PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY,
    };
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: a query of this process's address space into `info`.
    let got = unsafe {
        VirtualQuery(
            address as *const c_void,
            &mut info,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    };
    got != 0
        && info.State == MEM_COMMIT
        && info.Protect
            & (PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY)
            != 0
}

/// The slot of the image's import table holding `dll`'s first import.
fn import_slot(base: usize, dll: &str) -> Option<usize> {
    let pe = base + read_u32(base + 0x3c)? as usize;
    let size = read_u32(pe + 24 + 56)? as usize;
    // The optional header's data directories, the second being imports.
    let imports = read_u32(pe + 24 + 112 + 8)? as usize;
    if imports == 0 || imports >= size {
        return None;
    }
    // A descriptor's module name, if it is one ("GameInput.dll").
    let name_of = |at: usize| -> Option<Vec<u8>> {
        let name = read_u32(at + 12)? as usize;
        if name == 0 || name >= size {
            return None;
        }
        let mut text = [0u8; 64];
        read_into(base + name, &mut text);
        let end = text.iter().position(|&b| b == 0)?;
        let text = &text[..end];
        let plausible = end > 4
            && text.iter().all(|b| b.is_ascii_graphic())
            && text[end - 4..].eq_ignore_ascii_case(b".dll");
        plausible.then(|| text.to_vec())
    };
    let slot_of = |at: usize| Some(base + read_u32(at + 16)? as usize);
    // Forward to the terminator, as the game was built.
    for i in 0..4096 {
        let at = base + imports + i * 20;
        let Some(name) = name_of(at) else {
            break;
        };
        if name.eq_ignore_ascii_case(dll.as_bytes()) {
            return slot_of(at);
        }
    }
    // VODKA points the directory at its terminator (it binds the imports
    // itself): the descriptors are still there, just before it.
    for i in 1..4096 {
        let Some(at) = imports.checked_sub(i * 20).map(|rva| base + rva) else {
            break;
        };
        let Some(name) = name_of(at) else {
            break;
        };
        if name.eq_ignore_ascii_case(dll.as_bytes()) {
            return slot_of(at);
        }
    }
    None
}

/// Puts `ours` in `table`'s slot `slot`, keeping what was there in
/// `original`.
///
/// # Safety
/// `table` must be a table of methods, with at least `slot + 1` slots.
unsafe fn put(table: usize, slot: usize, ours: usize, original: &AtomicUsize) -> bool {
    let at = table + slot * 8;
    let Some(was) = read_u64(at) else {
        return false;
    };
    original.store(was as usize, Ordering::Release);
    let mut old = 0;
    // SAFETY: the slot is the table's; made writable just for the store.
    unsafe {
        if VirtualProtect(at as *const c_void, 8, PAGE_READWRITE, &mut old) == 0 {
            return false;
        }
        (*(at as *const AtomicUsize)).store(ours, Ordering::Release);
        VirtualProtect(at as *const c_void, 8, old, &mut old);
    }
    true
}

/// Holds the game's input while the list is open, once the game (whose
/// image holds `stub`) has GameInput bound; tries for a while on its own
/// thread.
pub fn hold(stub: usize) {
    std::thread::spawn(move || {
        let since = Instant::now();
        let mut last = "";
        loop {
            match try_hold(stub) {
                Ok(()) => {
                    tracing::info!("the game's pad and keys are held while the list is open");
                    return;
                }
                Err(why) if since.elapsed() > Duration::from_secs(10 * 60) => {
                    tracing::warn!("the game's input is not held while the list is open: {why}");
                    return;
                }
                Err(why) => {
                    if why != last {
                        tracing::info!("the game's input is not held yet: {why}");
                        last = why;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            }
        }
    });
}

fn try_hold(stub: usize) -> Result<(), &'static str> {
    let base = image_of(stub).ok_or("the game's image not found")?;
    let slot = import_slot(base, "gameinput.dll").ok_or("no GameInput import")?;
    let create = read_u64(slot).ok_or("its import not readable")? as usize;
    // Unbound, it still holds the ordinal (high bit) or nothing.
    if create == 0 || create >> 63 != 0 || !executable(create) || image_of(create) == Some(base) {
        return Err("GameInput not bound yet");
    }
    // SAFETY: the game's own `GameInputCreate`, as it calls it.
    let create: Create = unsafe { std::mem::transmute(create) };
    let mut input = std::ptr::null();
    if unsafe { create(&mut input) } < 0 || input.is_null() {
        return Err("no input object");
    }
    let input_table = read_u64(input as usize).ok_or("no input table")? as usize;
    let method = |table: usize, slot: usize| read_u64(table + slot * 8).map(|f| f as usize);
    let current: Current = unsafe {
        std::mem::transmute(method(input_table, CURRENT_READING).ok_or("no reading method")?)
    };
    let release_input: Release =
        unsafe { std::mem::transmute(method(input_table, RELEASE).ok_or("no release")?) };
    let mut reading = std::ptr::null();
    for kind in [KIND_GAMEPAD, KIND_KEYBOARD] {
        // SAFETY: the input object's own method, with room for the reading.
        if unsafe { current(input, kind, std::ptr::null(), &mut reading) } >= 0
            && !reading.is_null()
        {
            break;
        }
        reading = std::ptr::null();
    }
    let result = if reading.is_null() {
        Err("no reading yet")
    } else {
        let table = read_u64(reading as usize).ok_or("no reading table")? as usize;
        let release: Release =
            unsafe { std::mem::transmute(method(table, RELEASE).ok_or("no release")?) };
        // SAFETY: the readings' table, of at least 25 slots (to 0xc0).
        let done = unsafe {
            put(
                table,
                KEY_COUNT,
                key_count as *const () as usize,
                &ORIGINAL_COUNT,
            ) && put(
                table,
                KEY_STATE,
                key_state as *const () as usize,
                &ORIGINAL_KEYS,
            ) && put(
                table,
                PAD_STATE,
                pad_state as *const () as usize,
                &ORIGINAL_PAD,
            )
        };
        // SAFETY: the reference handed to us.
        unsafe { release(reading) };
        if done {
            Ok(())
        } else {
            Err("the readings' table not writable")
        }
    };
    // SAFETY: the reference `GameInputCreate` handed to us.
    unsafe { release_input(input) };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pad_at_rest_is_seen() {
        let mut state = [0u8; PAD_BYTES];
        assert!(at_rest(&state));
        state[4..8].copy_from_slice(&0.1f32.to_le_bytes());
        assert!(at_rest(&state));
        state[8..12].copy_from_slice(&(-0.9f32).to_le_bytes());
        assert!(!at_rest(&state));
        let mut state = [0u8; PAD_BYTES];
        state[0] = 0x10;
        assert!(!at_rest(&state));
    }

    /// The game's GameInput import, read from the game's file
    /// (`LOCAL_ACHIEVEMENTS_GAME`) mapped by hand.
    #[test]
    fn finds_the_game_input_import() {
        let Some(path) = std::env::var_os("LOCAL_ACHIEVEMENTS_GAME") else {
            return;
        };
        let file = std::fs::read(path).unwrap();
        let u32_at = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap());
        let pe = u32_at(0x3c) as usize;
        let sections = usize::from(u16::from_le_bytes([file[pe + 6], file[pe + 7]]));
        let optional = usize::from(u16::from_le_bytes([file[pe + 20], file[pe + 21]]));
        let image_size = u32_at(pe + 24 + 56) as usize;
        let headers = u32_at(pe + 24 + 60) as usize;
        let mut image = vec![0u8; image_size];
        image[..headers].copy_from_slice(&file[..headers]);
        for i in 0..sections {
            let s = pe + 24 + optional + i * 40;
            let (va, raw_size, raw) = (
                u32_at(s + 12) as usize,
                u32_at(s + 16) as usize,
                u32_at(s + 20) as usize,
            );
            let n = raw_size.min(image_size - va);
            image[va..va + n].copy_from_slice(&file[raw..raw + n]);
        }
        let base = image.as_ptr() as usize;
        let slot = import_slot(base, "GameInput.dll").expect("an import");
        // Ordinal 1, unbound.
        assert_eq!(read_u64(slot), Some(0x8000_0000_0000_0001));
        // As VODKA maps it: the directory at its terminator.
        let dir = pe + 24 + 112 + 8;
        let imports = u32::from_le_bytes(image[dir..dir + 4].try_into().unwrap()) as usize;
        let count = (0..)
            .take_while(|i| image[imports + i * 20 + 12..imports + i * 20 + 16] != [0; 4])
            .count();
        let terminator = (imports + count * 20) as u32;
        image[dir..dir + 4].copy_from_slice(&terminator.to_le_bytes());
        assert_eq!(
            import_slot(image.as_ptr() as usize, "gameinput.dll"),
            Some(slot)
        );
    }
}
