use super::audio::{self, playback::Outputs};
mod equalizer_apo;
mod private_audio;
pub(super) mod health;
mod restore;
pub(super) use restore::restore_native;
pub(crate) use private_audio::{apply_elevated as apply_private_audio, detach as detach_private_audio};
use crate::{
    eq_dsp::{Curve, Playback},
    eq_parametric::Parametric,
    eq_shared::{Effect, SharedCurve, SharedParametric},
    Result,
};
use std::{
    fs,
    io::{self, Read, Write},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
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
const APO_INTERFACE: &str = "{FD7F2B29-24D0-4B5C-B177-592C39F9CA10}";
const AUDIO_ENDPOINTS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio";
const DEFAULT_MODE: &str = "{C18E2F7E-933D-4965-B7D1-1EEF228D2AF3}";
const COMMUNICATIONS_MODE: &str = "{98951333-B9CD-48B1-A0A3-FF40682D73F7}";
pub const BOOST_FILE: &str = "headset-mic-boost.txt";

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

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Profile {
    pub enabled: bool,
    pub bands: [i8; 10],
    pub parametric: Option<Parametric>,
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
        if let Some((mode, config)) = values.split_once('\n') {
            if mode.trim_end_matches('\r') == "parametric" {
                let mut profile = Parametric::parse_config(config)?;
                profile.enabled = enabled;
                return Ok(Self { enabled, parametric: Some(profile), ..Self::default() });
            }
        }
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
        Ok(Self { enabled, bands, parametric: None })
    }

    pub fn read() -> Result<Self> {
        Self::read_path(&crate::profile_path()?.with_file_name(FILE))
    }

    fn read_path(path: &Path) -> Result<Self> {
        Ok(Self::existing(path)?.unwrap_or_default())
    }

    fn existing(path: &Path) -> Result<Option<Self>> {
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        Self::read_preset(file).map(Some)
    }

    fn read_preset(reader: impl Read) -> Result<Self> {
        const LIMIT: u64 = 64 * 1024;
        let mut text = String::new();
        reader.take(LIMIT + 1).read_to_string(&mut text)?;
        if text.len() as u64 > LIMIT {
            return Err("The saved EQ preset is larger than 64 KiB.".into());
        }
        Self::parse(&text)
    }

    fn encode(self) -> String {
        let values = self.parametric.map_or_else(
            || self.bands.map(|gain| gain.to_string()).join(" "),
            |profile| format!("parametric\n{}", profile.config()),
        );
        format!("{}\n{values}\n", u8::from(self.enabled))
    }

    fn save(self) -> Result<()> {
        crate::devices::put_file(FILE, &self.encode())
    }

    fn signal(self) -> u64 {
        Curve {
            enabled: self.enabled && self.parametric.is_none(),
            bands: self.bands,
        }
        .pack()
    }

    pub fn playback(self) -> Playback {
        self.parametric.map_or(Playback::Graphic(Curve { enabled: self.enabled, bands: self.bands }),
            |mut profile| {
                profile.enabled = self.enabled;
                Playback::Parametric(profile)
            })
    }

    pub fn from_config(text: &str) -> Result<Self> {
        Ok(Self { enabled: true, parametric: Some(Parametric::parse_config(text)?), ..Self::default() })
    }
}

pub const AUTOEQ_PRESETS: [&str; 3] = ["RTINGS parametric", "RTINGS fixed bands", "RTINGS gentle correction"];

pub fn virtuoso_autoeq(index: usize) -> Result<Profile> {
    let source = match index {
        0 | 2 => include_str!("../../../assets/autoeq-virtuoso-se.txt"),
        1 => include_str!("../../../assets/autoeq-virtuoso-se-fixed.txt"),
        _ => return Err("Unknown Virtuoso SE preset.".into()),
    };
    let mut profile = Profile::from_config(source)?;
    if index == 2 {
        if let Some(parametric) = profile.parametric.as_mut() {
            parametric.preamp *= 0.65;
            for filter in parametric.filters.iter_mut().flatten() {
                filter.db *= 0.65;
            }
        }
    }
    Ok(profile)
}

