//! What the achievements need from the program they run in: VODKA's layer
//! (`larp-hle`), which draws them in its own overlay, or a mod, which draws
//! them in a window of its own. Set once with [`set_host`]; until then
//! (and in tests) nothing shows and no file is known.

use std::path::PathBuf;
use std::sync::OnceLock;

/// A picture painted for the overlay: `pixels` row by row, `mask` (when
/// given) the pixels that are part of it.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 3]>,
    pub mask: Option<Vec<bool>>,
}

/// Paints the picture for an output `width` x `height`; `None` if it does
/// not fit. Called again whenever the output changes or the picture is
/// shown anew.
pub type Painter = std::sync::Arc<dyn Fn(u32, u32) -> Option<Image> + Send + Sync>;

/// What was used last, for the button prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LastInput {
    KeyboardMouse,
    Pad,
    PlayStationPad,
}

/// `Host::slide_toast`'s notice wholly out of sight.
pub const SLIDE_GONE: u32 = 4096;

/// The program around the achievements.
pub trait Host: Send + Sync {
    /// The program's name, for the settings' file ("VODKA").
    fn name(&self) -> &str {
        "VODKA"
    }
    /// Who made it, small at the page's bottom right; none by default.
    fn credit(&self) -> Option<String> {
        None
    }
    /// Where notices show unless the settings say: 0 top right, 1 top
    /// middle, 2 bottom middle, 3 bottom right.
    fn default_position(&self) -> u8 {
        0
    }
    /// The key that shows the page unless the settings name another.
    fn default_key(&self) -> u8 {
        0x73 // F4
    }
    /// The running title's id (for its built-in list).
    fn title_id(&self) -> u32;
    /// Where a file of the achievements' named `name` lives; `None` while
    /// that is not known.
    fn file(&self, name: &str) -> Option<PathBuf>;
    /// Where the AW Next Xbox 360 recompilation save is written.
    /// Hosts which do not target AW Next leave this unset.
    fn aw_next_file(&self) -> Option<PathBuf> {
        None
    }
    /// The language the game is told to use, if the program sets one.
    fn game_language(&self) -> Option<String> {
        None
    }
    /// A key's virtual-key code from its name (`F4`, `Tab`...).
    fn key(&self, name: &str) -> Option<u8>;
    /// A key's name, as on its key.
    fn key_name(&self, vk: u8) -> String;
    /// What was used last.
    fn last_input(&self) -> Option<LastInput>;
    /// Tells the program the user switched to `input`.
    fn note_input(&self, _input: LastInput) {}
    /// The game's own picture of a button (its prompt icon `number`, the
    /// PlayStation look when `playstation`), once the game has loaded them.
    fn button_picture(
        &self,
        _playstation: bool,
        _number: u32,
    ) -> Option<larp_formats::gfx::Picture> {
        None
    }
    /// Where notices show: 0 top right, 1 top left, 2 bottom right, 3 bottom left.
    fn set_toast_anchor(&self, anchor: u8);
    /// Shows (or repaints) the notice.
    fn show_toast(&self, painter: Painter);
    /// Moves the notice off its place: 0 shown, `SLIDE_GONE` out of sight.
    fn slide_toast(&self, off: u32);
    /// Waits until the next frame of the notice is worth painting.
    fn wait_frame(&self) {
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    fn hide_toast(&self);
    /// Shows (or repaints) the page.
    fn show_board(&self, painter: Painter);
    fn hide_board(&self);
}

/// Nothing to show on and no files: tests, and before [`set_host`].
struct NoHost;

impl Host for NoHost {
    fn title_id(&self) -> u32 {
        0
    }
    fn file(&self, _: &str) -> Option<PathBuf> {
        None
    }
    fn key(&self, name: &str) -> Option<u8> {
        crate::keys::key(name)
    }
    fn key_name(&self, vk: u8) -> String {
        crate::keys::key_name(vk)
    }
    fn last_input(&self) -> Option<LastInput> {
        None
    }
    fn set_toast_anchor(&self, _: u8) {}
    fn show_toast(&self, _: Painter) {}
    fn slide_toast(&self, _: u32) {}
    fn hide_toast(&self) {}
    fn show_board(&self, _: Painter) {}
    fn hide_board(&self) {}
}

static HOST: OnceLock<&'static dyn Host> = OnceLock::new();

/// Sets the program around the achievements; only the first call counts.
pub fn set_host(host: &'static dyn Host) {
    let _ = HOST.set(host);
}

pub(crate) fn host() -> &'static dyn Host {
    HOST.get().copied().unwrap_or(&NoHost)
}
