use super::audio::playback::Outputs;
use super::{
    audio, check, check_install_path, endpoint_key, Effect, Key, Profile, SharedParametric,
};
use crate::{eq_dsp::FREQUENCIES, Result};
use std::{
    fmt::Write as _,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    ptr::null_mut,
    sync::Mutex,
};
use windows_sys::Win32::System::Registry::{RegGetValueW, KEY_QUERY_VALUE, RRF_RT_REG_MULTI_SZ};

const ENGINE_KEY: &str = r"SOFTWARE\EqualizerAPO";
pub(super) const POST_MIX: &str = "{EC1CC9CE-FAED-4822-828A-82A81A6F018F}";
const FX_KEYS: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d}";
const BEGIN: &str = "# BEGIN REDLINE VIRTUOSO SE";
const END: &str = "# END REDLINE VIRTUOSO SE";
static CONFIG_LOCK: Mutex<()> = Mutex::new(());
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

pub(super) struct Installation(PathBuf);

impl Installation {
    pub(super) fn find() -> Result<Option<Self>> {
        let Some(key) = Key::open(ENGINE_KEY, KEY_QUERY_VALUE)? else { return Ok(None) };
        let Some(directory) = key.text("InstallPath")?.map(PathBuf::from) else { return Ok(None) };
        let Some(config_dir) = key.text("ConfigPath")?.map(PathBuf::from) else { return Ok(None) };
        if !directory.is_absolute() || !config_dir.is_absolute() {
            return Err("Equalizer APO reported an invalid installation path.".into());
        }
        let library = directory.join("EqualizerAPO.dll");
        let Some(registration) = Key::open(
            &format!(r"SOFTWARE\Classes\CLSID\{POST_MIX}\InprocServer32"), KEY_QUERY_VALUE,
        )? else { return Ok(None) };
        if !library.is_file() || !registration.text("")?.is_some_and(|path| {
            path.eq_ignore_ascii_case(&library.to_string_lossy())
        }) {
            return Err("Equalizer APO's Windows audio registration is incomplete.".into());
        }
        check_install_path(&library)?;
        Ok(Some(Self(config_dir.join("config.txt"))))
    }

    pub(super) fn apply(self, profile: Profile) -> Result<&'static str> {
        let _lock = CONFIG_LOCK.lock().map_err(|_| "Equalizer APO configuration is busy.")?;
        let outputs = if profile.enabled { Outputs::required()? } else { Outputs::default() };
        // Redline can edit its filter block, never attach an external engine.
        outputs.verify(post_mix_bound).map_err(|error| format!(
            "EQ saved. {error} Check the post-mix selection in Equalizer APO."
        ))?;
        let ids = outputs.filter_ids(post_mix_bound)?;
        let current = self.current_config()?;
        let updated = update(&current, &ids, profile)?;
        if current != updated {
            if read_config(&self.0)? != current {
                return Err("Equalizer APO settings changed while Redline was saving. Try Save and apply again.".into());
            }
            if updated.len() as u64 > MAX_CONFIG_BYTES {
                return Err("EQ saved. The updated Equalizer APO file would exceed 1 MiB.".into());
            }
            crate::settings::atomic_write(&self.0, updated.as_bytes())?;
            if self.current_config()? != updated {
                return Err("EQ saved. The Equalizer APO file changed during verification.".into());
            }
        }
        // Bypass Redline's previous Windows playback effect if an earlier build
        // attached it. The capture effect has a separate control channel.
        if Key::open(r"SOFTWARE\Redline\Audio", KEY_QUERY_VALUE)?.is_some() {
            SharedParametric::publish_playback(0, None)?;
        }
        Ok(outputs.saved_message())
    }

    pub(super) fn current_config(&self) -> Result<String> {
        check_install_path(self.0.parent().ok_or("Equalizer APO config folder is unavailable.")?)?;
        check_install_path(&self.0)?;
        read_config(&self.0)
    }
}

