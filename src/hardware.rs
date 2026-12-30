use std::{path::PathBuf, sync::OnceLock};

#[cfg(windows)]
pub(crate) mod aura;
#[cfg(windows)]
pub(crate) mod inventory;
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

    pub fn catalog_name(self) -> &'static str {
        catalog().find(|(id, _)| *id == self.id()).map_or(self.id(), |(_, name)| name)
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
        open_module(self)
    }

    #[cfg(windows)]
    fn binary(self) -> (&'static str, &'static [u8; 8]) {
        match self {
            Self::Aura => ("RedlineAura.dll", b"aura____"),
            Self::Pump => ("RedlineAio.dll", b"pump____"),
            Self::Cooling => ("RedlineCommander.dll", b"cooling_"),
            Self::Keyboard => ("RedlineKeyboard.dll", b"keyboard"),
            Self::Mouse => ("RedlineNaga.dll", b"mouse___"),
            Self::Firefly => ("RedlineFirefly.dll", b"mousepad"),
            Self::Headset => ("RedlineHeadset.dll", b"headset_"),
            Self::Ram => ("RedlineRam.dll", b"ram_ui03"),
        }
    }

    #[cfg(windows)]
    pub(crate) fn commander_transport(self) -> crate::Result<Module> {
        if !matches!(self, Self::Pump | Self::Cooling) || !self.enabled() {
            return Err("The corresponding Commander feature was omitted during setup.".into());
        }
        if self == Self::Pump {
            self.module()?;
        }
        open_module(Self::Cooling)
    }
}

#[cfg(windows)]
fn open_module(device: Device) -> crate::Result<Module> {
    loader::Library::load(device).map(Module)
}

#[cfg(windows)]
pub struct Module(loader::Library);