pub fn import_config(owner: HWND) -> Result<Option<Profile>> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut path = vec![0u16; 32_768];
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: windows_sys::core::w!("Equalizer presets (*.txt)\0*.txt\0"),
        lpstrTitle: windows_sys::core::w!("Import an AutoEq or Equalizer APO preset"),
        lpstrFile: path.as_mut_ptr(),
        nMaxFile: path.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
        ..Default::default()
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 { Ok(None) } else { Err(format!("Windows could not open the EQ preset picker ({error:#x}).").into()) };
    }
    let end = path.iter().position(|&unit| unit == 0).ok_or("Invalid EQ file path.")?;
    let path = std::ffi::OsString::from_wide(&path[..end]);
    const LIMIT: u64 = 64 * 1024;
    let mut input = Vec::new();
    fs::File::open(path)?.take(LIMIT + 1).read_to_end(&mut input)?;
    if input.len() as u64 > LIMIT {
        return Err("The EQ preset is larger than 64 KiB.".into());
    }
    let input = if let Some(bytes) = input.strip_prefix(&[0xff, 0xfe]) {
        let (words, tail) = bytes.as_chunks::<2>();
        if !tail.is_empty() {
            return Err("The EQ preset has an incomplete UTF-16 character.".into());
        }
        String::from_utf16(&words.iter().map(|&word| u16::from_le_bytes(word)).collect::<Vec<_>>())?
    } else {
        String::from_utf8(input)?
    };
    Profile::from_config(&input).map(Some)
}

pub(super) const SETUP_REQUIRED: &str = "Install audio via Redline Setup";
static PLAYBACK_WRITE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn apply(profile: Profile, owner: HWND) -> Result<&'static str> {
    let _guard = PLAYBACK_WRITE.lock().map_err(|_| "Restart Redline before saving EQ.")?;
    profile.save()?;
    super::super::profile_backup::save_section(super::super::profile_backup::Section::HeadsetEq)?;
    if let Some(engine) = private_audio::Engine::find()? {
        return engine.apply(profile, owner);
    }
    if let Some(installation) = equalizer_apo::Installation::find()? {
        return installation.apply(profile);
    }
    if !native_registered()? {
        return if profile.enabled {
            Err(format!("Preset saved. {SETUP_REQUIRED}.").into())
        } else {
            Ok("EQ saved. No playback engine installed.")
        };
    }
    let outputs = if profile.enabled {
        prepare_native_playback(owner).map_err(|error| format!("EQ saved. {error}"))?
    } else {
        Outputs::default()
    };
    publish_native(profile).map_err(|error| format!("Preset saved. {error}"))?;
    Ok(outputs.saved_message())
}

fn native_registered() -> Result<bool> {
    Ok(Key::open(&com_key(Effect::Playback), KEY_QUERY_VALUE)?.is_some())
}

fn publish_native(profile: Profile) -> Result<()> {
    SharedParametric::publish_playback(profile.signal(), profile.parametric.map(|mut parametric| {
        parametric.enabled = profile.enabled;
        parametric
    }))?;
    if !health::native_profile(profile)? {
        return Err("Playback settings did not match after writing. Check Redline Setup.".into());
    }
    Ok(())
}

fn prepare_native_playback(owner: HWND) -> Result<Outputs> {
    let outputs = Outputs::required()?;
    check_registration(Effect::Playback, &install_directory()?.join("Redline"), Some(DLL))?;
    if outputs.needs_binding(|id| linked(Effect::Playback, id))? {
        let exe = installed_helper(Effect::Playback)?;
        let token = outputs.token();
        private_audio::run_helper(&exe, &format!("--install-headset-eq {token}"), owner)?;
        Outputs::required()?.check_token(&token)?;
        outputs.verify(|id| linked(Effect::Playback, id))?;
    }
    Ok(outputs)
}

pub fn parse_boost(text: &str) -> Result<u8> {
    text.trim()
        .parse::<u8>()
        .ok()
        .filter(|&value| value <= 6)
        .ok_or_else(|| "Invalid microphone boost level.".into())
}

