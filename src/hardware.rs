use std::{path::PathBuf, sync::OnceLock};

#[cfg(windows)]
pub(crate) mod aura;
#[cfg(windows)]
pub(crate) mod aio;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

    #[cfg(windows)]
    pub fn module(self) -> crate::Result<Module> {
        if !self.enabled() {
            return Err(format!("The {} module was omitted during setup.", self.id()).into());
        }
        let file = match self {
            Self::Aura => "RedlineAura.dll",
            Self::Ram => return Ok(Module(Backend::Ram)),
            Self::Headset => "RedlineHeadset.dll",
            Self::Mouse => "RedlineNaga.dll",
            Self::Pump => "RedlineAio.dll",
            Self::Cooling => "RedlineCommander.dll",
            _ => return Err("This device uses an earlier module interface.".into()),
        };
        open_module(file)
    }

    #[cfg(windows)]
    pub(crate) fn commander_transport(self) -> crate::Result<Module> {
        if !matches!(self, Self::Pump | Self::Cooling) || !self.enabled() {
            return Err("The corresponding Commander feature was omitted during setup.".into());
        }
        open_module("RedlineCommander.dll")
    }
}

#[cfg(windows)]
fn open_module(file: &str) -> crate::Result<Module> {
    let library = loader::Library::load(file, false)?.ok_or("Device module is missing.")?;
    Ok(Module(Backend::Library(library)))
}

#[cfg(windows)]
pub struct Module(Backend);

#[cfg(windows)]
enum Backend {
    Library(loader::Library),
    Ram,
}

#[cfg(windows)]
impl Module {
    pub fn call(&self, operation: u32, input: &[u8], output: &mut [u8]) -> crate::Result<usize> {
        let Backend::Library(library) = &self.0 else {
            return redline_ram::call(operation, input, output);
        };
        type Dispatch = unsafe extern "C" fn(u32, *const u8, u32, *mut u8, u32, *mut u8, u32) -> i32;
        let call = unsafe { std::mem::transmute::<loader::Entry, Dispatch>(library.entry(c"redline_backend_v1")?) };
        let mut error = [0; 256];
        let result = unsafe {
            call(
                operation, input.as_ptr(), u32::try_from(input.len())?,
                output.as_mut_ptr(), u32::try_from(output.len())?,
                error.as_mut_ptr(), error.len() as u32,
            )
        };
        if result < 0 {
            loader::result(1, &error)?;
        }
        let count = result as usize;
        if count > output.len() {
            return Err("Invalid hardware module reply length.".into());
        }
        Ok(count)
    }
}

#[cfg(all(windows, test))]
#[test]
fn built_in_ram_accepts_metadata_and_refuses_legacy_writes() {
    let module = Module(Backend::Ram);
    let mut meta = [0; 17];
    assert_eq!(module.call(14, &4u32.to_le_bytes(), &mut meta).unwrap(), 17);
    assert_eq!(meta[4], Device::Ram as u8);
    let mut frame = [0; 74];
    frame[..2].fill(15);
    assert_eq!(module.call(1, &frame, &mut [0]).unwrap_err().to_string(), redline_ram::PRESET_ONLY);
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
        // An incomplete installation is not a portable copy. A corrupt
        // catalog must never silently turn on every hardware path at login.
        let selected = folder.and_then(|dir| Self::read_selection(dir).ok()).unwrap_or((true, 0));
        let (_managed, enabled) = selected;
        Self {
            enabled,
            #[cfg(windows)]
            managed: _managed,
        }
    }

    fn read_selection(dir: &std::path::Path) -> std::io::Result<(bool, u8)> {
        use std::{fs, io::ErrorKind};
        let catalog = dir.join("catalog-v1");
        if !catalog.try_exists()? {
            let entries = match fs::read_dir(dir) {
                Ok(entries) => entries,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok((false, u8::MAX)),
                Err(error) => return Err(error),
            };
            for entry in entries {
                let name = entry?.file_name().to_string_lossy().to_ascii_lowercase();
                if name.ends_with(".module") || name.starts_with("catalog-") {
                    return Ok((true, 0));
                }
            }
            return Ok((false, u8::MAX));
        }
        fn matches_marker(path: &std::path::Path, expected: &str) -> std::io::Result<bool> {
            let meta = fs::symlink_metadata(path)?;
            Ok(meta.is_file() && meta.len() <= 64 && fs::read_to_string(path)?.trim() == expected)
        }
        if !matches_marker(&catalog, "1")? { return Ok((true, 0)); }
        let mut enabled = 0;
        for device in Device::ALL {
            let marker = dir.join(format!("{}.module", device.id()));
            if marker.try_exists()? && matches_marker(&marker, device.id())? {
                enabled |= 1 << device as u8;
            }
        }
        Ok((true, enabled))
    }
}

