//! Local Achievements, by Kindeeer (github.com/Kindeeer): a mod for the
//! `mods` folder of VODKA, LarpCity (NVIDIA, AMD, Arc) and other builds
//! with the same loader, which keeps the title's achievement progress on
//! this PC and shows it: a notice when one unlocks, and a page of them on
//! F7 or the pad's own button. Copyright (C) 2026 Kindeeer,
//! GPL-3.0-or-later.
//!
//! The progress is what the title itself reports before each update to
//! `achievements.xboxlive.com` (`hook`); nothing is sent anywhere, no
//! account is used and the game's saves are never opened. Everything lives
//! in `mods\local-achievements\` beside this DLL (progress, settings, your
//! own pictures and sounds, a log). Where the build has the achievements
//! built in (VODKA with them), the mod stands aside.

mod hook;
mod input;
mod overlay;
mod ps;

/// Files a private build carries (`build.rs`); none in a plain build.
mod bundle {
    include!(concat!(env!("OUT_DIR"), "/bundle.rs"));
}

/// Puts the files the DLL carries into `folder`, keeping any already there.
fn unpack(folder: &std::path::Path) {
    let mut put = 0;
    for (name, bytes) in bundle::FILES {
        let path = folder.join(name);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match std::fs::write(&path, bytes) {
            Ok(()) => put += 1,
            Err(e) => tracing::warn!(name, error = %e, "could not put a built-in file"),
        }
    }
    if put > 0 {
        tracing::info!(put, "built-in files put in the folder");
    }
}

use std::path::PathBuf;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, HINSTANCE};
use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

/// Whether the build has the achievements built in (its event, see
/// `larp_achievements::BUILT_IN_EVENT`).
pub(crate) fn built_in() -> bool {
    use windows_sys::Win32::System::Threading::OpenEventW;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    let name = larp_achievements::built_in_event_name();
    // SAFETY: a NUL-terminated name; the handle, if any, is closed at once.
    let event = unsafe { OpenEventW(SYNCHRONIZE, 0, name.as_ptr()) };
    if event.is_null() {
        return false;
    }
    // SAFETY: the handle just opened.
    unsafe { CloseHandle(event) };
    true
}

/// `mods\local-achievements\` beside this DLL.
fn folder() -> PathBuf {
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleFileNameW, GetModuleHandleExW,
    };
    let mut module = std::ptr::null_mut();
    let mut name = [0u16; 1024];
    // SAFETY: an address inside this DLL; a buffer of its stated length.
    let len = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            folder as *const u16,
            &mut module,
        );
        GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32)
    };
    let dll = PathBuf::from(String::from_utf16_lossy(&name[..len as usize]));
    dll.parent()
        .map(|p| p.join("local-achievements"))
        .unwrap_or_else(|| PathBuf::from("local-achievements"))
}

fn start() {
    let folder = folder();
    let _ = std::fs::create_dir_all(&folder);
    if let Ok(log) = std::fs::File::create(folder.join("local-achievements.log")) {
        let _ = tracing_subscriber::fmt()
            .with_writer(std::sync::Mutex::new(log))
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .try_init();
    }
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        folder = %folder.display(),
        "Local Achievements by Kindeeer (github.com/Kindeeer): looking for the game"
    );
    unpack(&folder);
    static MOD: std::sync::OnceLock<overlay::Mod> = std::sync::OnceLock::new();
    larp_achievements::set_host(MOD.get_or_init(|| overlay::Mod { folder }));
    larp_achievements::publish_for_achievement_watcher_next();
    // The title is mapped after the mods load: look for it for a while.
    let since = Instant::now();
    let stub = loop {
        let found = hook::find();
        match found.as_slice() {
            [stub] => break *stub,
            [] if since.elapsed() < Duration::from_secs(30 * 60) => {
                std::thread::sleep(Duration::from_secs(1))
            }
            [] => {
                tracing::warn!(
                    "the game's achievement reports were not found; the mod does nothing"
                );
                return;
            }
            more => {
                tracing::warn!(
                    places = more.len(),
                    "the game's achievement reports match in several places; the mod does nothing"
                );
                return;
            }
        }
    };
    if built_in() {
        tracing::info!("this build has the achievements built in; the mod stands aside");
        return;
    }
    match hook::install(stub) {
        Ok(()) => tracing::info!(
            at = format_args!("{stub:#x}"),
            "reading the game's achievement reports"
        ),
        Err(e) => {
            tracing::warn!(
                at = format_args!("{stub:#x}"),
                "not hooked: {e}; the mod does nothing"
            );
            return;
        }
    }
    input::hold(stub);
    ps::run();
    overlay::run();
}

/// Starts the mod on its own thread (nothing runs under the loader lock).
#[unsafe(no_mangle)]
pub extern "system" fn DllMain(_: HINSTANCE, reason: u32, _: *mut std::ffi::c_void) -> i32 {
    if reason == DLL_PROCESS_ATTACH && std::env::var_os("LOCAL_ACHIEVEMENTS_OFF").is_none() {
        std::thread::spawn(|| {
            if std::panic::catch_unwind(start).is_err() {
                tracing::warn!("the mod stopped on an error");
            }
        });
    }
    1
}
