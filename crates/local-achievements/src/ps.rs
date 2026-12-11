//! PlayStation pads (DualSense, DualSense Edge, DualShock 4), over USB or
//! Bluetooth, read from their HID reports: Windows gives them no XInput.
//! Opened shared, read only: the emulator reads them as well. The layout of
//! the reports is VODKA's (`larp-hle`'s `gameinput::playstation`).

use std::sync::Mutex;
use std::time::Duration;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces,
    SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HIDD_ATTRIBUTES, HIDP_CAPS, HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetHidGuid,
    HidD_GetPreparsedData, HidP_GetCaps,
};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile,
};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_RIGHT_THUMB, XINPUT_GAMEPAD_START,
    XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
};

const SONY: u16 = 0x054C;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pad {
    DualSense,
    DualShock4,
}

fn pad_of(vendor: u16, product: u16) -> Option<Pad> {
    match (vendor, product) {
        (SONY, 0x0CE6 | 0x0DF2) => Some(Pad::DualSense),
        (SONY, 0x05C4 | 0x09CC | 0x0BA0) => Some(Pad::DualShock4),
        _ => None,
    }
}

/// Offsets of the sticks, the triggers and the three button bytes.
fn offsets(pad: Pad, id: u8, bluetooth: bool) -> Option<(usize, usize, usize)> {
    match (pad, id, bluetooth) {
        (Pad::DualSense, 0x01, false) => Some((1, 5, 8)),
        (Pad::DualSense, 0x31, true) => Some((2, 6, 9)),
        (Pad::DualSense, 0x01, true) => Some((1, 8, 5)),
        (Pad::DualShock4, 0x01, _) => Some((1, 8, 5)),
        (Pad::DualShock4, 0x11, _) => Some((3, 10, 7)),
        _ => None,
    }
}

/// The guide button's bit, as `XInputGetStateEx` has it (the PS button).
pub const GUIDE: u16 = 0x0400;

/// A report as an XInput pad (the PS button as the guide button).
fn parse(pad: Pad, report: &[u8], bluetooth: bool) -> Option<XINPUT_GAMEPAD> {
    let (sticks, triggers, buttons) = offsets(pad, *report.first()?, bluetooth)?;
    if report.len() < sticks + 4 || report.len() < triggers + 2 || report.len() < buttons + 3 {
        return None;
    }
    let b = &report[buttons..buttons + 3];
    let mut w: u16 = match b[0] & 0xF {
        0 => XINPUT_GAMEPAD_DPAD_UP,
        1 => XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_DPAD_RIGHT,
        2 => XINPUT_GAMEPAD_DPAD_RIGHT,
        3 => XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_DPAD_DOWN,
        4 => XINPUT_GAMEPAD_DPAD_DOWN,
        5 => XINPUT_GAMEPAD_DPAD_DOWN | XINPUT_GAMEPAD_DPAD_LEFT,
        6 => XINPUT_GAMEPAD_DPAD_LEFT,
        7 => XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_DPAD_UP,
        _ => 0,
    };
    for (byte, mask, bit) in [
        (0, 0x10, XINPUT_GAMEPAD_X), // square
        (0, 0x20, XINPUT_GAMEPAD_A), // cross
        (0, 0x40, XINPUT_GAMEPAD_B), // circle
        (0, 0x80, XINPUT_GAMEPAD_Y), // triangle
        (1, 0x01, XINPUT_GAMEPAD_LEFT_SHOULDER),
        (1, 0x02, XINPUT_GAMEPAD_RIGHT_SHOULDER),
        (1, 0x10, XINPUT_GAMEPAD_BACK),  // create
        (1, 0x20, XINPUT_GAMEPAD_START), // options
        (1, 0x40, XINPUT_GAMEPAD_LEFT_THUMB),
        (1, 0x80, XINPUT_GAMEPAD_RIGHT_THUMB),
        (2, 0x01, GUIDE), // PS
    ] {
        if b[byte] & mask != 0 {
            w |= bit;
        }
    }
    // 0..255, 128 in the middle, down positive; XInput has up positive.
    let axis = |v: u8, flip: bool| {
        let v = (i32::from(v) - 128) * 256;
        (if flip { -v - 1 } else { v }).clamp(-32768, 32767) as i16
    };
    Some(XINPUT_GAMEPAD {
        wButtons: w,
        bLeftTrigger: report[triggers],
        bRightTrigger: report[triggers + 1],
        sThumbLX: axis(report[sticks], false),
        sThumbLY: axis(report[sticks + 1], true),
        sThumbRX: axis(report[sticks + 2], false),
        sThumbRY: axis(report[sticks + 3], true),
    })
}

/// The last report's pad, of the pad being read.
static STATE: Mutex<Option<XINPUT_GAMEPAD>> = Mutex::new(None);

