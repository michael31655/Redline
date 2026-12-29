//! Read-only playback configuration checks. A linked profile does not
//! establish that the current Windows audio stream is processing samples.
use super::{
    check_registration, com_key, equalizer_apo, install_directory, linked, private_audio, Effect,
    Key, Outputs, Profile, SharedCurve, SharedParametric, DLL, KEY_QUERY_VALUE,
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
    Unreadable,
}

impl State {
    fn label(self) -> &'static str {
        match self {
            Self::Linked => "preset linked",
            Self::Off => "EQ off",
            Self::Unbound => "EQ not linked",
            Self::Stale => "reapply EQ",
            Self::Unreadable => "check setup",
        }
    }
}

fn summarize<'a>(
    routes: impl Iterator<Item = (&'static str, &'a str)>,
    enabled: bool,
    bound: impl Fn(&str) -> Result<bool>,
    matches: impl Fn(&str) -> Result<bool>,
) -> Report {
    let mut labels = Vec::new();
    let mut ok = true;
    for (mode, id) in routes {
        let state = match bound(id) {
            Ok(false) => State::Unbound,
            Err(_) => State::Unreadable,
            Ok(true) => match matches(id) {
                Ok(true) if enabled => State::Linked,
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

fn native_profile(profile: Profile) -> Result<bool> {
    let graphic = Curve::unpack(SharedCurve::reader(Effect::Playback)?.read());
    // Stable sequence numbers are even. An odd sentinel distinguishes
    // version zero (empty settings) from a concurrent update.
    let mut version = 1;
    let mut parametric = None;
    SharedParametric::reader()?.update(&mut version, &mut parametric);
    if version == 1 {
        return Err("Playback settings are changing.".into());
    }
    Ok(matches_native(profile, graphic, parametric))
}

fn check(outputs: &Outputs, profile: Profile) -> Result<Report> {
    let apo = |config: String, bound: fn(&str) -> Result<bool>| {
        summarize(outputs.routes(), profile.enabled, bound, |id| {
            Ok(equalizer_apo::matches_profile(&config, id, profile))
        })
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
    if Key::open(&com_key(Effect::Playback), KEY_QUERY_VALUE)?.is_none() {
        return Ok(Report::problem("Install headset audio with Redline Setup"));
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
        );
        assert_eq!(
            report.text,
            "Wireless · EQ not linked    /    USB · preset linked"
        );
        assert!(!report.ok);
        let report = summarize(pair.into_iter(), true, |_| Ok(true), |id| Ok(id == "u"));
        assert!(!report.ok);
        assert!(report.text.starts_with("Wireless · reapply EQ"));
        let report = summarize(pair.into_iter(), false, |_| Ok(true), |_| Ok(true));
        assert!(report.ok);
        assert!(report.text.contains("Wireless · EQ off"));
        let report = summarize(pair.into_iter(), true, |_| Err("read".into()), |_| panic!());
        assert!(!report.ok);
        assert!(!summarize(std::iter::empty(), true, |_| panic!(), |_| panic!()).ok);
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
