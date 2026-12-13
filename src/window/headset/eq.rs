use super::audio;
use crate::{
    eq_dsp::Curve,
    eq_shared::{SharedCurve, CLSID_TEXT},
    Result,
};
use std::{
    fs, io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::HWND,
    System::{Com::CoTaskMemFree, Registry::*},
    UI::{
        Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath, ShellExecuteW},
        WindowsAndMessaging::*,
    },
};

pub const FILE: &str = "headset-eq.txt";
pub const FREQUENCIES: [&str; 10] = [
    "32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
pub const PRESETS: [(&str, [i8; 10]); 4] = [
    ("Flat", [0; 10]),
    ("Bass boost", [5, 6, 4, 1, 0, 0, 0, 0, 0, 0]),
    ("Voice clarity", [-4, -3, -2, 0, 2, 3, 5, 3, 1, 0]),
    ("Game detail", [-3, -2, -1, 0, 0, 1, 3, 4, 3, 1]),
];

const DLL: &[u8] = include_bytes!(env!("REDLINE_EQ_DLL"));
const NAME: &str = "Redline Headset EQ";
const DEFAULT_MODE: &str = "{C18E2F7E-933D-4965-B7D1-1EEF228D2AF3}";

#[derive(Clone, Copy)]
struct Slot {
    binding: &'static str,
    composite: &'static str,
    modes: &'static str,
}

const PLAYBACK_SLOTS: [Slot; 2] = [
    Slot {
        binding: "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7",
        composite: "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15",
        modes: "{d3993a3f-99c2-4402-b5ec-a92a0367664b},7",
    },
    Slot {
        binding: "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},6",
        composite: "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},14",
        modes: "{d3993a3f-99c2-4402-b5ec-a92a0367664b},6",
    },
];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Profile {
    pub enabled: bool,
    pub bands: [i8; 10],
}

impl Profile {
    pub fn parse(value: &str) -> Result<Self> {
        let (enabled, values) = value
            .trim()
            .split_once('\n')
            .ok_or("Invalid headset EQ preset.")?;
        let enabled = match enabled.trim_end_matches('\r') {
            "1" => true,
            "0" => false,
            _ => return Err("Invalid headset EQ switch value.".into()),
        };
        let mut items = values.split_whitespace();
        let mut bands = [0; 10];
        for band in &mut bands {
            *band = items
                .next()
                .and_then(|value| value.parse::<i8>().ok())
                .filter(|value| (-12..=12).contains(value))
                .ok_or("A headset EQ preset needs ten gains from -12 to +12 dB.")?;
        }
        if items.next().is_some() {
            return Err("A headset EQ preset needs exactly ten bands.".into());
        }
        Ok(Self { enabled, bands })
    }

    pub fn read() -> Result<Self> {
        match fs::read_to_string(crate::profile_path()?.with_file_name(FILE)) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.into()),
        }
    }

    fn save(self) -> Result<()> {
        let bands = self.bands.map(|gain| gain.to_string()).join(" ");
        crate::devices::put_file(FILE, &format!("{}\n{bands}\n", u8::from(self.enabled)))
    }

    fn signal(self) -> u64 {
        Curve {
            enabled: self.enabled,
            bands: self.bands,
        }
        .pack()
    }
}

pub fn apply(profile: Profile) -> Result<&'static str> {
    profile.save()?;
    super::super::profile_backup::save_section(super::super::profile_backup::Section::HeadsetEq)?;
    SharedCurve::publish(profile.signal())?;
    if !profile.enabled {
        return Ok("EQ saved and bypassed.");
    }
    let guid = audio::render_guid().map_err(|error| format!("EQ saved. {error}"))?;
    if !linked(&guid)? {
        return Ok("EQ saved. Use Enable Windows EQ once to connect this headset output.");
    }
    Ok("EQ saved and sent to the Virtuoso SE playback effect.")
}

