//! Puts text on the Windows clipboard.

use std::time::Duration;
use winsafe::{co, SysResult, HWND};

const ATTEMPTS: usize = 10;

/**
 * Replaces what is on the clipboard.
 *
 * Another program may be using the clipboard for a moment, so it tries again.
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
    clipboard.SetClipboardData(co::CF::UNICODETEXT, &bytes)
}
