//! Finding the title's `XUserGetTokenAndSignatureAsync` (the GDK's stub
//! linked into the title, which asks the runtime for a request's token) in
//! the process's memory, and putting ours in front of it.
//!
//! Before each achievements progress update the title asks for that
//! request's token, handing over its method, URL and body: the body carries
//! the progress. Ours reads it (`larp_achievements::noted_update`) and then
//! calls the stub as it was, so the title, and whatever runtime the
//! emulator gives it, see no difference. It is the title's code, not the
//! emulator's, so this works on any build that runs the title (VODKA,
//! LarpCity's NVIDIA, AMD and Arc builds...).
//!
//! The stub is found by its bytes, not its address: they are the GDK's,
//! and stay the same while the title is built with the same GDK. Its first
//! `lea` must point at the user API's provider GUID, and exactly one place
//! may match; otherwise nothing is touched.

use std::ffi::{CStr, c_char, c_void};
use std::sync::atomic::{AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::{FlushInstructionCache, ReadProcessMemory};
use windows_sys::Win32::System::Memory::{
    MEM_COMMIT, MEM_RESERVE, MEMORY_BASIC_INFORMATION, PAGE_EXECUTE, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_NOACCESS, VirtualAlloc,
    VirtualProtect, VirtualQuery,
};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// The stub's first instructions, as GDK 2023-2025 builds them (GTA VI
/// Series 1.0.2.1 has it at RVA 0x55de6fc); `None` where an address or a
/// branch distance lies.
const PATTERN: &str = "48 8b c4 41 56 48 83 ec 70 48 c7 40 f0 fe ff ff ff 48 89 58 08 \
    48 89 68 10 48 89 70 18 48 89 78 20 49 8b f9 49 8b f0 8b ea 4c 8b f1 48 83 60 e8 00 \
    4c 8d 40 e8 48 8d 0d ?? ?? ?? ?? 48 8b d1 e8 ?? ?? ?? ?? 8b d8 85 c0 78 ?? 48 8b 4c 24 60 \
    48 8b 01 48 8b 94 24 c0 00 00 00 48 89 54 24 48 48 8b 94 24 b8 00 00 00 48 89 54 24 40 \
    48 8b 94 24 b0 00 00 00 48 89 54 24 38 48 8b 94 24 a8 00 00 00 48 89 54 24 30 \
    48 8b 94 24 a0 00 00 00 48 89 54 24 28 48 89 7c 24 20 4c 8b ce 44 8b c5 49 8b d6 \
    48 8b 80 b8 00 00 00";

/// Where the `lea rcx, [provider]`'s displacement lies in the stub.
const PROVIDER_DISP: usize = 0x38;

/// The user API's provider GUID, as the title keeps it.
const PROVIDER: [u8; 16] = [
    0x77, 0xd1, 0xac, 0x01, 0xf9, 0x91, 0x63, 0x47, 0xa3, 0x8e, 0xcc, 0xbb, 0x55, 0xce, 0x32, 0xe0,
];

/// The stub's first three instructions (`mov rax, rsp; push r14; sub rsp,
/// 0x70`): moved to run before the jump back, they hold nothing relative.
const DISPLACED: usize = 9;

fn pattern() -> Vec<Option<u8>> {
    PATTERN
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16).ok())
        .collect()
}

/// Reads `len` bytes at `at` of this process, or None where they are not
/// readable (memory can change while it is searched).
fn read(at: usize, len: usize) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; len];
    let mut got = 0usize;
    // SAFETY: reads this process's memory into a buffer of `len` bytes; an
    // unreadable page fails the call instead of faulting.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            at as *const c_void,
            buf.as_mut_ptr().cast(),
            len,
            &mut got,
        )
    };
    (ok != 0 && got == len).then_some(buf)
}