pub fn request_install(root: HWND) -> Result<&'static str> {
    audio::render_guid()?;
    SharedCurve::publish(Profile::read()?.signal())?;
    let exe: Vec<_> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let status = unsafe {
        ShellExecuteW(
            root,
            windows_sys::core::w!("runas"),
            exe.as_ptr(),
            windows_sys::core::w!("--install-headset-eq"),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if status as usize <= 32 {
        return Err("Windows did not start Redline’s audio effect setup.".into());
    }
    Ok("Redline’s Windows audio setup is open.")
}

fn endpoint_key(guid: &str) -> String {
    format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render\{guid}\FxProperties")
}

fn linked(guid: &str) -> Result<bool> {
    let Some(key) = Key::open(&endpoint_key(guid), KEY_QUERY_VALUE)? else {
        return Ok(false);
    };
    Ok(owned_slot(&key)?.is_some())
}

fn install() -> Result<()> {
    // Resolve the target again after elevation. No arbitrary DLL path, endpoint
    // GUID, profile value, or registry key is accepted on the command line.
    let guid = audio::render_guid()?;
    let path = endpoint_key(&guid);
    if let Some(key) = Key::open(&path, KEY_QUERY_VALUE)? {
        choose_slot(&key)?;
    }
    let folder = install_directory()?.join("Redline");
    fs::create_dir_all(&folder)?;
    check_install_path(&folder)?;
    let dll = folder.join("RedlineHeadsetEq.dll");
    if dll.try_exists()? {
        check_install_path(&dll)?;
        if fs::read(&dll)? != DLL {
            crate::settings::atomic_write(&dll, DLL).map_err(|error| format!(
                "Windows could not update the Redline audio effect. Close playback applications and retry. {error}"
            ))?;
        }
    } else {
        crate::settings::atomic_write(&dll, DLL)?;
    }

    let com = Key::create(&format!(
        r"SOFTWARE\Classes\CLSID\{CLSID_TEXT}\InprocServer32"
    ))?;
    com.set_text("", &dll.to_string_lossy())?;
    com.set_text("ThreadingModel", "Both")?;

    let engine = Key::create(&format!(
        r"SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\{CLSID_TEXT}"
    ))?;
    engine.set_text("FriendlyName", NAME)?;
    engine.set_text("Copyright", "Redline")?;
    engine.set_text("APOInterface0", "{FD7F2B29-24D0-4B5C-B177-592C39F9CA10}")?;
    for (key, value) in [
        ("MajorVersion", 1),
        ("MinorVersion", 0),
        ("Flags", 15),
        ("MinInputConnections", 1),
        ("MaxInputConnections", 1),
        ("MinOutputConnections", 1),
        ("MaxOutputConnections", 1),
        ("MaxInstances", u32::MAX),
        ("NumAPOInterfaces", 1),
    ] {
        engine.set(key, REG_DWORD, &value.to_le_bytes())?;
    }

    let key = Key::create(&path)?;
    let slot = choose_slot(&key)?;
    let add_modes = !key.exists(slot.modes)?;
    if add_modes {
        let mode: Vec<_> = DEFAULT_MODE
            .encode_utf16()
            .chain([0, 0])
            .flat_map(u16::to_le_bytes)
            .collect();
        key.set(slot.modes, REG_MULTI_SZ, &mode)?;
    }
    if let Err(error) = key.set_text(slot.binding, CLSID_TEXT) {
        if add_modes {
            let _ = key.delete(slot.modes);
        }
        return Err(error);
    }
    Ok(())
}

fn owned_slot(key: &Key) -> Result<Option<Slot>> {
    for slot in PLAYBACK_SLOTS {
        if key
            .text(slot.binding)?
            .is_some_and(|value| value.eq_ignore_ascii_case(CLSID_TEXT))
            && !key.exists(slot.composite)?
        {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

fn choose_slot(key: &Key) -> Result<Slot> {
    if let Some(slot) = owned_slot(key)? {
        return Ok(slot);
    }
    for slot in PLAYBACK_SLOTS {
        if !key.exists(slot.binding)? && !key.exists(slot.composite)? {
            return Ok(slot);
        }
    }
    Err("Both Windows playback effect slots are occupied. Redline preserved the existing headset effects.".into())
}

fn check_install_path(path: &std::path::Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    if fs::symlink_metadata(path)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Windows reported a redirected Redline component path.".into());
    }
    Ok(())
}

fn install_directory() -> Result<PathBuf> {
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

pub fn install_dialog() -> Result<()> {
    let outcome = install();
    let (message, icon) = match &outcome {
        Ok(()) => ("Redline registered its playback effect for the Virtuoso SE. Reopen audio apps or reconnect the headset if Windows needs to reload the audio stream.".into(), MB_ICONINFORMATION),
        Err(error) => (error.to_string(), MB_ICONERROR),
    };
    unsafe {
        MessageBoxW(
            null_mut(),
            super::wide(&message).as_ptr(),
            windows_sys::core::w!("Redline Headset EQ"),
            MB_OK | icon,
        )
    };
    outcome
}

struct Key(HKEY);

impl Key {
    fn open(path: &str, access: u32) -> Result<Option<Self>> {
        let mut key = null_mut();
        let code = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                super::wide(path).as_ptr(),
                0,
                access | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if code == 2 || code == 3 {
            return Ok(None);
        }
        check(code)?;
        Ok(Some(Self(key)))
    }

    fn create(path: &str) -> Result<Self> {
        let mut key = null_mut();
        check(unsafe {
            RegCreateKeyExW(
                HKEY_LOCAL_MACHINE,
                super::wide(path).as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_QUERY_VALUE | KEY_WOW64_64KEY,
                null(),
                &mut key,
                null_mut(),
            )
        })?;
        Ok(Self(key))
    }

    fn exists(&self, name: &str) -> Result<bool> {
        let mut bytes = 0;
        let code = unsafe {
            RegQueryValueExW(
                self.0,
                super::wide(name).as_ptr(),
                null(),
                null_mut(),
                null_mut(),
                &mut bytes,
            )
        };
        if code == 2 {
            return Ok(false);
        }
        check(code)?;
        Ok(true)
    }

    fn text(&self, name: &str) -> Result<Option<String>> {
        let mut buffer = [0u16; 1024];
        let mut length = std::mem::size_of_val(&buffer) as u32;
        let code = unsafe {
            RegGetValueW(
                self.0,
                null(),
                super::wide(name).as_ptr(),
                RRF_RT_REG_SZ,
                null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut length,
            )
        };
        if code == 2 || code == 1630 {
            return Ok(None);
        }
        check(code)?;
        let end = buffer
            .iter()
            .position(|&word| word == 0)
            .unwrap_or(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..end])))
    }

    fn set(&self, name: &str, kind: u32, value: &[u8]) -> Result<()> {
        check(unsafe {
            RegSetValueExW(
                self.0,
                super::wide(name).as_ptr(),
                0,
                kind,
                value.as_ptr(),
                value.len() as u32,
            )
        })
    }

    fn set_text(&self, name: &str, value: &str) -> Result<()> {
        let value: Vec<_> = value
            .encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        self.set(name, REG_SZ, &value)
    }

    fn delete(&self, name: &str) -> Result<()> {
        check(unsafe { RegDeleteValueW(self.0, super::wide(name).as_ptr()) })
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        unsafe { RegCloseKey(self.0) };
    }
}

fn check(code: u32) -> Result<()> {
    if code != 0 {
        return Err(io::Error::from_raw_os_error(code as i32).into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_eq_preset_validates_and_packs_all_ten_bands() {
        let profile = Profile::parse("1\r\n1 2 3 4 5 6 7 8 9 -12\n").unwrap();
        assert_eq!(Curve::unpack(profile.signal()).bands, profile.bands);
        assert!(Profile::parse("1\n0 0 0 0 0 0 0 0 0 13").is_err());
        assert!(Profile::parse("1\n0 0 0 0 0 0 0 0 0").is_err());
    }

    #[test]
    fn native_component_is_bundled_and_binding_is_render_only() {
        assert!(DLL.starts_with(b"MZ"));
        assert!(endpoint_key("{12345678-1234-1234-1234-123456789abc}").contains(r"\Audio\Render\"));
    }

    #[test]
    fn windows_loads_the_bundled_com_factory_without_installation() {
        use std::{ffi::c_void, mem::transmute};
        use windows_sys::{
            core::GUID,
            Win32::{
                Foundation::FreeLibrary,
                System::LibraryLoader::{GetProcAddress, LoadLibraryW},
            },
        };
        type Raw = *mut c_void;
        #[repr(C)]
        struct Factory {
            query: usize,
            add: usize,
            release: unsafe extern "system" fn(Raw) -> u32,
            create: unsafe extern "system" fn(Raw, Raw, *const GUID, *mut Raw) -> i32,
        }
        #[repr(C)]
        struct Effect {
            query: unsafe extern "system" fn(Raw, *const GUID, *mut Raw) -> i32,
            add: usize,
            release: unsafe extern "system" fn(Raw) -> u32,
            reset: usize,
            latency: unsafe extern "system" fn(Raw, *mut i64) -> i32,
        }
        #[repr(C)]
        struct Configuration {
            unknown: [usize; 3],
            lock: unsafe extern "system" fn(
                Raw,
                u32,
                *const *const Connection,
                u32,
                *const *const Connection,
            ) -> i32,
            unlock: unsafe extern "system" fn(Raw) -> i32,
        }
        #[repr(C)]
        struct Realtime {
            unknown: [usize; 3],
            process:
                unsafe extern "system" fn(Raw, u32, *const *const Buffer, u32, *const *mut Buffer),
        }
        #[repr(C)]
        struct Connection {
            kind: u32,
            address: usize,
            max_frames: u32,
            media: Raw,
            signature: u32,
        }
        #[repr(C)]
        struct Buffer {
            address: *mut f32,
            frames: u32,
            flags: u32,
            signature: u32,
        }
        #[repr(C)]
        struct Media {
            unknown_and_query: [usize; 6],
            format: unsafe extern "system" fn(Raw, *mut Format) -> i32,
        }
        #[repr(C)]
        struct Format {
            subtype: GUID,
            channels: u32,
            bytes: u32,
            bits: u32,
            rate: f32,
            mask: u32,
        }
        unsafe extern "system" fn stereo(_: Raw, out: *mut Format) -> i32 {
            out.write(Format {
                subtype: GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71),
                channels: 2,
                bytes: 4,
                bits: 32,
                rate: 48_000.0,
                mask: 3,
            });
            0
        }
        let file = super::super::wide(env!("REDLINE_EQ_DLL"));
        unsafe {
            let library = LoadLibraryW(file.as_ptr());
            assert!(!library.is_null());
            let factory_fn: unsafe extern "system" fn(*const GUID, *const GUID, *mut Raw) -> i32 =
                transmute(
                    GetProcAddress(library, windows_sys::core::s!("DllGetClassObject")).unwrap(),
                );
            let class = GUID::from_u128(crate::eq_shared::CLSID_VALUE);
            let factory_iid = GUID::from_u128(0x00000001_0000_0000_c000_000000000046);
            let effect_iid = GUID::from_u128(0xfd7f2b29_24d0_4b5c_b177_592c39f9ca10);
            let rt_iid = GUID::from_u128(0x9e1d6a6d_ddbc_4e95_a4c7_ad64ba37846c);
            let conf_iid = GUID::from_u128(0x0e5ed805_aba6_49c3_8f9a_2b8c889c4fa8);
            let mut factory = null_mut();
            assert_eq!(factory_fn(&class, &factory_iid, &mut factory), 0);
            let factory_table = &**factory.cast::<*const Factory>();
            let mut effect = null_mut();
            assert_eq!(
                (factory_table.create)(factory, null_mut(), &effect_iid, &mut effect),
                0
            );
            let effect_table = &**effect.cast::<*const Effect>();
            let mut latency = -1;
            assert_eq!((effect_table.latency)(effect, &mut latency), 0);
            assert_eq!(latency, 0);
            let mut rt = null_mut();
            assert_eq!((effect_table.query)(effect, &rt_iid, &mut rt), 0);
            assert_ne!(rt, effect);
            let mut conf = null_mut();
            assert_eq!((effect_table.query)(effect, &conf_iid, &mut conf), 0);
            let conf_table = &**conf.cast::<*const Configuration>();
            let media = &Media {
                unknown_and_query: [0; 6],
                format: stereo,
            };
            let mut pointer = media as *const Media;
            let connection = Connection {
                kind: 0,
                address: 0,
                max_frames: 128,
                media: (&mut pointer as *mut *const Media).cast(),
                signature: u32::from_be_bytes(*b"ACDS"),
            };
            let channel = &connection as *const Connection;
            assert_eq!((conf_table.lock)(conf, 1, &channel, 1, &channel), 0);
            let mut left_only = [0.0; 256];
            left_only
                .iter_mut()
                .step_by(2)
                .for_each(|sample| *sample = 0.25);
            let mut destination = [1.0; 256];
            let input = Buffer {
                address: left_only.as_mut_ptr(),
                frames: 128,
                flags: 1,
                signature: u32::from_be_bytes(*b"ACPS"),
            };
            let mut output = Buffer {
                address: destination.as_mut_ptr(),
                frames: 0,
                flags: 0,
                signature: input.signature,
            };
            let rt_processor = &**rt.cast::<*const Realtime>();
            (rt_processor.process)(
                rt,
                1,
                &(&input as *const Buffer),
                1,
                &(&mut output as *mut Buffer),
            );
            assert_eq!((output.frames, output.flags), (128, 1));
            assert!(destination
                .iter()
                .skip(1)
                .step_by(2)
                .all(|&sample| sample == 0.0));
            assert!(destination
                .iter()
                .step_by(2)
                .any(|sample| sample.is_finite() && *sample != 0.0));
            assert_eq!((conf_table.unlock)(conf), 0);
            let conf_unknown = &**conf.cast::<*const Effect>();
            (conf_unknown.release)(conf);
            let rt_table = &**rt.cast::<*const Effect>();
            (rt_table.release)(rt);
            (effect_table.release)(effect);
            (factory_table.release)(factory);
            FreeLibrary(library);
        }
    }
}
