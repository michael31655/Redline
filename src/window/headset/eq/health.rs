//! Read-only playback configuration checks. A linked profile does not
//! establish that the current Windows audio stream is processing samples.
use super::{
    check_registration, equalizer_apo, install_directory, linked, private_audio, Effect, Outputs,
    Profile, SharedCurve, SharedParametric, DLL,
};
use crate::{
    eq_dsp::{Curve, Playback},
    Result,
};

#[derive(Debug)]
pub(in crate::window::headset) struct Report {
    pub text: String,
    pub ok: bool,
}

impl Report {
    fn problem(message: &str) -> Self {
        Self {
            text: message.to_owned(),
            ok: false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Linked,
    Off,
    Unbound,
    Stale,
    EffectsOff,
    Unreadable,
}

impl State {
    fn label(self) -> &'static str {
        match self {
            Self::Linked => "preset linked",
            Self::Off => "EQ off",
            Self::Unbound => "EQ not linked",
            Self::Stale => "reapply EQ",
            Self::EffectsOff => "effects off",
            Self::Unreadable => "check setup",
        }
    }
}

fn summarize<'a>(
    routes: impl Iterator<Item = (&'static str, &'a str)>,
    enabled: bool,
    bound: impl Fn(&str) -> Result<bool>,
    matches: impl Fn(&str) -> Result<bool>,
    effects_off: impl Fn(&str) -> Result<bool>,
) -> Report {
    let mut labels = Vec::new();
    let mut ok = true;
    for (mode, id) in routes {
        let state = match bound(id) {
            Ok(false) => State::Unbound,
            Err(_) => State::Unreadable,
            Ok(true) => match matches(id) {
                Ok(true) if enabled => match effects_off(id) {
                    Ok(true) => State::EffectsOff,
                    Ok(false) => State::Linked,
                    Err(_) => State::Unreadable,
                },
                Ok(true) => State::Off,
                Ok(false) => State::Stale,
                Err(_) => State::Unreadable,
            },
        };
        ok &= matches!(state, State::Linked | State::Off);
        labels.push(format!("{mode} · {}", state.label()));
    }
    if labels.is_empty() {
        return Report::problem("No Virtuoso SE playback output detected");
    }
    Report {
        text: labels.join("    /    "),
        ok,
    }
}

fn matches_native(
    profile: Profile,
    graphic: Curve,
    parametric: Option<crate::eq_parametric::Parametric>,
) -> bool {
    // Mirror the native effect's precedence. A remaining parametric preset
    // overrides the graphic curve, even if the latter matches the editor.
    let configured = parametric
        .map(Playback::Parametric)
        .unwrap_or(Playback::Graphic(graphic));
    if profile.enabled {
        configured == profile.playback()
    } else {
        match configured {
            Playback::Graphic(curve) => !curve.enabled,
            Playback::Parametric(curve) => !curve.enabled,
        }
    }
}

pub(super) fn native_profile(profile: Profile) -> Result<bool> {
    let graphic = SharedCurve::reader(Effect::Playback)?;
    // Stable sequence numbers are even. An odd sentinel distinguishes
    // version zero (empty settings) from a concurrent update.
    let mut version = 1;
    let (bits, parametric) = SharedParametric::reader()?
        .read_change(&graphic, &mut version)
        .ok_or("Playback settings are changing.")?;
    Ok(matches_native(profile, Curve::unpack(bits), parametric))
}

fn missing_engine<'a>(labels: impl Iterator<Item = &'a str>) -> Report {
    let routes = labels.collect::<Vec<_>>().join(" + ");
    Report::problem(&format!("{routes} · {}", super::SETUP_REQUIRED))
}

// PKEY_AudioEndpoint_Disable_SysFx. Do not override a user's Windows
// enhancements preference or treat a missing flag as proof of playback.
fn effects_disabled(id: &str) -> Result<bool> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, KEY_QUERY_VALUE, RRF_RT_REG_DWORD};
    let Some(key) = super::Key::open(&super::endpoint_key(Effect::Playback, id), KEY_QUERY_VALUE)?
    else {
        return Ok(false);
    };
    let mut flag = 0u32;
    let mut bytes = std::mem::size_of_val(&flag) as u32;
    let code = unsafe {
        RegGetValueW(
            key.0,
            std::ptr::null(),
            windows_sys::core::w!("{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            std::ptr::addr_of_mut!(flag).cast(),
            &mut bytes,
        )
    };
    if code == 2 {
        return Ok(false);
    }
    super::check(code)?;
    Ok(flag == 1)
}

