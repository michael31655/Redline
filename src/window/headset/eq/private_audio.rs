use super::audio::playback::Outputs;
use super::{
    audio, check, check_install_path, endpoint_key, equalizer_apo, install_directory, Effect,
    Key, Profile, SharedCurve, SharedParametric, Slot, DEFAULT_MODE, PLAYBACK_SLOTS,
};
use crate::Result;
use std::{fmt::Write, fs, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HWND, WAIT_OBJECT_0},
    System::{
        Registry::{KEY_ENUMERATE_SUB_KEYS, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_MULTI_SZ},
        Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE},
    },
    UI::{Shell::{ShellExecuteExW, SHELLEXECUTEINFOW, SEE_MASK_NOCLOSEPROCESS}, WindowsAndMessaging::SW_HIDE},
};

const OWNER: &str = r"SOFTWARE\Redline\PrivateEq";
const JOURNAL: &str = r"SOFTWARE\Redline\PrivateEq\Endpoints";
const COM_SERVER: &str = r"SOFTWARE\Classes\CLSID\{EC1CC9CE-FAED-4822-828A-82A81A6F018F}\InprocServer32";
const INITIAL_CONFIG: &str = "# Managed by Redline. Playback EQ starts bypassed.\n";
const MAX_ENCODED_PROFILE: usize = 4096;

pub(super) struct Engine {
    root: PathBuf,
    config: PathBuf,
}

impl Engine {
    pub(super) fn find() -> Result<Option<Self>> {
        let Some(key) = Key::open(OWNER, KEY_QUERY_VALUE)? else { return Ok(None) };
        let Some(registered) = key.text("LibraryPath")? else { return Ok(None) };
        let root = install_directory()?.join("Redline");
        let components = root.join("Components");
        let directory = components.join("EqualizerAPO");
        let config_dir = directory.join("config");
        let library = directory.join("EqualizerAPO.dll");
        let config = config_dir.join("config.txt");
        if !registered.eq_ignore_ascii_case(&library.to_string_lossy()) {
            return Err("The private EQ registration points outside Redline’s installed files.".into());
        }
        for path in [&root, &components, &directory, &config_dir, &library, &config] {
            check_install_path(path)?;
        }
        let engine_key = Key::open(r"SOFTWARE\EqualizerAPO", KEY_QUERY_VALUE)?
            .ok_or("The private EQ configuration is missing. Repair Redline Setup.")?;
        if Path::new(&engine_key.text("ConfigPath")?.unwrap_or_default()) != config_dir
            || equalizer_apo::Installation::find()?.is_none()
        {
            return Err("The private EQ registration has changed. Repair Redline Setup.".into());
        }
        Ok(Some(Self { root, config }))
    }

    pub(super) fn current_config(&self) -> Result<String> {
        equalizer_apo::read_config(&self.config)
    }

    pub(super) fn attach_connected(&self) -> Result<()> {
        let _access = lock(&self.root)?;
        Outputs::connected()?.attach(bind)
    }

    pub(super) fn apply(&self, profile: Profile, owner: HWND) -> Result<&'static str> {
        let active = if profile.enabled { Outputs::required()? } else { Outputs::default() };
        let ids = active.filter_ids(journalled_binding)?;
        let desired = equalizer_apo::update(INITIAL_CONFIG, &ids, profile)?;
        let token = if profile.enabled { active.token() } else { "-".to_string() };
        if active.needs_binding(journalled_binding)? || !config_equals(&self.config, &desired)? {
            request_elevation(&self.root, &token, profile, owner)?;
            // Older installed helpers may still bind only one output.
            if profile.enabled { Outputs::required()?.check_token(&token)?; }
            active.verify(journalled_binding)?;
            if !config_equals(&self.config, &desired)? {
                return Err("EQ saved. The installed audio helper did not apply the current output selection.".into());
            }
        }
        SharedCurve::publish(Effect::Playback, 0)?;
        SharedParametric::publish(None)?;
        Ok(active.saved_message())
    }
}

fn config_equals(path: &std::path::Path, expected: &str) -> Result<bool> {
    use std::io::Read;
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(8192).read_to_end(&mut bytes)?;
    Ok(bytes == expected.as_bytes())
}

fn lock(root: &Path) -> Result<fs::File> {
    use windows_sys::Win32::Storage::FileSystem::{DELETE, FILE_FLAG_DELETE_ON_CLOSE};
    check_install_path(root)?;
    Ok(fs::OpenOptions::new().read(true).write(true).create(true)
        .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
        .share_mode(0).custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(root.join("private-eq.lock"))?)
}

fn request_elevation(root: &std::path::Path, guid: &str, profile: Profile, owner: HWND) -> Result<()> {
    let exe = super::verified_executable(root)?;
    let mut hex = String::new();
    for byte in profile.encode().bytes() {
        write!(hex, "{byte:02x}")?;
    }
    run_helper(&exe, &format!("--apply-private-audio {guid} {hex}"), owner)
        .map_err(|e| format!("EQ saved. {e}").into())
}

