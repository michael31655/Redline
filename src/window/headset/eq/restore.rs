//! Copy the owner's saved preset into an existing native playback engine.
//! No endpoint binding, installation, capture access or elevation here.
use super::{health, linked, native_registered, publish_native, Effect, Profile, PLAYBACK_WRITE};
use crate::Result;

fn restore_if_needed(
    profile: Profile,
    matches: impl FnOnce(Profile) -> Result<bool>,
    connected: impl FnOnce() -> Result<bool>,
    publish: impl FnOnce(Profile) -> Result<()>,
) -> Result<()> {
    // The native settings persist across streams. Avoid opening audio devices
    // or touching the mapped files when the engine is already up to date.
    if !matches(profile)? && connected()? {
        publish(profile)?;
    }
    Ok(())
}

pub(in crate::window::headset) fn restore_native() -> Result<()> {
    // Manual saves have priority, including while an installer helper runs.
    let Ok(_guard) = PLAYBACK_WRITE.try_lock() else {
        return Ok(());
    };
    if !native_registered()?
        || super::private_audio::Engine::find()?.is_some()
        || super::equalizer_apo::Installation::find()?.is_some()
    {
        return Ok(());
    }
    let path = crate::settings::existing_directory()?.join(super::FILE);
    let Some(profile) = Profile::existing(&path)? else {
        return Ok(());
    };
    super::check_registration(
        Effect::Playback,
        &super::install_directory()?.join("Redline"),
        Some(super::DLL),
    )?;
    restore_if_needed(
        profile,
        health::native_profile,
        || {
            // A second, unlinked USB output must not block the receiver.
            for id in super::Outputs::connected()?.ids() {
                if linked(Effect::Playback, id)? {
                    return Ok(true);
                }
            }
            Ok(false)
        },
        publish_native,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_replays_only_stale_settings_to_an_existing_link() {
        for profile in [
            Profile::default(),
            Profile::parse("1\n0 0 0 0 0 -8 0 0 0 0").unwrap(),
            super::super::virtuoso_autoeq(0).unwrap(),
        ] {
            let mut sent = None;
            restore_if_needed(
                profile,
                |_| Ok(false),
                || Ok(true),
                |p| {
                    sent = Some(p);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(sent, Some(profile));
            restore_if_needed(profile, |_| Ok(true), || panic!(), |_| panic!()).unwrap();
            restore_if_needed(profile, |_| Ok(false), || Ok(false), |_| panic!()).unwrap();
            assert!(
                restore_if_needed(profile, |_| Err("read".into()), || panic!(), |_| panic!())
                    .is_err()
            );
            assert!(restore_if_needed(
                profile,
                |_| Ok(false),
                || Err("output".into()),
                |_| panic!()
            )
            .is_err());
            assert!(restore_if_needed(
                profile,
                |_| Ok(false),
                || Ok(true),
                |_| Err("write".into())
            )
            .is_err());
        }
    }
}