/// The PlayStation pad as an XInput pad, while one is connected.
pub fn state() -> Option<XINPUT_GAMEPAD> {
    *STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The HID devices' paths.
fn hid_paths() -> Vec<Vec<u16>> {
    let mut paths = Vec::new();
    // SAFETY: plain queries into buffers of ours; the list is destroyed
    // before returning.
    unsafe {
        let mut guid = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(
            &guid,
            std::ptr::null(),
            std::ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if set == INVALID_HANDLE_VALUE as isize {
            return paths;
        }
        for index in 0.. {
            let mut interface = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..std::mem::zeroed()
            };
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &guid, index, &mut interface) == 0
            {
                break;
            }
            let mut size = 0;
            SetupDiGetDeviceInterfaceDetailW(
                set,
                &interface,
                std::ptr::null_mut(),
                0,
                &mut size,
                std::ptr::null_mut(),
            );
            if size == 0 {
                continue;
            }
            let mut buffer = vec![0u64; (size as usize).div_ceil(8)];
            let detail = buffer
                .as_mut_ptr()
                .cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                set,
                &interface,
                detail,
                size,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ) == 0
            {
                continue;
            }
            let start = std::ptr::addr_of!((*detail).DevicePath).cast::<u16>();
            let room = (size as usize
                - std::mem::offset_of!(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath))
                / 2;
            let wide = std::slice::from_raw_parts(start, room);
            let end = wide.iter().position(|&c| c == 0).unwrap_or(room);
            paths.push(wide[..end].to_vec());
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    paths
}

/// Reads the first PlayStation pad found until it goes away, then looks
/// again, on its own thread.
pub fn run() {
    std::thread::spawn(|| {
        loop {
            for path in hid_paths() {
                let lower = String::from_utf16_lossy(&path).to_ascii_lowercase();
                if !lower.contains("054c") {
                    continue;
                }
                read_pad(&path, lower.contains("{00001124-"));
            }
            *STATE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

/// Reads the pad at `path` while it answers.
fn read_pad(path: &[u16], bluetooth_path: bool) {
    let name: Vec<u16> = path.iter().copied().chain([0]).collect();
    // SAFETY: a NUL-terminated path; opened shared, for reading.
    let handle = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return;
    }
    let mut attributes = HIDD_ATTRIBUTES {
        Size: size_of::<HIDD_ATTRIBUTES>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    // SAFETY: an open device and room for its attributes and capabilities.
    let (pad, length) = unsafe {
        let pad = HidD_GetAttributes(handle, &mut attributes)
            .then(|| pad_of(attributes.VendorID, attributes.ProductID))
            .flatten();
        let mut data = 0;
        let mut length = 0usize;
        if HidD_GetPreparsedData(handle, &mut data) {
            let mut caps: HIDP_CAPS = std::mem::zeroed();
            if HidP_GetCaps(data, &mut caps) >= 0 {
                length = usize::from(caps.InputReportByteLength);
            }
            HidD_FreePreparsedData(data);
        }
        (pad, length)
    };
    if let (Some(pad), true) = (pad, length > 0) {
        tracing::info!(?pad, "reading a PlayStation pad");
        let bluetooth = bluetooth_path || length > 64;
        let mut report = vec![0u8; length];
        loop {
            let mut got = 0u32;
            // SAFETY: a buffer of the device's input report length.
            let ok = unsafe {
                ReadFile(
                    handle,
                    report.as_mut_ptr(),
                    report.len() as u32,
                    &mut got,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                break;
            }
            if let Some(state) = parse(pad, &report[..got as usize], bluetooth) {
                *STATE
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(state);
            }
        }
        tracing::info!("the PlayStation pad went away");
    }
    // SAFETY: opened above.
    unsafe { CloseHandle(handle) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dualsense_report() {
        // USB: sticks at 1, triggers at 5, buttons at 8.
        let mut r = vec![0u8; 64];
        r[0] = 0x01;
        r[1..5].copy_from_slice(&[128, 0, 128, 255]);
        r[5] = 255;
        r[8] = 0x20 | 0x02; // cross, d-pad right
        r[10] = 0x01; // PS
        let s = parse(Pad::DualSense, &r, false).unwrap();
        assert_eq!(
            s.wButtons,
            XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_RIGHT | GUIDE
        );
        assert_eq!(s.bLeftTrigger, 255);
        assert!(s.sThumbLY > 30000, "up is positive");
        assert!(s.sThumbRY < -30000);
        // Bluetooth's full report is one byte further in.
        let mut bt = vec![0u8; 78];
        bt[0] = 0x31;
        bt[9] = 0x80 | 0x08; // triangle, d-pad centred
        let s = parse(Pad::DualSense, &bt, true).unwrap();
        assert_eq!(s.wButtons, XINPUT_GAMEPAD_Y);
    }
}

#[cfg(test)]
mod live {
    /// Lists the PlayStation pads present and reads one for a moment.
    #[test]
    #[ignore]
    fn reads_a_connected_pad() {
        let sony: Vec<String> = super::hid_paths()
            .iter()
            .map(|p| String::from_utf16_lossy(p))
            .filter(|p| p.to_ascii_lowercase().contains("054c"))
            .collect();
        println!("Sony HID devices: {sony:#?}");
        super::run();
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if let Some(s) = super::state() {
                println!(
                    "read: buttons {:#06x} LX {} LY {}",
                    s.wButtons, s.sThumbLX, s.sThumbLY
                );
                return;
            }
        }
        println!("nothing read");
    }
}