// Read only our marked block. Both the endpoint and the saved filters
// must match. Ignore everything outside the block, including other apps.
pub(super) fn matches_profile(config: &str, guid: &str, profile: Profile) -> bool {
    let mut lines = config.lines();
    if !lines.by_ref().any(|line| line == BEGIN) {
        return !profile.enabled && !config.lines().any(|line| line == END);
    }
    // Bypass removes the entire managed block, including unknown scopes.
    if !profile.enabled || config.lines().filter(|line| *line == BEGIN).count() != 1
        || config.lines().filter(|line| *line == END).count() != 1 {
        return false;
    }
    let Some(scope) = lines.next().and_then(|line| line.strip_prefix("Device: ")) else {
        return false;
    };
    if scope.len() > 80 { return false; }
    let ids: Vec<_> = scope.split(';').map(str::trim).map(str::to_owned).collect();
    if !ids.iter().any(|id| id.eq_ignore_ascii_case(guid)) { return false; }
    let Ok(expected) = update("", &ids, profile) else { return false };
    // Compare after the scope so harmless variations in its spacing pass.
    let mut expected_lines = expected.lines().skip(2);
    for actual in lines {
        if Some(actual) != expected_lines.next() { return false; }
        if actual == END { return expected_lines.next().is_none(); }
    }
    false
}

pub(super) fn read_config(path: &Path) -> Result<String> {
    let mut input = Vec::new();
    fs::File::open(path)?.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut input)?;
    if input.len() as u64 > MAX_CONFIG_BYTES || input.contains(&0) {
        return Err("Redline expects an Equalizer APO config.txt in UTF-8, up to 1 MiB.".into());
    }
    Ok(String::from_utf8(input)?)
}

pub(super) fn post_mix_bound(guid: &str) -> Result<bool> {
    let Some(key) = Key::open(&endpoint_key(Effect::Playback, guid), KEY_QUERY_VALUE)? else {
        return Ok(false);
    };
    for slot in [2, 6, 7] {
        if key.text(&format!("{FX_KEYS},{slot}"))?.is_some_and(|value| value.eq_ignore_ascii_case(POST_MIX)) {
            return Ok(true);
        }
    }
    for slot in [14, 15] {
        let name = super::super::wide(&format!("{FX_KEYS},{slot}"));
        let mut values = [0_u16; 512];
        let mut bytes = std::mem::size_of_val(&values) as u32;
        let status = unsafe { RegGetValueW(
            key.0, std::ptr::null(), name.as_ptr(), RRF_RT_REG_MULTI_SZ,
            null_mut(), values.as_mut_ptr().cast(), &mut bytes,
        ) };
        if matches!(status, 2 | 1630) {
            continue;
        }
        check(status)?;
        if values[..bytes as usize / 2].split(|&word| word == 0)
            .any(|part| String::from_utf16_lossy(part).eq_ignore_ascii_case(POST_MIX))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn update(original: &str, ids: &[String], profile: Profile) -> Result<String> {
    let entries: Vec<_> = original.split_inclusive('\n').scan(0usize, |offset, line| {
        let start = *offset;
        *offset += line.len();
        Some((start, *offset, line.trim_end_matches(['\r', '\n'])))
    }).filter(|(_, _, line)| matches!(*line, BEGIN | END)).collect();
    let mut output = match entries.as_slice() {
        [] => original.to_owned(),
        [(start, _, BEGIN), (_, end, END)] => {
            let mut content = original[..*start].to_owned();
            content.push_str(&original[*end..]);
            content
        }
        _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "Redline’s existing EQ block is damaged. Check Equalizer APO’s config.txt.").into()),
    };
    if !profile.enabled { return Ok(output); }
    if !(1..=2).contains(&ids.len()) || ids.iter().any(|id| !audio::is_guid(id))
        || (ids.len() == 2 && ids[0].eq_ignore_ascii_case(&ids[1])) {
        return Err("Redline could not verify the headset output identifier.".into());
    }
    let newline = if original.contains("\r\n") { "\r\n" } else { "\n" };
    if !output.is_empty() && !output.ends_with('\n') {
        output.push_str(newline);
    }
    let devices = ids.join("; ");
    let mut block = format!("{BEGIN}\nDevice: {devices}\nStage: post-mix\nChannel: all\n");
    if let Some(parametric) = profile.parametric {
        block.push_str(&parametric.config());
    } else {
        let headroom = profile.bands.into_iter().max().unwrap_or(0).max(0);
        if headroom != 0 {
            writeln!(block, "Preamp: {} dB", -headroom)?;
        }
        for (hz, db) in FREQUENCIES.into_iter().zip(profile.bands) {
            if db != 0 {
                writeln!(block, "Filter: ON PK Fc {hz} Hz Gain {db} dB Q 1.41421356")?;
            }
        }
    }
    if !block.ends_with('\n') {
        block.push('\n');
    }
    writeln!(block, "{END}")?;
    if newline == "\r\n" {
        block = block.replace('\n', newline);
    }
    output.push_str(&block);
    Ok(output)
}