pub fn read_boost() -> Result<u8> {
    match fs::read_to_string(crate::profile_path()?.with_file_name(BOOST_FILE)) {
        Ok(value) => parse_boost(&value),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error.into()),
    }
}

pub fn apply_boost(value: u8, owner: HWND) -> Result<&'static str> {
    let value = parse_boost(&value.to_string())?;
    crate::devices::put_file(BOOST_FILE, &value.to_string())?;
    super::super::profile_backup::save_section(
        super::super::profile_backup::Section::HeadsetBoost,
    )?;
    if value == 0 && Key::open(r"SOFTWARE\Redline\Audio", KEY_QUERY_VALUE)?.is_none() {
        return Ok("Audio settings saved. Native mic boost is not installed.");
    }
    SharedCurve::publish(Effect::Capture, u64::from(value))?;
    if value == 0 {
        return Ok("Audio settings saved. Mic boost is off.");
    }
    let guid = audio::endpoint_guid(true).map_err(|error| format!("Mic boost saved. {error}"))?;
    if linked(Effect::Capture, &guid)? {
        check_registration(Effect::Capture, &install_directory()?.join("Redline"), Some(DLL))?;
        Ok("Audio settings saved. Mic boost sent to the capture effect.")
    } else {
        request_capture_binding(owner).map_err(|error| format!("Mic boost saved. {error}"))?;
        Ok("Mic boost saved. Approve Windows access for this microphone.")
    }
}

fn request_capture_binding(root: HWND) -> Result<()> {
    let arg = windows_sys::core::w!("--install-headset-boost");
    let exe: Vec<_> = installed_helper(Effect::Capture)?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let status = unsafe {
        ShellExecuteW(
            root,
            windows_sys::core::w!("runas"),
            exe.as_ptr(),
            arg,
            null(),
            SW_SHOWNORMAL,
        )
    };
    if status as usize <= 32 {
        return Err("Windows did not grant access to connect the headset effect.".into());
    }
    Ok(())
}

fn direction(effect: Effect) -> &'static str {
    if matches!(effect, Effect::Capture) { "Capture" } else { "Render" }
}

fn endpoint_key(effect: Effect, guid: &str) -> String {
    format!(r"{AUDIO_ENDPOINTS}\{}\{guid}\FxProperties", direction(effect))
}

fn linked(effect: Effect, guid: &str) -> Result<bool> {
    let Some(key) = Key::open(&endpoint_key(effect, guid), KEY_QUERY_VALUE)? else {
        return Ok(false);
    };
    Ok(owned_slot(&key, effect)?.is_some())
}

fn com_key(effect: Effect) -> String {
    format!(r"SOFTWARE\Classes\CLSID\{}\InprocServer32", effect.clsid())
}

fn engine_key(effect: Effect) -> String {
    format!(r"SOFTWARE\Classes\AudioEngine\AudioProcessingObjects\{}", effect.clsid())
}

fn portable_library(effect: Effect) -> &'static str {
    match effect {
        Effect::Playback => "RedlineHeadsetEq.dll",
        Effect::Capture => "RedlineMicBoost.dll",
    }
}

fn check_registration(effect: Effect, directory: &Path, source: Option<&[u8]>) -> Result<()> {
    let com = Key::open(&com_key(effect), KEY_QUERY_VALUE)?
        .ok_or("Windows COM registration is missing.")?;
    let engine = Key::open(&engine_key(effect), KEY_QUERY_VALUE)?
        .ok_or("Windows audio effect registration is missing.")?;
    if !com.text("ThreadingModel")?.is_some_and(|value| value.eq_ignore_ascii_case("Both"))
        || !engine.text("APOInterface0")?.is_some_and(|value| value.eq_ignore_ascii_case(APO_INTERFACE))
        || engine.text("FriendlyName")?.as_deref() != Some(effect.name())
    {
        return Err("Windows audio effect registration is incomplete.".into());
    }
    let registered = com.text("")?.ok_or("Windows did not register an audio library.")?;
    let library = [
        directory.join("Components").join("RedlineAudio.dll"),
        directory.join(portable_library(effect)),
    ]
    .into_iter()
    .find(|path| registered.eq_ignore_ascii_case(&path.to_string_lossy()))
    .ok_or("Windows audio effect points outside Redline's installed files.")?;
    check_install_path(&library)?;
    if let Some(source) = source {
        let mut bytes = Vec::with_capacity(source.len());
        fs::File::open(library)?.take(source.len() as u64 + 1).read_to_end(&mut bytes)?;
        if bytes != source {
            return Err("The registered audio library does not match this Redline build.".into());
        }
    }
    Ok(())
}

