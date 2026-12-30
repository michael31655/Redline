use std::{os::windows::ffi::OsStringExt, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::{
    System::Com::CoTaskMemFree,
    UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath},
};

pub(crate) fn program_files() -> crate::Result<PathBuf> {
    let mut pointer = null_mut();
    let status =
        unsafe { SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut pointer) };
    if status < 0 || pointer.is_null() {
        return Err("Windows could not locate Program Files.".into());
    }
    let path = unsafe {
        let length = (0..32_768)
            .find(|&index| *pointer.add(index) == 0)
            .unwrap_or(0);
        let path = PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(
            pointer, length,
        )));
        CoTaskMemFree(pointer.cast());
        path
    };
    if !path.is_absolute() {
        return Err("Windows returned an invalid installation directory.".into());
    }
    Ok(path)
}
