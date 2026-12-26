use super::{
    audio, check, check_install_path, endpoint_key, Effect, Key, Profile, SharedCurve, SharedParametric,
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
        let guid = if profile.enabled {
            let guid = audio::endpoint_guid(false)?;
            if !post_mix_bound(&guid)? {
                return Err("EQ saved. In Equalizer APO Device Selector, enable the Virtuoso SE output with post-mix enabled. Then choose Save and apply again.".into());
            }
            Some(guid)
        } else {
            None
        };
        check_install_path(self.0.parent().ok_or("Equalizer APO config folder is unavailable.")?)?;
        check_install_path(&self.0)?;
        let current = read_config(&self.0)?;
        let updated = update(&current, guid.as_deref(), profile)?;
        if current != updated {
            if read_config(&self.0)? != current {
                return Err("Equalizer APO settings changed while Redline was saving. Try Save and apply again.".into());
            }
            crate::settings::atomic_write(&self.0, updated.as_bytes())?;
        }
        // Bypass Redline's previous Windows playback effect if an earlier build
        // attached it. The capture effect has a separate control channel.
        if Key::open(r"SOFTWARE\Redline\Audio", KEY_QUERY_VALUE)?.is_some() {
            SharedCurve::publish(Effect::Playback, 0)?;
            SharedParametric::publish(None)?;
        }
        Ok(if guid.is_some() {
            "EQ saved and sent to Equalizer APO for Virtuoso SE playback."
        } else {
            "EQ saved. Redline’s Equalizer APO filters are off."
        })
    }

    pub(super) fn check_endpoint(&self) -> Result<&'static str> {
        match audio::connected_endpoint_guid(false)? {
            Some(guid) if !post_mix_bound(&guid)? => Err(
                "The C++ engine is registered. Enable its post-mix effect on the Virtuoso SE output first.".into(),
            ),
            Some(_) => Ok("Registered and linked to the active Virtuoso SE output."),
            None => Ok("Registered. No active Virtuoso SE output detected."),
        }
    }
}

fn read_config(path: &Path) -> Result<String> {
    let mut input = Vec::new();
    fs::File::open(path)?.take(MAX_CONFIG_BYTES + 1).read_to_end(&mut input)?;
    if input.len() as u64 > MAX_CONFIG_BYTES || input.contains(&0) {
        return Err("Redline expects an Equalizer APO config.txt in UTF-8, up to 1 MiB.".into());
    }
    Ok(String::from_utf8(input)?)
}

fn post_mix_bound(guid: &str) -> Result<bool> {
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

pub(super) fn update(original: &str, guid: Option<&str>, profile: Profile) -> Result<String> {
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
    let Some(guid) = guid else { return Ok(output) };
    if !audio::is_guid(guid) {
        return Err("Redline could not verify the headset output identifier.".into());
    }
    let newline = if original.contains("\r\n") { "\r\n" } else { "\n" };
    if !output.is_empty() && !output.ends_with('\n') {
        output.push_str(newline);
    }
    let mut block = format!("{BEGIN}\nDevice: {guid}\nStage: post-mix\nChannel: all\n");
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
    let config = update(original, Some(guid), profile).unwrap();
    assert!(config.starts_with(original));
    assert!(config.contains(&format!("Device: {guid}\r\n")));
    assert!(config.contains("Stage: post-mix\r\n"));
    assert_eq!(update(&config, Some(guid), profile).unwrap(), config);
    assert_eq!(update(&config, None, profile).unwrap(), original);
    assert!(update(BEGIN, Some(guid), profile).is_err());
    assert!(update(original, Some("all"), profile).is_err());
}