pub(crate) fn check_headset_eq() -> Result<()> {
    super::require_headset()?;
    let playback = health::inspect();
    println!("Playback EQ: {}", playback.text);
    if playback.ok { Ok(()) } else { Err("Check the headset playback configuration.".into()) }
}

pub(crate) fn check_headset_audio() -> Result<()> {
    super::require_headset()?;
    let directory = install_directory()?.join("Redline");
    let playback = check_headset_eq();
    let capture = check_registration(Effect::Capture, &directory, Some(DLL)).and_then(|()| {
        match audio::connected_endpoint_guid(true)? {
            Some(guid) if linked(Effect::Capture, &guid)? => Ok("Registered and linked to the active headset endpoint."),
            Some(_) => Err("Registered, but the active headset microphone is not linked.".into()),
            None => Ok("Registered. No active headset microphone detected."),
        }
    });
    match &capture {
        Ok(status) => println!("{}: {status}", Effect::Capture.name()),
        Err(error) => println!("{}: {error}", Effect::Capture.name()),
    }
    if playback.is_err() || capture.is_err() {
        return Err("One or more headset audio checks failed.".into());
    }
    Ok(())
}

fn verified_executable(folder: &Path) -> Result<PathBuf> {
    use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let exe = folder.join("Redline.exe");
    check_install_path(folder)?;
    check_install_path(&exe)?;
    let expected = Key::open(r"SOFTWARE\Redline\Audio", KEY_QUERY_VALUE)?
        .ok_or("Install Redline's headset component first.")?.text("HelperHash")?
        .ok_or("Repair Redline's headset component first.")?;
    let mut bytes = Vec::new();
    const LIMIT: usize = 32 * 1024 * 1024;
    fs::File::open(&exe)?.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    let mut digest = [0u8; 32];
    if bytes.len() > LIMIT || unsafe {
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, bytes.as_ptr(),
            bytes.len() as u32, digest.as_mut_ptr(), 32)
    } != 0 || !expected.eq_ignore_ascii_case(&digest.iter().map(|b| format!("{b:02X}")).collect::<String>()) {
        return Err("Installed audio helper does not match Setup. Repair Redline first.".into());
    }
    Ok(exe)
}

fn installed_helper(effect: Effect) -> Result<PathBuf> {
    let folder = install_directory()?.join("Redline");
    let components = folder.join("Components");
    let exe = verified_executable(&folder)?;
    check_install_path(&components)?;
    check_install_path(&components.join("RedlineAudio.dll"))?;
    check_registration(effect, &folder, Some(DLL))?;
    Ok(exe)
}

fn verify_installed_host(effect: Effect) -> Result<()> {
    if !std::env::current_exe()?.to_string_lossy().eq_ignore_ascii_case(
        &installed_helper(effect)?.to_string_lossy())
    {
        return Err("Only the installed Redline application may connect audio effects.".into());
    }
    Ok(())
}

pub(super) fn install_playback(token: Option<&str>) -> Result<()> {
    verify_installed_host(Effect::Playback)?;
    let active = Outputs::required()?;
    if let Some(expected) = token { active.check_token(expected)?; }
    attach_playback(&active)
}

fn install(effect: Effect) -> Result<()> {
    if matches!(effect, Effect::Playback) {
        return install_playback(None);
    }
    verify_installed_host(effect)?;
    let guid = audio::endpoint_guid(true)?;
    bind_endpoint(effect, &endpoint_key(effect, &guid))
}