fn check(outputs: &Outputs, profile: Profile) -> Result<Report> {
    let apo = |config: String, bound: fn(&str) -> Result<bool>| {
        summarize(
            outputs.routes(),
            profile.enabled,
            bound,
            |id| Ok(equalizer_apo::matches_profile(&config, id, profile)),
            effects_disabled,
        )
    };
    if let Some(engine) = private_audio::Engine::find()? {
        return Ok(apo(
            engine.current_config()?,
            private_audio::journalled_binding,
        ));
    }
    if let Some(engine) = equalizer_apo::Installation::find()? {
        return Ok(apo(engine.current_config()?, equalizer_apo::post_mix_bound));
    }
    if !super::native_registered()? {
        return Ok(missing_engine(outputs.routes().map(|(label, _)| label)));
    }
    check_registration(
        Effect::Playback,
        &install_directory()?.join("Redline"),
        Some(DLL),
    )?;
    let matches = native_profile(profile);
    Ok(summarize(
        outputs.routes(),
        profile.enabled,
        |id| linked(Effect::Playback, id),
        |_| matches.as_ref().copied().map_err(|e| e.to_string().into()),
        effects_disabled,
    ))
}

pub(in crate::window::headset) fn inspect() -> Report {
    let outputs = match Outputs::connected() {
        Ok(found) if !found.is_empty() => found,
        Ok(_) => return Report::problem("No Virtuoso SE playback output detected"),
        Err(_) => return Report::problem("Check Virtuoso SE outputs in Windows Sound"),
    };
    let profile = crate::settings::existing_directory()
        .and_then(|dir| Profile::read_path(&dir.join(super::FILE)));
    let Ok(profile) = profile else {
        return Report::problem("Cannot read the saved EQ preset");
    };
    check(&outputs, profile)
        .unwrap_or_else(|_| Report::problem("Check headset audio in Redline Setup"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_engine_still_identifies_the_detected_connection() {
        for labels in [vec!["Wireless"], vec!["USB"], vec!["Wireless", "USB"]] {
            let report = missing_engine(labels.iter().copied());
            assert!(!report.ok);
            assert!(report.text.starts_with(&labels.join(" + ")));
            assert!(report.text.contains("Redline Setup"));
        }
    }

    #[test]
    fn playback_check_distinguishes_an_unbound_receiver_from_a_stale_preset() {
        let pair = [("Wireless", "r"), ("USB", "u")];
        let report = summarize(
            pair.into_iter(),
            true,
            |id| Ok(id == "u"),
            |id| {
                assert_eq!(id, "u");
                Ok(true)
            },
            |_| Ok(false),
        );
        assert_eq!(
            report.text,
            "Wireless · EQ not linked    /    USB · preset linked"
        );
        assert!(!report.ok);
        let report = summarize(
            pair.into_iter(),
            true,
            |_| Ok(true),
            |id| Ok(id == "u"),
            |_| Ok(false),
        );
        assert!(!report.ok);
        assert!(report.text.starts_with("Wireless · reapply EQ"));
        let report = summarize(
            pair.into_iter(),
            false,
            |_| Ok(true),
            |_| Ok(true),
            |_| panic!(),
        );
        assert!(report.ok);
        assert!(report.text.contains("Wireless · EQ off"));
        let report = summarize(
            pair.into_iter(),
            true,
            |_| Err("read".into()),
            |_| panic!(),
            |_| panic!(),
        );
        assert!(!report.ok);
        assert!(
            !summarize(
                std::iter::empty(),
                true,
                |_| panic!(),
                |_| panic!(),
                |_| panic!()
            )
            .ok
        );
    }

    #[test]
    fn disabled_effects_are_specific_to_the_playback_endpoint() {
        let report = summarize(
            [("Wireless", "r"), ("USB", "u")].into_iter(),
            true,
            |_| Ok(true),
            |_| Ok(true),
            |id| Ok(id == "r"),
        );
        assert!(!report.ok);
        assert_eq!(
            report.text,
            "Wireless · effects off    /    USB · preset linked"
        );
    }

    #[test]
    fn playback_check_follows_the_effect_when_parametric_overrides_graphic() {
        let graphic = Profile {
            enabled: true,
            bands: super::super::PRESETS[1].1,
            parametric: None,
        };
        let curve = Curve::unpack(graphic.signal());
        let auto = super::super::virtuoso_autoeq(0).unwrap();
        assert!(matches_native(graphic, curve, None));
        assert!(!matches_native(graphic, curve, auto.parametric));
        assert!(matches_native(auto, curve, auto.parametric));
        assert!(!matches_native(auto, curve, None));
        assert!(matches_native(Profile::default(), Curve::default(), None));
        assert!(!matches_native(
            Profile::default(),
            Curve::default(),
            auto.parametric
        ));
    }
}
