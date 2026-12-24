//! Puts text on the Windows clipboard.

use std::time::Duration;
use winsafe::{co, SysResult, WString, HWND};

const ATTEMPTS: usize = 10;
const STAY_ON_THIS_PC: &str = "CanUploadToCloudClipboard";

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClipboardFormatW(name: *const u16) -> u32;
}

/**
 * Replaces what is on the clipboard.
 *
 * Another program may be using the clipboard for a moment, so it tries again.
 * Windows can send the clipboard to the user's other devices, a zero in
 * `CanUploadToCloudClipboard` keeps the transcript here.
 */
pub fn copy(window: &HWND, text: &str) -> SysResult<()> {
    let with_end_mark = text.encode_utf16().chain([0]);
    let bytes: Vec<u8> = with_end_mark.flat_map(u16::to_le_bytes).collect();
    let mut opened = window.OpenClipboard();
    for _ in 1..ATTEMPTS {
        if opened.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        opened = window.OpenClipboard();
    }
    let clipboard = opened?;
    clipboard.EmptyClipboard()?;
    let stay_here = unsafe { co::CF::from_raw(RegisterClipboardFormatW(WString::from_str(STAY_ON_THIS_PC).as_ptr()) as u16) };
    clipboard.SetClipboardData(stay_here, &0u32.to_le_bytes())?;
    clipboard.SetClipboardData(co::CF::UNICODETEXT, &bytes)
}