fn attach_playback(outputs: &Outputs) -> Result<()> {
    outputs.attach(|guid| {
        if linked(Effect::Playback, guid)? { return Ok(()); }
        bind_endpoint(Effect::Playback, &endpoint_key(Effect::Playback, guid))?;
        if !linked(Effect::Playback, guid)? {
            return Err("Could not verify the playback effect.".into());
        }
        Ok(())
    })
}

fn bind_endpoint(effect: Effect, path: &str) -> Result<()> {
    let key = Key::create(path)?;
    let slot = choose_slot(&key, effect)?;
    let add_modes = !key.exists(slot.modes)?;
    if add_modes {
        let modes = if matches!(effect, Effect::Capture) {
            &[DEFAULT_MODE, COMMUNICATIONS_MODE][..]
        } else {
            &[DEFAULT_MODE]
        };
        let mode: Vec<_> = modes
            .iter()
            .flat_map(|mode| mode.encode_utf16().chain([0]))
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect();
        key.set(slot.modes, REG_MULTI_SZ, &mode)?;
    }
    if let Err(error) = key.set_text(slot.binding, effect.clsid()) {
        if add_modes {
            let _ = key.delete(slot.modes);
        }
        return Err(error);
    }
    Ok(())
}

pub(crate) fn export_component(path: &Path) -> Result<()> {
    Ok(fs::OpenOptions::new().write(true).create_new(true).open(path)?.write_all(DLL)?)
}

// Setup checks these prerequisites before it touches any endpoints. Never
// import a user's preset from this elevated context.
pub(crate) fn prepare_installed_audio() -> Result<()> {
    super::require_headset()?;
    verify_installed_host(Effect::Capture)?;
    if private_audio::Engine::find()?.is_none() {
        check_registration(Effect::Playback, &install_directory()?.join("Redline"), Some(DLL))?;
    }
    crate::eq_shared::provision()?;
    Ok(())
}

fn attach_installed_playback() -> Result<()> {
    if let Some(engine) = private_audio::Engine::find()? {
        return engine.attach_connected();
    }
    if equalizer_apo::Installation::find()?.is_some() {
        return Ok(());
    }
    check_registration(Effect::Playback, &install_directory()?.join("Redline"), Some(DLL))?;
    attach_playback(&Outputs::connected()?)
}

pub(crate) fn attach_installed_audio() -> Result<()> {
    super::require_headset()?;
    verify_installed_host(Effect::Capture)?;
    // Missing hardware or an occupied effect slot can be resolved later.
    // Always try both paths, even when discovery fails on one of them.
    let playback = attach_installed_playback();
    let capture = audio::connected_endpoint_guid(true).and_then(|id| match id {
        Some(guid) => bind_endpoint(Effect::Capture, &endpoint_key(Effect::Capture, &guid)),
        None => Ok(()),
    });
    playback.and(capture)
}

pub(crate) fn detach_installed_audio() -> Result<()> {
    let mut bindings = Vec::new();
    for effect in [Effect::Playback, Effect::Capture] {
        let root = format!(r"{AUDIO_ENDPOINTS}\{}", direction(effect));
        let Some(key) = Key::open(&root, KEY_ENUMERATE_SUB_KEYS)? else {
            continue;
        };
        for guid in key.subkeys()? {
            if !audio::is_guid(&guid) {
                continue;
            }
            let path = endpoint_key(effect, &guid);
            let Some(endpoint) = Key::open(&path, KEY_QUERY_VALUE)? else {
                continue;
            };
            let names: Vec<_> = PLAYBACK_SLOTS
                .iter()
                .filter_map(|slot| {
                    match endpoint.text(slot.binding) {
                        Ok(Some(value)) if value.eq_ignore_ascii_case(effect.clsid()) => Some(Ok(slot.binding)),
                        Ok(_) => None,
                        Err(error) => Some(Err(error)),
                    }
                })
                .collect::<Result<_>>()?;
            if !names.is_empty() {
                let endpoint = Key::open(&path, KEY_QUERY_VALUE | KEY_SET_VALUE)?
                    .ok_or("Windows removed a headset endpoint during cleanup.")?;
                bindings.push((endpoint, effect, names));
            }
        }
    }
    let mut removed = Vec::new();
    for (endpoint, effect, names) in &bindings {
        for &name in names {
            let change = endpoint.text(name).and_then(|value| {
                if value.is_some_and(|value| value.eq_ignore_ascii_case(effect.clsid())) {
                    endpoint.delete(name)?;
                    Ok(true)
                } else {
                    Ok(false)
                }
            });
            match change {
                Ok(true) => removed.push((endpoint, name, effect.clsid())),
                Ok(false) => (),
                Err(error) => {
                    for (key, name, clsid) in removed {
                        if let Err(restore) = restore_binding(key, name, clsid) {
                            eprintln!("Could not restore the effect binding: {restore}");
                        }
                    }
                    return Err(error);
                }
            }
        }
    }
    Ok(())
}