/// The stubs found in executable memory, by their address.
pub fn find() -> Vec<usize> {
    let pattern = pattern();
    let first: Vec<u8> = pattern
        .iter()
        .take(DISPLACED)
        .map(|b| b.unwrap_or(0))
        .collect();
    let mut found = Vec::new();
    let mut at = 0x10000usize;
    let mut info: MEMORY_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
    let executable =
        PAGE_EXECUTE | PAGE_EXECUTE_READ | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;
    // SAFETY: queries of this process's address space into `info`.
    while unsafe {
        VirtualQuery(
            at as *const c_void,
            &mut info,
            size_of::<MEMORY_BASIC_INFORMATION>(),
        )
    } != 0
    {
        let base = info.BaseAddress as usize;
        let size = info.RegionSize;
        let next = base.saturating_add(size);
        if next <= at {
            break;
        }
        at = next;
        if info.State != MEM_COMMIT
            || info.Protect & executable == 0
            || info.Protect & (PAGE_GUARD | PAGE_NOACCESS) != 0
            || base == own_module_base()
        {
            continue;
        }
        // In pieces, each overlapping the next by a pattern's length.
        const PIECE: usize = 8 << 20;
        let mut offset = 0;
        while offset < size {
            let len = (size - offset).min(PIECE + pattern.len());
            let Some(bytes) = read(base + offset, len) else {
                break;
            };
            let mut i = 0;
            while i + pattern.len() <= bytes.len() {
                if bytes[i..i + DISPLACED] == first[..]
                    && pattern
                        .iter()
                        .zip(&bytes[i..])
                        .all(|(p, b)| p.is_none_or(|p| p == *b))
                {
                    found.push(base + offset + i);
                }
                i += 1;
            }
            offset += PIECE;
        }
    }
    found.retain(|&stub| provider_at(stub));
    found.dedup();
    found
}

/// Whether the stub's `lea` points at the user provider's GUID.
fn provider_at(stub: usize) -> bool {
    let Some(disp) = read(stub + PROVIDER_DISP, 4) else {
        return false;
    };
    let disp = i32::from_le_bytes([disp[0], disp[1], disp[2], disp[3]]) as isize;
    let target = (stub + PROVIDER_DISP + 4).wrapping_add_signed(disp);
    read(target, 16).is_some_and(|g| g == PROVIDER)
}

/// This DLL's own image (its own bytes are never the title's).
fn own_module_base() -> usize {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleHandleExW,
    };
    static BASE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *BASE.get_or_init(|| {
        let mut module = std::ptr::null_mut();
        // SAFETY: an address inside this DLL; the handle is not counted.
        unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                own_module_base as *const u16,
                &mut module,
            )
        };
        module as usize
    })
}

type Token = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *const c_char,
    *const c_char,
    usize,
    *const c_void,
    usize,
    *const c_void,
    *mut c_void,
) -> i32;

/// The stub as it was (the displaced instructions, then a jump back).
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the title passes NUL-terminated strings, valid for the call.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Ours, in front of the stub: reads an achievements update's body, then
/// calls the stub with everything as it came.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn token(
    user: *mut c_void,
    options: u32,
    method: *const c_char,
    url: *const c_char,
    header_count: usize,
    headers: *const c_void,
    body_size: usize,
    body: *const c_void,
    block: *mut c_void,
) -> i32 {
    let _ = std::panic::catch_unwind(|| {
        if crate::built_in() {
            return;
        }
        let (method, url) = (text(method), text(url));
        if larp_achievements::is_update(&method, &url)
            && !body.is_null()
            && (1..=larp_achievements::MAX_BODY).contains(&body_size)
        {
            // SAFETY: the title hands a body of `body_size` bytes, valid for
            // the call; it is only read, and only here.
            let body = unsafe { std::slice::from_raw_parts(body.cast::<u8>(), body_size) };
            larp_achievements::noted_update(body);
        } else if larp_achievements::is_endpoint(&url) {
            tracing::info!(method, body_size, "achievements request not read");
        }
    });
    // SAFETY: set before the jump to here was written; the stub's own
    // signature, called with what the title passed.
    unsafe {
        let original: Token = std::mem::transmute(ORIGINAL.load(Ordering::Acquire));
        original(
            user,
            options,
            method,
            url,
            header_count,
            headers,
            body_size,
            body,
            block,
        )
    }
}

/// A page of ours within reach of a 32-bit jump from `near`.
fn page_near(near: usize) -> Option<usize> {
    const GRAIN: usize = 0x10000;
    let start = near & !(GRAIN - 1);
    for step in 1..(0x7000_0000 / GRAIN) {
        for at in [
            start.checked_sub(step * GRAIN),
            start.checked_add(step * GRAIN),
        ]
        .into_iter()
        .flatten()
        {
            // SAFETY: asks for a fresh page at a free address; fails if taken.
            let page = unsafe {
                VirtualAlloc(
                    at as *const c_void,
                    0x1000,
                    MEM_RESERVE | MEM_COMMIT,
                    PAGE_EXECUTE_READWRITE,
                )
            };
            if !page.is_null() {
                return Some(page as usize);
            }
        }
    }
    None
}

