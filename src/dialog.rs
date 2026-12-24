//! The Windows dialogs to choose a file or a folder.

use std::path::PathBuf;
use winsafe::prelude::*;
use winsafe::{co, CoCreateInstance, HrResult, IFileOpenDialog, IUnknown, HWND};

/**
 * Asks for a recording. Gives nothing when the user cancels.
 */
pub fn pick_file(window: &HWND) -> HrResult<Option<PathBuf>> {
    pick(window, co::FOS::FILEMUSTEXIST)
}

/**
 * Asks for a folder. Gives nothing when the user cancels.
 */
pub fn pick_folder(window: &HWND) -> HrResult<Option<PathBuf>> {
    pick(window, co::FOS::PICKFOLDERS)
}

/**
 * Shows the dialog and waits for an answer.
 */
fn pick(window: &HWND, kind: co::FOS) -> HrResult<Option<PathBuf>> {
    let dialog = CoCreateInstance::<IFileOpenDialog>(
        &co::CLSID::FileOpenDialog,
        None::<&IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )?;
    dialog.SetOptions(dialog.GetOptions()? | co::FOS::FORCEFILESYSTEM | kind)?;
    if !dialog.Show(window)? {
        return Ok(None);
    }
    Ok(Some(dialog.GetResult()?.GetDisplayName(co::SIGDN::FILESYSPATH)?.into()))
}
