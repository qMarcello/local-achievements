//! Key names for the settings (`key = F4`), as VODKA's own controls
//! (`larp-hle`'s `gameinput::mnk`) spell them, keyboard keys only: for a
//! program without them (a mod).

pub fn key(name: &str) -> Option<u8> {
    let name = name.trim().to_ascii_uppercase();
    if name.len() == 1 && name.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(name.as_bytes()[0]);
    }
    if let Some(hex) = name.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16)
            .ok()
            .filter(|v| *v > 0 && *v < 255);
    }
    Some(match name.as_str() {
        "BACKSPACE" | "BACK" => 8,
        "TAB" => 9,
        "ENTER" | "RETURN" => 13,
        "SHIFT" => 16,
        "LSHIFT" | "LEFT_SHIFT" | "LEFTSHIFT" => 0xA0,
        "RSHIFT" | "RIGHT_SHIFT" | "RIGHTSHIFT" => 0xA1,
        "CTRL" | "CONTROL" => 17,
        "LCTRL" | "LCONTROL" | "LEFT_CTRL" | "LEFTCTRL" => 0xA2,
        "RCTRL" | "RCONTROL" | "RIGHT_CTRL" | "RIGHTCTRL" => 0xA3,
        "ALT" | "MENU" => 18,
        "LALT" | "LMENU" | "LEFT_ALT" | "LEFTALT" => 0xA4,
        "RALT" | "RMENU" | "RIGHT_ALT" | "RIGHTALT" => 0xA5,
        "CAPSLOCK" | "CAPS" => 0x14,
        "ESC" | "ESCAPE" => 27,
        "SPACE" | "SPACEBAR" => 32,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "END" => 0x23,
        "HOME" => 0x24,
        "LEFT" | "ARROW_LEFT" => 37,
        "UP" | "ARROW_UP" => 38,
        "RIGHT" | "ARROW_RIGHT" => 39,
        "DOWN" | "ARROW_DOWN" => 40,
        "INSERT" | "INS" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "NUM0" | "NUMPAD0" => 0x60,
        "NUM1" | "NUMPAD1" => 0x61,
        "NUM2" | "NUMPAD2" => 0x62,
        "NUM3" | "NUMPAD3" => 0x63,
        "NUM4" | "NUMPAD4" => 0x64,
        "NUM5" | "NUMPAD5" => 0x65,
        "NUM6" | "NUMPAD6" => 0x66,
        "NUM7" | "NUMPAD7" => 0x67,
        "NUM8" | "NUMPAD8" => 0x68,
        "NUM9" | "NUMPAD9" => 0x69,
        "F1" => 0x70,
        "F2" => 0x71,
        "F3" => 0x72,
        "F4" => 0x73,
        "F5" => 0x74,
        "F6" => 0x75,
        "F7" => 0x76,
        "F8" => 0x77,
        "F9" => 0x78,
        "F10" => 0x79,
        "F11" => 0x7A,
        "F12" => 0x7B,
        "SEMICOLON" => 0xBA,
        "EQUALS" | "PLUS" => 0xBB,
        "COMMA" => 0xBC,
        "MINUS" => 0xBD,
        "PERIOD" | "DOT" => 0xBE,
        "SLASH" => 0xBF,
        "GRAVE" | "TILDE" => 0xC0,
        "LBRACKET" => 0xDB,
        "BACKSLASH" => 0xDC,
        "RBRACKET" => 0xDD,
        "QUOTE" | "APOSTROPHE" => 0xDE,
        _ => return None,
    })
}

pub fn key_name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return (vk as char).to_string();
    }
    match vk {
        8 => "Backspace".to_owned(),
        9 => "Tab".to_owned(),
        13 => "Enter".to_owned(),
        16 => "Shift".to_owned(),
        0xA0 => "LShift".to_owned(),
        0xA1 => "RShift".to_owned(),
        17 => "Ctrl".to_owned(),
        0xA2 => "LCtrl".to_owned(),
        0xA3 => "RCtrl".to_owned(),
        18 => "Alt".to_owned(),
        0xA4 => "LAlt".to_owned(),
        0xA5 => "RAlt".to_owned(),
        0x14 => "CapsLock".to_owned(),
        27 => "Esc".to_owned(),
        32 => "Space".to_owned(),
        0x21 => "PageUp".to_owned(),
        0x22 => "PageDown".to_owned(),
        0x23 => "End".to_owned(),
        0x24 => "Home".to_owned(),
        37 => "Left".to_owned(),
        38 => "Up".to_owned(),
        39 => "Right".to_owned(),
        40 => "Down".to_owned(),
        0x2D => "Insert".to_owned(),
        0x2E => "Delete".to_owned(),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0xBA => "Semicolon".to_owned(),
        0xBB => "Equals".to_owned(),
        0xBC => "Comma".to_owned(),
        0xBD => "Minus".to_owned(),
        0xBE => "Period".to_owned(),
        0xBF => "Slash".to_owned(),
        0xC0 => "Grave".to_owned(),
        0xDB => "LBracket".to_owned(),
        0xDC => "Backslash".to_owned(),
        0xDD => "RBracket".to_owned(),
        0xDE => "Quote".to_owned(),
        _ => format!("0x{vk:02X}"),
    }
}