fn jump_to(target: usize) -> [u8; 14] {
    let mut j = [0xFF, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    j[6..].copy_from_slice(&(target as u64).to_le_bytes());
    j
}

/// Puts ours in front of the stub at `stub`.
pub fn install(stub: usize) -> Result<(), &'static str> {
    let displaced = read(stub, DISPLACED).ok_or("the stub is not readable")?;
    if displaced[..]
        != pattern()
            .iter()
            .take(DISPLACED)
            .map(|b| b.unwrap_or(0))
            .collect::<Vec<_>>()[..]
    {
        return Err("the stub changed");
    }
    let page = page_near(stub).ok_or("no room near the stub")?;
    // The page: a jump to ours, then the displaced instructions and a jump
    // back past them.
    let relay = page;
    let original = page + 16;
    let mut bytes = Vec::with_capacity(64);
    bytes.extend(jump_to(token as *const () as usize));
    bytes.extend([0xCC, 0xCC]);
    bytes.extend(&displaced);
    bytes.extend(jump_to(stub + DISPLACED));
    // SAFETY: the page is ours, read-write-execute, and large enough.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), page as *mut u8, bytes.len()) };
    ORIGINAL.store(original, Ordering::Release);
    let rel = (relay as i64 - (stub as i64 + 5)) as i32;
    let mut patch = [0x90u8; DISPLACED];
    patch[0] = 0xE9;
    patch[1..5].copy_from_slice(&rel.to_le_bytes());
    let mut old = 0u32;
    // SAFETY: the stub's first bytes, checked above; made writable for the
    // write, then given their protection back.
    unsafe {
        if VirtualProtect(
            stub as *const c_void,
            DISPLACED,
            PAGE_EXECUTE_READWRITE,
            &mut old,
        ) == 0
        {
            return Err("the stub could not be made writable");
        }
        std::ptr::copy_nonoverlapping(patch.as_ptr(), stub as *mut u8, DISPLACED);
        VirtualProtect(stub as *const c_void, DISPLACED, old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), stub as *const c_void, DISPLACED);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `LOCAL_ACHIEVEMENTS_GAME` naming the game's executable: its
    /// sections copied into executable memory, the stub is found exactly
    /// once, and the jump written over it leads to ours.
    #[test]
    #[ignore]
    fn finds_the_stub_in_the_game() {
        let Some(path) = std::env::var_os("LOCAL_ACHIEVEMENTS_GAME") else {
            return;
        };
        let file = std::fs::read(path).unwrap();
        let u32_at = |o: usize| u32::from_le_bytes(file[o..o + 4].try_into().unwrap());
        let pe = u32_at(0x3c) as usize;
        let sections = usize::from(u16::from_le_bytes([file[pe + 6], file[pe + 7]]));
        let optional = usize::from(u16::from_le_bytes([file[pe + 20], file[pe + 21]]));
        let image_size = u32_at(pe + 24 + 56) as usize;
        // SAFETY: a fresh region for the image.
        let base = unsafe {
            VirtualAlloc(
                std::ptr::null(),
                image_size,
                MEM_RESERVE | MEM_COMMIT,
                PAGE_EXECUTE_READWRITE,
            )
        } as usize;
        assert_ne!(base, 0);
        for i in 0..sections {
            let s = pe + 24 + optional + i * 40;
            let (va, raw_size, raw) = (
                u32_at(s + 12) as usize,
                u32_at(s + 16) as usize,
                u32_at(s + 20) as usize,
            );
            let len = raw_size
                .min(file.len().saturating_sub(raw))
                .min(image_size - va);
            // SAFETY: within the region, from within the file.
            unsafe {
                std::ptr::copy_nonoverlapping(file[raw..].as_ptr(), (base + va) as *mut u8, len)
            };
        }
        let found = find();
        assert_eq!(found.len(), 1, "{found:x?}");
        let stub = found[0];
        install(stub).unwrap();
        let patched = read(stub, 5).unwrap();
        assert_eq!(patched[0], 0xE9);
        let relay = (stub + 5)
            .wrapping_add_signed(i32::from_le_bytes(patched[1..5].try_into().unwrap()) as isize);
        let jump = read(relay, 14).unwrap();
        assert_eq!(
            u64::from_le_bytes(jump[6..14].try_into().unwrap()),
            token as *const () as u64
        );
    }
}