#[cfg(windows)]
impl Module {
    pub fn call(&self, operation: u32, input: &[u8], output: &mut [u8]) -> crate::Result<usize> {
        let library = &self.0;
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

#[cfg(windows)]
pub(crate) mod ram;

static SELECTION: OnceLock<Selection> = OnceLock::new();

const ALL_DEVICES: u16 = ((1u32 << Device::ALL.len()) - 1) as u16;

struct Selection {
    enabled: u16,
}

impl Selection {
    fn installed() -> Self {
        Self::at(module_directory().as_deref())
    }

    fn at(folder: Option<&std::path::Path>) -> Self {
        let enabled = folder.and_then(|dir| Self::read_selection(dir).ok()).unwrap_or(0);
        Self { enabled }
    }

    fn read_selection(dir: &std::path::Path) -> std::io::Result<u16> {
        use std::{fs, io::ErrorKind};
        let catalog = dir.join("catalog-v1");
        if !catalog.try_exists()? {
            let entries = match fs::read_dir(dir) {
                Ok(entries) => entries,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(ALL_DEVICES),
                Err(error) => return Err(error),
            };
            for entry in entries {
                let name = entry?.file_name().to_string_lossy().to_ascii_lowercase();
                if name.ends_with(".module") || name.starts_with("catalog-") {
                    return Ok(0);
                }
            }
            return Ok(ALL_DEVICES);
        }
        fn matches_marker(path: &std::path::Path, expected: &str) -> std::io::Result<bool> {
            let meta = fs::symlink_metadata(path)?;
            if !meta.is_file() || meta.len() > 64 {
                return Ok(false);
            }
            use std::io::Read;
            let mut text = String::new();
            fs::File::open(path)?.take(65).read_to_string(&mut text)?;
            Ok(text.len() <= 64 && text.trim() == expected)
        }
        if !matches_marker(&catalog, "1")? { return Ok(0); }
        let mut enabled = 0;
        for device in Device::ALL {
            let marker = dir.join(format!("{}.module", device.id()));
            if matches_marker(&marker, device.id()).unwrap_or(false) {
                enabled |= 1 << device as u8;
            }
        }
        Ok(enabled)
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
    assert_eq!(mask(), ALL_DEVICES);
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

#[test]
fn malformed_device_markers_do_not_disable_other_modules() {
    use std::fs;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target")
        .join(format!("redline-damaged-selection-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let catalog = dir.join("catalog-v1");
    fs::write(&catalog, "1").unwrap();
    for device in Device::ALL {
        fs::write(dir.join(format!("{}.module", device.id())), device.id()).unwrap();
    }
    for device in Device::ALL {
        let path = dir.join(format!("{}.module", device.id()));
        let others = ALL_DEVICES ^ (1 << device as u8);
        for bad in [b"\xff".as_slice(), &[b'x'; 65], b"", b"wrong"] {
            fs::write(&path, bad).unwrap();
            assert_eq!(Selection::at(Some(&dir)).enabled, others);
        }
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(Selection::at(Some(&dir)).enabled, others);
        fs::remove_dir(&path).unwrap();
        fs::write(&path, device.id()).unwrap();
    }
    assert_eq!(Selection::at(Some(&dir)).enabled, ALL_DEVICES);
    fs::write(&catalog, [0xff]).unwrap();
    assert_eq!(Selection::at(Some(&dir)).enabled, 0);
    for device in Device::ALL {
        fs::remove_file(dir.join(format!("{}.module", device.id()))).unwrap();
    }
    fs::remove_file(catalog).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[cfg(all(test, windows))]
mod isolation;

fn module_directory() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("Hardware"))
}

fn catalog() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../hardware/catalog.txt").lines().filter_map(|line| {
        let (id, rest) = line.split_once('|')?;
        let (name, _) = rest.split_once('|')?;
        Some((id, name))
    })
}

#[cfg(all(test, windows))]
#[test]
fn catalog_matches_runtime_crates_and_packaging() {
    let lines: Vec<_> = include_str!("../hardware/catalog.txt").lines().collect();
    assert_eq!(lines.len(), Device::ALL.len());
    assert!(lines.len() <= u16::BITS as usize);
    let mut stems = std::collections::HashSet::new();
    for (index, (device, line)) in Device::ALL.into_iter().zip(lines).enumerate() {
        assert_eq!(device as usize, index);
        let columns: Vec<_> = line.split('|').collect();
        assert_eq!(columns.len(), 3);
        assert_eq!(columns[0], device.id());
        assert_eq!(columns[1], device.catalog_name());
        assert!(!columns[1].trim().is_empty());
        let stem = columns[2];
        let key = stem.to_ascii_lowercase();
        assert!(stems.insert(key.clone()));
        assert_eq!(device.binary().0, format!("Redline{stem}.dll"));
        assert!(include_str!("../Cargo.toml").contains(&format!("\"hardware/{key}\"")));
        assert!(include_str!("../build.cmd").contains(&format!("redline_{key}.dll")));
        assert!(include_str!("../installer/redline.wxs").contains(
            &format!("Source=\"$({stem}Backend)\" Name=\"Redline{stem}.dll\"")));
    }
}

pub fn print_inventory() {
    for (id, name) in catalog() {
        if let Some(device) = Device::ALL.into_iter().find(|device| device.id() == id) {
            println!("{id}: {} ({name})", if device.enabled() { "enabled" } else { "omitted" });
        }
    }
}

#[cfg(windows)]
mod loader {
    pub(super) type Entry = unsafe extern "system" fn() -> isize;
    use super::{module_directory, Device};
    use crate::Result;
    use std::{ffi::CStr, os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::{Foundation::{FreeLibrary, HMODULE}, System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    }};

    pub(super) struct Library(HMODULE);

    impl Drop for Library {
        fn drop(&mut self) {
            unsafe { FreeLibrary(self.0) };
        }
    }

    fn checked_path(folder: &std::path::Path, file: &str) -> Result<std::path::PathBuf> {
        use std::os::windows::fs::MetadataExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
        let path = folder.join(file);
        let inspect = |path: &std::path::Path| std::fs::symlink_metadata(path).map_err(|error| {
            match error.kind() {
                std::io::ErrorKind::NotFound => format!("Missing {file}. Restore the matching Hardware folder or repair Redline."),
                std::io::ErrorKind::PermissionDenied => format!("Cannot read {file}. Check access to the Hardware folder."),
                _ => format!("Cannot inspect {file}. {error}"),
            }
        });
        let dir = inspect(folder)?;
        if !dir.is_dir() || dir.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("Hardware must be a local directory without redirection.".into());
        }
        let binary = inspect(&path)?;
        if !binary.is_file() || binary.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || binary.len() == 0
        {
            return Err(format!("Invalid {file}. Restore it from the same Redline build.").into());
        }
        Ok(path)
    }

    #[test]
    fn module_preflight_requires_a_regular_nonempty_file() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/validation/astra")
            .join(format!("module-path-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert!(checked_path(&folder, ".").is_err());
        let file = folder.join("fixture.dll");
        std::fs::write(&file, []).unwrap();
        assert!(checked_path(&folder, "fixture.dll").is_err());
        std::fs::write(&file, b"fixture").unwrap();
        assert_eq!(checked_path(&folder, "fixture.dll").unwrap(), file);
        std::fs::remove_file(file).unwrap();
        let error = checked_path(&folder, "fixture.dll").unwrap_err().to_string();
        assert!(error.contains("Missing fixture.dll") && error.contains("repair"));
        std::fs::remove_dir(&folder).unwrap();
        assert_eq!(checked_path(&folder, "fixture.dll").unwrap_err().to_string(), error);
    }

    impl Library {
        pub(super) fn load(device: Device) -> Result<Self> {
            let (file, expected) = device.binary();
            let folder = module_directory().ok_or("Could not locate the hardware modules.")?;
            let path = checked_path(&folder, file)?;
            let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
            let library = unsafe { LoadLibraryExW(
                path.as_ptr(), null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            ) };
            if library.is_null() {
                let error = std::io::Error::last_os_error();
                let advice = match error.raw_os_error() {
                    Some(193) => "Restore the matching 64-bit module.",
                    Some(126) => "Repair the installation to restore missing dependencies.",
                    _ => "Check the Hardware folder and retry.",
                };
                return Err(format!("{file} could not load. {advice} {error}").into());
            }
            let library = Self(library);
            type Role = unsafe extern "C" fn() -> u64;
            let role = library.entry(c"redline_module_role_v1")
                .map_err(|_| format!("{file} needs a matching Redline release."))?;
            let identify = unsafe { std::mem::transmute::<Entry, Role>(role) };
            if unsafe { identify() }.to_le_bytes() != *expected {
                return Err(format!("{file} belongs to a different device. Repair Redline.").into());
            }
            Ok(library)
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
pub(crate) mod firefly;
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) mod headset;

#[cfg(windows)]
pub mod keyboard;