#[cfg(test)]
#[test]
fn updating_and_bypassing_preserves_unmanaged_equalizer_config() {
    let original = "# custom file\r\nInclude: user.txt\r\n";
    let guid = "{00000000-0123-4567-89ab-0123456789ab}";
    let profile = Profile { enabled: true, bands: [1; 10], parametric: None };
    let config = update(original, &[guid.into()], profile).unwrap();
    assert!(config.starts_with(original));
    assert!(config.contains(&format!("Device: {guid}\r\n")));
    assert!(config.contains("Stage: post-mix\r\n"));
    assert_eq!(update(&config, &[guid.into()], profile).unwrap(), config);
    assert_eq!(update(&config, &[], Profile::default()).unwrap(), original);
    assert!(update(BEGIN, &[guid.into()], profile).is_err());
    assert!(update(original, &["all".into()], profile).is_err());
}


#[test]
fn playback_filters_follow_wireless_and_usb_with_one_shared_curve() {
    let radio = "{11111111-1111-1111-1111-111111111111}".to_string();
    let usb = "{22222222-2222-2222-2222-222222222222}".to_string();
    let both = [radio.clone(), usb.clone()];
    let original = "# Local settings\nInclude: local.txt\n";
    for profile in [Profile { enabled: true, bands: [2; 10], parametric: None },
        super::virtuoso_autoeq(0).unwrap()] {
        let prior = update(original, std::slice::from_ref(&usb), profile).unwrap();
        let next = update(&prior, &both, profile).unwrap();
        assert!(!matches_profile(&prior, &radio, profile));
        assert!(!matches_profile(&format!("# {radio}\n{prior}"), &radio, profile));
        assert!(matches_profile(&next, &radio, profile));
        assert!(matches_profile(&next, &usb, profile));
        assert!(!matches_profile(&next, &usb, Profile::default()));
        assert!(!matches_profile(&next.replace(&radio, "all"), &radio, Profile::default()));
        assert!(!matches_profile(&format!("{next}{next}"), &radio, profile));
        let altered = next.replace(" Gain ", " Gain -1");
        assert!(!matches_profile(&altered, &radio, profile));
        assert!(!matches_profile(&next.replace(END, ""), &usb, profile));
        assert!(!matches_profile(&next.replace(&usb, "all"), &radio, profile));
        assert!(matches_profile(original, &usb, Profile::default()));
        assert!(matches_profile(&next.replace('\n', "\r\n"), &radio, profile));
        assert_eq!(next.matches("Device: ").count(), 1);
        assert!(next.contains(&format!("Device: {radio}; {usb}\nStage: post-mix\nChannel: all\n")));
        assert_eq!(prior.matches(": ON ").count(), next.matches(": ON ").count());
        assert!(next.contains(": ON "));
        assert_eq!(update(&next, &both, profile).unwrap(), next);
        assert_eq!(update(&next, &[], Profile::default()).unwrap(), original);
        assert!(update(original, &[], profile).is_err());
        assert!(update(original, &[radio.clone(),radio.clone()], profile).is_err());
        assert!(update(original, &[radio.clone(),"all".into()], profile).is_err());
    }
}
