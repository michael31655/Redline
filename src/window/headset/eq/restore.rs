use super::{health, linked, native_registered, publish_native, Effect, Profile, PLAYBACK_WRITE};
use crate::Result;

fn restore_if_needed(
    profile: Profile,
    inspect: impl FnOnce(Profile) -> Result<(u64, Option<bool>)>,
    connected: impl FnOnce() -> Result<bool>,
    publish: impl FnOnce(Profile, u64) -> Result<()>,
) -> Result<()> {
    let (revision, matches) = inspect(profile)?;
    if matches != Some(true) && connected()? {
        publish(profile, revision)?;
    }
    Ok(())
}

pub(in crate::window::headset) fn restore_native() -> Result<()> {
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
        health::native_state,
        || {
            for id in super::Outputs::connected()?.ids() {
                if linked(Effect::Playback, id)? {
                    return Ok(true);
                }
            }
            Ok(false)
        },
        |saved, revision| {
            if Profile::existing(&path)? != Some(saved) {
                return Err("Saved EQ changed during restore. Kept the newer settings.".into());
            }
            publish_native(saved, Some(revision))
        },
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
            super::super::module_autoeq(0).unwrap(),
        ] {
            let mut sent = None;
            restore_if_needed(
                profile,
                |_| Ok((2, Some(false))),
                || Ok(true),
                |p, revision| {
                    assert_eq!(revision, 2);
                    sent = Some(p);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(sent, Some(profile));
            let mut repair = None;
            restore_if_needed(profile, |_| Ok((3, None)), || Ok(true), |p, revision| {
                repair = Some((p, revision));
                Ok(())
            }).unwrap();
            assert_eq!(repair, Some((profile, 3)));
            restore_if_needed(profile, |_| Ok((3, None)), || Ok(false), |_, _| panic!()).unwrap();
            restore_if_needed(profile, |_| Ok((2, Some(true))), || panic!(), |_, _| panic!()).unwrap();
            restore_if_needed(profile, |_| Ok((2, Some(false))), || Ok(false), |_, _| panic!()).unwrap();
            assert!(
                restore_if_needed(profile, |_| Err("read".into()), || panic!(), |_, _| panic!())
                    .is_err()
            );
            assert!(restore_if_needed(
                profile,
                |_| Ok((2, Some(false))),
                || Err("output".into()),
                |_, _| panic!()
            )
            .is_err());
            assert!(restore_if_needed(
                profile,
                |_| Ok((2, Some(false))),
                || Ok(true),
                |_, _| Err("write".into())
            )
            .is_err());
        }
    }
}