fn restore_binding(key: &Key, name: &str, clsid: &str) -> Result<()> {
    if !key.exists(name)? {
        key.set_text(name, clsid)?;
    }
    Ok(())
}

fn owned_slot(key: &Key, effect: Effect) -> Result<Option<Slot>> {
    for slot in PLAYBACK_SLOTS {
        if key
            .text(slot.binding)?
            .is_some_and(|value| value.eq_ignore_ascii_case(effect.clsid()))
            && !key.exists(slot.composite)?
        {
            return Ok(Some(slot));
        }
    }
    Ok(None)
}

fn choose_slot(key: &Key, effect: Effect) -> Result<Slot> {
    if let Some(slot) = owned_slot(key, effect)? {
        return Ok(slot);
    }
    for slot in PLAYBACK_SLOTS {
        if !key.exists(slot.binding)? && !key.exists(slot.composite)? {
            return Ok(slot);
        }
    }
    Err(format!(
        "No free Windows audio effect slot for {}. Existing headset effects were preserved.",
        effect.name()
    )
    .into())
}

fn check_install_path(path: &std::path::Path) -> Result<()> {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    if fs::symlink_metadata(path)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Windows reported a redirected Redline component path.".into());
    }
    Ok(())
}

pub(in crate::window) fn install_directory() -> Result<PathBuf> {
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

pub fn install_dialog(effect: Effect) -> Result<()> {
    let outcome = install(effect);
    let (message, icon) = match &outcome {
        Ok(()) => (format!("{} was registered for the Virtuoso SE. Reopen audio apps or reconnect the headset if Windows needs to reload the audio stream.", effect.name()), MB_ICONINFORMATION),
        Err(error) => (error.to_string(), MB_ICONERROR),
    };
    unsafe {
        MessageBoxW(
            null_mut(),
            super::wide(&message).as_ptr(),
            super::wide(effect.name()).as_ptr(),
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

    fn subkeys(&self) -> Result<Vec<String>> {
        let mut keys = Vec::new();
        let mut index = 0;
        loop {
            let mut name = [0u16; 256];
            let mut length = name.len() as u32;
            let code = unsafe {
                RegEnumKeyExW(self.0, index, name.as_mut_ptr(), &mut length,
                    null(), null_mut(), null_mut(), null_mut())
            };
            if code == windows_sys::Win32::Foundation::ERROR_NO_MORE_ITEMS {
                return Ok(keys);
            }
            check(code)?;
            keys.push(String::from_utf16_lossy(&name[..length as usize]));
            index += 1;
        }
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
    fn startup_rejects_oversized_or_incomplete_saved_eq() {
        let preset = "1\n0 0 0 0 0 -5 0 0 0 0";
        let oversized = format!("{preset}{}", " ".repeat(64 * 1024));
        assert!(Profile::read_preset(oversized.as_bytes()).is_err());
        assert!(Profile::read_preset("1\nparametric\n".as_bytes()).is_err());
        assert_eq!(Profile::read_preset(preset.as_bytes()).unwrap().bands[5], -5);
    }

    #[test]
    fn native_eq_preset_validates_and_packs_all_ten_bands() {
        let profile = Profile::parse("1\r\n1 2 3 4 5 6 7 8 9 -12\n").unwrap();
        assert_eq!(Curve::unpack(profile.signal()).bands, profile.bands);
        assert!(Profile::parse("1\n0 0 0 0 0 0 0 0 0 13").is_err());
        assert!(Profile::parse("1\n0 0 0 0 0 0 0 0 0").is_err());
    }

    #[test]
    fn virtuoso_autoeq_preserves_shelves_preamp_and_bypass_in_the_profile() {
        use crate::eq_parametric::Shape;
        let profile = virtuoso_autoeq(0).unwrap();
        let data = profile.parametric.unwrap();
        assert_eq!(data.preamp, -6.5);
        assert_eq!(data.filters.iter().flatten().count(), 10);
        assert_eq!(data.filters[0].unwrap().shape, Shape::LowShelf);
        assert_eq!(data.filters[9].unwrap().shape, Shape::HighShelf);
        let active = crate::eq_dsp::response(profile.playback(), 48_000.0, [0.0, 432.0, 24_000.0]);
        assert!((active[0] + 2.1).abs() < 0.001);
        assert!(active[1] > active[0]);
        assert!((active[2] + 4.1).abs() < 0.001);
        let settings = Profile::parse(&format!("0\nparametric\n{}", data.config())).unwrap();
        assert!(!settings.parametric.unwrap().enabled);
        assert_eq!(crate::eq_dsp::response(settings.playback(), 48_000.0, [20.0, 1000.0, 16_000.0]), [0.0; 3]);
    }

    #[test]
    fn playback_profile_survives_stream_recreation_and_bypass_at_both_rates() {
        use crate::eq_dsp::{response, Processor};
        // In-memory stereo only. Verify measured output, including the
        // preamp, after rebuilding the stream from the same saved settings.
        for profile in [
            Profile { enabled: true, bands: PRESETS[1].1, parametric: None },
            virtuoso_autoeq(0).unwrap(),
        ] {
            let saved = profile.encode();
            for rate in [48_000, 96_000, 48_000] {
                let restored = Profile::parse(&saved).unwrap();
                let effect = restored.playback();
                let mut dsp = Processor::new(rate as f64, 2, effect).unwrap();
                let mut signal = Vec::with_capacity(rate);
                for frame in 0..rate / 2 {
                    let phase = std::f64::consts::TAU * 1000.0 * frame as f64 / rate as f64;
                    signal.extend([phase.sin() as f32 * 0.1, 0.0]);
                }
                let power = |samples: &[f32]| samples[rate / 2..].iter().step_by(2)
                    .map(|x| f64::from(*x).powi(2)).sum::<f64>();
                let mut filtered = signal.clone();
                for packet in filtered.chunks_mut(256) { dsp.process(packet); }
                let measured = 10.0 * (power(&filtered) / power(&signal)).log10();
                let [expected] = response(effect, rate as f64, [1000.0]);
                assert!(expected.abs() > 0.5);
                assert!((measured - expected).abs() < 0.05, "{rate}: {measured} vs {expected}");
                assert!(filtered.iter().skip(1).step_by(2).all(|x| *x == 0.0));
                dsp.set_curve(Profile { enabled: false, ..restored }.playback());
                dsp.process(&mut filtered);
                assert!(dsp.is_bypassed());
                filtered.copy_from_slice(&signal);
                dsp.process(&mut filtered);
                assert_eq!(filtered, signal);
            }
        }
    }

    #[test]
    fn native_component_is_bundled_and_binding_is_render_only() {
        assert!(DLL.starts_with(b"MZ"));
        let guid = "{12345678-1234-1234-1234-123456789abc}";
        assert!(endpoint_key(Effect::Playback, guid).contains(r"\Audio\Render\"));
        assert!(endpoint_key(Effect::Capture, guid).contains(r"\Audio\Capture\"));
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
            for class in [
                crate::eq_shared::CLSID_VALUE,
                crate::eq_shared::CAPTURE_CLSID_VALUE,
            ]
            .map(GUID::from_u128)
            {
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
            }
            FreeLibrary(library);
        }
    }
}