#[test]
fn incomplete_installs_never_fall_back_to_all_devices() {
    use std::fs;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
        .join(format!("redline-catalog-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mask = || Selection::at(Some(&dir)).enabled;
    let marker = dir.join("cooling.module");
    let catalog = dir.join("catalog-v1");
    assert_eq!(mask(), u8::MAX);
    assert_eq!(Selection::at(None).enabled, 0);
    fs::write(&marker, "cooling\r\n").unwrap();
    assert_eq!(mask(), 0);
    fs::write(&catalog, "bad").unwrap();
    assert_eq!(mask(), 0);
    fs::write(&catalog, "1\r\n").unwrap();
    assert_eq!(mask(), 1 << Device::Cooling as u8);
    fs::write(&marker, "headset").unwrap();
    assert_eq!(mask(), 0);
    fs::remove_file(marker).unwrap();
    assert_eq!(mask(), 0);
    fs::remove_file(catalog).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[cfg(all(test, windows))]
mod isolation;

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
mod loader {
    pub(super) type Entry = unsafe extern "system" fn() -> isize;
    use super::{module_directory, SELECTION, Selection};
    use crate::Result;
    use std::{ffi::CStr, os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::{Foundation::{FreeLibrary, HMODULE}, System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
    }};

    pub(super) struct Library(HMODULE);

    impl Drop for Library {
        fn drop(&mut self) {
            unsafe { FreeLibrary(self.0) };
        }
    }

    impl Library {
        pub(super) fn load(file: &str, allow_legacy: bool) -> Result<Option<Self>> {
            let path = module_directory().ok_or("Could not locate the hardware modules.")?.join(file);
            if allow_legacy && !path.try_exists()? && !SELECTION.get_or_init(Selection::installed).managed {
                return Ok(None);
            }
            let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
            let library = unsafe { LoadLibraryExW(
                path.as_ptr(), null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            ) };
            if library.is_null() {
                return Err(format!("{file} could not be loaded. {}", std::io::Error::last_os_error()).into());
            }
            Ok(Some(Self(library)))
        }
        pub(super) fn entry(&self, name: &CStr) -> Result<Entry> {
            unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }
                .ok_or_else(|| format!("The module has no compatible {} entry point.", name.to_string_lossy()).into())
        }
    }

    pub(super) fn result(status: u32, message: &[u8]) -> Result<()> {
        if status == 0 {
            return Ok(());
        }
        let end = message.iter().position(|&byte| byte == 0).unwrap_or(message.len());
        Err(String::from_utf8_lossy(&message[..end]).into_owned().into())
    }
}

#[cfg(windows)]
pub mod firefly {
    use super::loader::{self, Library};
    use crate::{Color, Result};

    pub fn dispatch(color: Option<Color>) -> Result<Option<()>> {
        if !super::Device::Firefly.enabled() {
            return Err("The mousepad module was omitted during setup.".into());
        }
        type Backend = unsafe extern "C" fn(u32, u32, *mut u8, u32) -> u32;
        let Some(library) = Library::load("RedlineFirefly.dll", true)? else {
            return Ok(None);
        };
        let call = unsafe { std::mem::transmute::<loader::Entry, Backend>(library.entry(c"redline_firefly_v1")?) };
        let rgb = u32::from_le_bytes(color.map_or([0; 4], |[red, green, blue]| [red, green, blue, 0]));
        let mut message = [0; 256];
        let status = unsafe { call(u32::from(color.is_some()), rgb, message.as_mut_ptr(), message.len() as u32) };
        loader::result(status, &message)?;
        Ok(Some(()))
    }
}

#[cfg(windows)]
pub mod keyboard {
    use super::{loader::{self, Library}, Device};
    use crate::Result;
    use std::sync::Mutex;

    static REPORTS: Mutex<()> = Mutex::new(());

    pub fn dispatch(operation: u32, bytes: &[u8]) -> Result<()> {
        if !Device::Keyboard.enabled() {
            return Err("The keyboard module was omitted during setup.".into());
        }
        let _transaction = REPORTS.lock().map_err(|_| "Keyboard report access was interrupted.")?;
        type Backend = unsafe extern "C" fn(u32, *const u8, u32, *mut u8, u32) -> u32;
        let library = Library::load("RedlineKeyboard.dll", false)?
            .ok_or("The keyboard module is missing.")?;
        let call = unsafe { std::mem::transmute::<loader::Entry, Backend>(library.entry(c"redline_keyboard_v1")?) };
        let mut message = [0; 256];
        let status = unsafe { call(operation, bytes.as_ptr(), bytes.len() as u32, message.as_mut_ptr(), message.len() as u32) };
        loader::result(status, &message)
    }
}