pub(super) fn run_helper(exe: &Path, arguments: &str, owner: HWND) -> Result<()> {
    let exe: Vec<_> = std::os::windows::ffi::OsStrExt::encode_wide(exe.as_os_str()).chain([0]).collect();
    let arguments = super::super::wide(arguments);
    let mut request = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: owner,
        lpVerb: windows_sys::core::w!("runas"),
        lpFile: exe.as_ptr(),
        lpParameters: arguments.as_ptr(),
        nShow: SW_HIDE,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { ShellExecuteExW(&mut request) } == 0 || request.hProcess.is_null() {
        return Err("Windows did not approve applying it.".into());
    }
    let mut exit = 1;
    let finished = unsafe {
        let wait = WaitForSingleObject(request.hProcess, INFINITE);
        let code = GetExitCodeProcess(request.hProcess, &mut exit);
        CloseHandle(request.hProcess);
        wait == WAIT_OBJECT_0 && code != 0 && exit == 0
    };
    if !finished {
        return Err("The installed playback helper could not apply it. Check the installed version and reconnect the headset.".into());
    }
    Ok(())
}

fn decode_profile(encoded: &str) -> Result<Profile> {
    if encoded.len() > MAX_ENCODED_PROFILE || !encoded.len().is_multiple_of(2) || !encoded.bytes().all(|ch| ch.is_ascii_hexdigit()) {
        return Err("Invalid private EQ profile encoding.".into());
    }
    let bytes = (0..encoded.len()).step_by(2)
        .map(|index| u8::from_str_radix(&encoded[index..index + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Profile::parse(std::str::from_utf8(&bytes)?)
}

pub(crate) fn apply_elevated(guid: &str, encoded: &str) -> Result<()> {
    super::super::require_headset()?;
    let profile = decode_profile(encoded)?;
    let engine = Engine::find()?.ok_or("The private Equalizer APO engine is not installed.")?;
    let _access = lock(&engine.root)?;
    let targets = if profile.enabled {
        // Resolve again in this process. The caller's token never supplies
        // a path or the list of outputs to modify.
        let active = Outputs::required()?;
        active.check_token(guid)?;
        active.attach(bind)?;
        active.verify(journalled_binding)?;
        active
    } else if guid == "-" {
        Outputs::default()
    } else {
        return Err("Invalid bypass request.".into());
    };
    let ids = targets.filter_ids(journalled_binding)?;
    let output = equalizer_apo::update(INITIAL_CONFIG, &ids, profile)?;
    if !config_equals(&engine.config, &output)? {
        crate::settings::atomic_write(&engine.config, output.as_bytes())?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Binding {
    index: usize,
    added_modes: bool,
}

impl Binding {
    fn parse(text: &str) -> Option<Self> {
        let (index, modes) = text.split_once(':')?;
        let index = index.parse::<usize>().ok()?;
        PLAYBACK_SLOTS.get(index)?;
        let added_modes = match modes {
            "0" => false,
            "1" => true,
            _ => return None,
        };
        Some(Self { index, added_modes })
    }
}

fn journal(guid: &str, access: u32) -> Result<Option<Key>> {
    Key::open(&format!(r"{JOURNAL}\{guid}"), access)
}

fn owned_binding(key: &Key, slot: Slot) -> Result<bool> {
    Ok(!key.exists(slot.composite)? && key.text(slot.binding)?
        .is_some_and(|value| value.eq_ignore_ascii_case(equalizer_apo::POST_MIX)))
}

pub(super) fn journalled_binding(guid: &str) -> Result<bool> {
    let Some(record) = journal(guid, KEY_QUERY_VALUE)? else { return Ok(false) };
    let Some(binding) = record.text("Binding")?.and_then(|text| Binding::parse(&text)) else { return Ok(false) };
    let Some(endpoint) = Key::open(&endpoint_key(Effect::Playback, guid), KEY_QUERY_VALUE)? else { return Ok(false) };
    owned_binding(&endpoint, PLAYBACK_SLOTS[binding.index])
}

fn bind(guid: &str) -> Result<()> {
    if !audio::is_guid(guid) {
        return Err("Windows returned an invalid playback endpoint.".into());
    }
    if journalled_binding(guid)? {
        return Ok(());
    }
    let endpoint = Key::create(&endpoint_key(Effect::Playback, guid))?;
    let prior = journal(guid, KEY_QUERY_VALUE)?.map(|key| key.text("Binding")).transpose()?
        .flatten().and_then(|text| Binding::parse(&text));
    let mut available = None;
    for (index, slot) in PLAYBACK_SLOTS.into_iter().enumerate() {
        if endpoint.exists(slot.composite)? {
            continue;
        }
        let previous = endpoint.text(slot.binding)?;
        if !endpoint.exists(slot.binding)?
            || previous.as_deref().is_some_and(|value| value.eq_ignore_ascii_case(Effect::Playback.clsid()))
        {
            available = Some((index, slot));
            break;
        }
    }
    let (index, slot) = available.ok_or("The Virtuoso SE has no free playback effect slot.")?;
    let added_modes = !endpoint.exists(slot.modes)?
        || prior.is_some_and(|binding| binding.index == index && binding.added_modes);
    let record = Key::create(&format!(r"{JOURNAL}\{guid}"))?;
    record.set_text("Binding", &format!("{index}:{}", u8::from(added_modes)))?;
    let result = (|| {
        if added_modes && !endpoint.exists(slot.modes)? {
            endpoint.set(slot.modes, REG_MULTI_SZ, &default_modes())?;
        }
        if endpoint.exists(slot.composite)?
            || (endpoint.exists(slot.binding)? && !endpoint.text(slot.binding)?
                .is_some_and(|value| value.eq_ignore_ascii_case(Effect::Playback.clsid())))
        {
            return Err("The Virtuoso SE effect slot changed during setup.".into());
        }
        endpoint.set_text(slot.binding, equalizer_apo::POST_MIX)
    })();
    if result.is_err() {
        if added_modes {
            let _ = remove_default_modes(&endpoint, slot);
        }
        let _ = record.delete("Binding");
    }
    result
}

fn default_modes() -> Vec<u8> {
    DEFAULT_MODE.encode_utf16().chain([0, 0]).flat_map(u16::to_le_bytes).collect()
}

pub(crate) fn detach() -> Result<()> {
    let Some(owner) = Key::open(OWNER, KEY_QUERY_VALUE)? else { return Ok(()) };
    let Some(owned_path) = owner.text("LibraryPath")? else { return Ok(()) };
    if let Some(current) = Key::open(COM_SERVER, KEY_QUERY_VALUE)?.map(|key| key.text("")).transpose()?.flatten() {
        if !current.eq_ignore_ascii_case(&owned_path) {
            return Ok(());
        }
    }
    if owned_path.is_empty() {
        return Ok(());
    }
    let _access = lock(&install_directory()?.join("Redline"))?;
    let Some(records) = Key::open(JOURNAL, KEY_ENUMERATE_SUB_KEYS)? else { return Ok(()) };
    for guid in records.subkeys()?.into_iter().filter(|guid| audio::is_guid(guid)) {
        let Some(record) = journal(&guid, KEY_QUERY_VALUE | KEY_SET_VALUE)? else { continue };
        let Some(binding) = record.text("Binding")?.and_then(|text| Binding::parse(&text)) else { continue };
        let path = endpoint_key(Effect::Playback, &guid);
        if let Some(endpoint) = Key::open(&path, KEY_QUERY_VALUE | KEY_SET_VALUE)? {
            let slot = PLAYBACK_SLOTS[binding.index];
            if owned_binding(&endpoint, slot)? {
                endpoint.delete(slot.binding)?;
                if binding.added_modes {
                    if let Err(error) = remove_default_modes(&endpoint, slot) {
                        let _ = endpoint.set_text(slot.binding, equalizer_apo::POST_MIX);
                        return Err(error);
                    }
                }
            } else if binding.added_modes && !endpoint.exists(slot.binding)? && !endpoint.exists(slot.composite)? {
                remove_default_modes(&endpoint, slot)?;
            }
        }
        record.delete("Binding")?;
        drop(record);
        let path = super::super::wide(&format!(r"{JOURNAL}\{guid}"));
        let _ = unsafe { windows_sys::Win32::System::Registry::RegDeleteKeyExW(
            windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE,
            path.as_ptr(),
            windows_sys::Win32::System::Registry::KEY_WOW64_64KEY,
            0,
        ) };
    }
    Ok(())
}

fn remove_default_modes(key: &Key, slot: Slot) -> Result<()> {
    use windows_sys::Win32::System::Registry::RegQueryValueExW;
    let expected = default_modes();
    let mut actual = vec![0; expected.len()];
    let mut bytes = actual.len() as u32;
    let mut kind = 0;
    let name = super::super::wide(slot.modes);
    let status = unsafe { RegQueryValueExW(
        key.0, name.as_ptr(), std::ptr::null(), &mut kind, actual.as_mut_ptr(), &mut bytes,
    ) };
    if matches!(status, 2 | 234) {
        return Ok(());
    }
    check(status)?;
    if kind == REG_MULTI_SZ && bytes as usize == expected.len() && actual == expected {
        key.delete(slot.modes)?;
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn validates_the_private_profile_and_binding_record() {
    let example = Profile { enabled: true, bands: [3; 10], ..Profile::default() };
    let hex: String = example.encode().bytes().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(decode_profile(&hex).unwrap(), example);
    assert!(decode_profile("xz").is_err());
    assert!(decode_profile("f").is_err());
    assert_eq!(Binding::parse("1:0"), Some(Binding { index: 1, added_modes: false }));
    assert_eq!(Binding::parse("2:1"), None);
    assert_eq!(Binding::parse("0:bad"), None);
}
