use std::{path::PathBuf, sync::OnceLock};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Aura,
    Pump,
    Ram,
    Cooling,
    Keyboard,
    Mouse,
    Firefly,
    Headset,
}

impl Device {
    pub const ALL: [Self; 8] = [
        Self::Aura, Self::Pump, Self::Ram, Self::Cooling, Self::Keyboard,
        Self::Mouse, Self::Firefly, Self::Headset,
    ];

    pub const LIGHTING: [Self; 4] = [Self::Aura, Self::Keyboard, Self::Mouse, Self::Firefly];

    pub fn id(self) -> &'static str {
        match self {
            Self::Aura => "aura",
            Self::Pump => "pump",
            Self::Ram => "ram",
            Self::Cooling => "cooling",
            Self::Keyboard => "keyboard",
            Self::Mouse => "mouse",
            Self::Firefly => "firefly",
            Self::Headset => "headset",
        }
    }

    pub fn enabled(self) -> bool {
        let selection = SELECTION.get_or_init(Selection::installed);
        selection.enabled & (1 << self as u8) != 0
    }
}

static SELECTION: OnceLock<Selection> = OnceLock::new();

struct Selection {
    enabled: u8,
    #[cfg(windows)]
    managed: bool,
}

impl Selection {
    fn installed() -> Self {
        Self::at(module_directory().as_deref())
    }

    fn at(folder: Option<&std::path::Path>) -> Self {
        let managed = folder.is_some_and(|folder| folder.join("catalog-v1").is_file());
        let mut enabled = u8::MAX;
        if let Some(folder) = folder.filter(|_| managed) {
            enabled = 0;
            for device in Device::ALL {
                if folder.join(format!("{}.module", device.id())).is_file() {
                    enabled |= 1 << device as u8;
                }
            }
        }
        Self {
            enabled,
            #[cfg(windows)]
            managed,
        }
    }
}

fn module_directory() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("Hardware"))
}

pub fn print_inventory() {
    for line in include_str!("../hardware/catalog.txt").lines() {
        if let Some((id, name)) = line.split_once('|') {
            if let Some(device) = Device::ALL.into_iter().find(|device| device.id() == id) {
                println!("{id}: {} ({name})", if device.enabled() { "enabled" } else { "omitted" });
            }
        }
    }
}

#[cfg(windows)]
pub mod firefly {
    use super::{module_directory, SELECTION, Selection};
    use crate::{Color, Result};
    use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::{Foundation::{FreeLibrary, HMODULE}, System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    }};

    type Backend = unsafe extern "C" fn(u32, u32, *mut u8, u32) -> u32;

    struct Library(HMODULE);

    impl Drop for Library {
        fn drop(&mut self) {
            unsafe { FreeLibrary(self.0) };
        }
    }

    pub fn dispatch(color: Option<Color>) -> Result<Option<()>> {
        let Some(path) = module_directory().map(|path| path.join("RedlineFirefly.dll")) else {
            return Err("Could not locate the Firefly module folder.".into());
        };
        if !path.try_exists()? && !SELECTION.get_or_init(Selection::installed).managed {
            return Ok(None); // compatibility with single-file portable copies
        }
        let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let library = Library(unsafe { LoadLibraryExW(
            path.as_ptr(), null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        ) });
        if library.0.is_null() {
            return Err(format!("Firefly module unavailable. {}", std::io::Error::last_os_error()).into());
        }
        let entry = unsafe { GetProcAddress(library.0, c"redline_firefly_v1".as_ptr().cast()) }
            .ok_or("This Firefly module is incompatible with Redline.")?;
        let call = unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Backend>(entry) };
        let rgb = u32::from_le_bytes(color.map_or([0; 4], |[red, green, blue]| [red, green, blue, 0]));
        let mut message = [0; 256];
        let status = unsafe { call(u32::from(color.is_some()), rgb, message.as_mut_ptr(), message.len() as u32) };
        if status != 0 {
            let end = message.iter().position(|&byte| byte == 0).unwrap_or(message.len());
            return Err(String::from_utf8_lossy(&message[..end]).into_owned().into());
        }
        Ok(Some(()))
    }
}
