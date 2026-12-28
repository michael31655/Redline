//! Render-only EQ routing. Setup must not depend on a live HID session,
//! especially when the receiver is handling the physical mute button.
use super::{endpoint_guid_from_id, endpoint_id, enumerate, Apartment, Result};
use windows_sys::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, DEVICE_STATE_NOTPRESENT, DEVICE_STATE_UNPLUGGED,
};

#[derive(Default, Debug, PartialEq, Eq)]
pub(in crate::window::headset) struct Outputs {
    wireless: Option<String>,
    usb: Option<String>,
}

fn identify(endpoint: &super::Com) -> Result<Option<Option<bool>>> {
    let properties = super::Com::create(|out| unsafe {
        (endpoint.table::<super::Endpoint>().properties)(endpoint.0, super::STGM_READ, out)
    })?;
    let hardware = super::property_strings(&properties, &super::USB_HARDWARE_ID, true)?;
    let interface = super::property_strings(&properties, &super::USB_INTERFACE, true)?;
    let name = super::property_text(&properties, &super::FRIENDLY_NAME).unwrap_or_default();
    let ids = hardware.split('\0').chain(interface.split('\0'));
    Ok(super::audio_identity::playback_transport(ids, &name).map(Some))
}

fn discover(mask: u32) -> Result<Vec<(String, bool)>> {
    let _apartment = Apartment::enter()?;
    let mut found = Vec::new();
    for (entry, transport) in enumerate(false, mask, identify)? {
        // Never guess from a generic receiver or an unqualified model name.
        if let Some(wireless) = transport {
            found.push((endpoint_guid_from_id(&endpoint_id(&entry)?)?, wireless));
        }
    }
    Ok(found)
}

impl Outputs {
    pub fn connected() -> Result<Self> {
        Self::from_devices(discover(DEVICE_STATE_ACTIVE)?)
    }

    pub fn required() -> Result<Self> {
        let outputs = Self::connected()?;
        if outputs.is_empty() {
            return Err("No identified Virtuoso SE playback output. Check the wireless receiver or USB audio.".into());
        }
        Ok(outputs)
    }

    fn from_devices(devices: Vec<(String, bool)>) -> Result<Self> {
        let mut outputs = Self::default();
        for (guid, wireless) in devices {
            if !super::is_guid(&guid) || outputs.ids().any(|id| id.eq_ignore_ascii_case(&guid)) {
                return Err("Invalid or duplicate headset playback identifier.".into());
            }
            let slot = if wireless {
                &mut outputs.wireless
            } else {
                &mut outputs.usb
            };
            if slot.replace(guid).is_some() {
                return Err("Multiple Virtuoso SE outputs use the same connection. Check Windows audio devices.".into());
            }
        }
        Ok(outputs)
    }

    pub fn is_empty(&self) -> bool {
        self.wireless.is_none() && self.usb.is_none()
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.wireless
            .as_deref()
            .into_iter()
            .chain(self.usb.as_deref())
    }

    pub fn label(&self) -> &'static str {
        match (self.wireless.is_some(), self.usb.is_some()) {
            (true, true) => "Wireless and USB",
            (true, false) => "Wireless",
            (false, true) => "USB",
            _ => "No active output",
        }
    }

    pub fn saved_message(&self) -> &'static str {
        match (self.wireless.is_some(), self.usb.is_some()) {
            (true, true) => "EQ saved for wireless and USB playback.",
            (true, false) => "EQ saved for wireless playback.",
            (false, true) => "EQ saved for USB playback. No active wireless output detected.",
            _ => "EQ saved. Playback EQ is off.",
        }
    }

    pub fn needs_binding(&self, bound: impl Fn(&str) -> Result<bool>) -> Result<bool> {
        let mut missing = false;
        for id in self.ids() {
            missing |= !bound(id)?;
        }
        Ok(missing)
    }

    pub fn token(&self) -> String {
        self.ids().collect::<Vec<_>>().join(",")
    }

    pub fn check_token(&self, token: &str) -> Result<()> {
        if self.is_empty() || token != self.token() {
            return Err("Headset outputs changed. Apply EQ again.".into());
        }
        Ok(())
    }

    // A disconnected output can retain filters only if Windows still
    // identifies it and it already has this engine. Never bind it here.
    pub fn filter_ids(&self, bound: impl Fn(&str) -> Result<bool>) -> Result<Vec<String>> {
        let idle = if self.wireless.is_some() != self.usb.is_some() {
            discover(DEVICE_STATE_UNPLUGGED | DEVICE_STATE_NOTPRESENT)?
        } else {
            Vec::new()
        };
        self.include_known(idle, bound)
    }

    fn include_known(
        &self,
        idle: Vec<(String, bool)>,
        bound: impl Fn(&str) -> Result<bool>,
    ) -> Result<Vec<String>> {
        let mut ids: Vec<_> = self.ids().map(str::to_owned).collect();
        if ids.len() == 1 {
            let mut known = None;
            for (id, wireless) in idle {
                if wireless == self.wireless.is_some()
                    || !super::is_guid(&id)
                    || id.eq_ignore_ascii_case(&ids[0])
                    || !bound(&id)?
                {
                    continue;
                }
                if known.is_some() {
                    return Ok(ids);
                } // Ambiguous history.
                known = Some(id);
            }
            if let Some(other) = known {
                ids.insert(usize::from(self.wireless.is_some()), other);
            }
        }
        Ok(ids)
    }

    // A busy USB slot must not prevent setup of the receiver, or vice versa.
    pub fn attach(&self, mut bind: impl FnMut(&str) -> Result<()>) -> Result<()> {
        let mut errors = Vec::new();
        for id in self.ids() {
            if let Err(error) = bind(id) {
                let mode = if self.wireless.as_deref() == Some(id) {
                    "Wireless"
                } else {
                    "USB"
                };
                errors.push(format!("{mode} playback: {error}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors.join(" ").into())
        }
    }

    pub fn verify(&self, bound: impl Fn(&str) -> Result<bool>) -> Result<()> {
        self.attach(|id| {
            if bound(id)? {
                Ok(())
            } else {
                Err("EQ is not attached. Check Redline audio setup.".into())
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const RADIO: &str = "{11111111-1111-1111-1111-111111111111}";
    const USB: &str = "{22222222-2222-2222-2222-222222222222}";
    const OLD: &str = "{33333333-3333-3333-3333-333333333333}";
    #[test]
    fn playback_setup_is_wireless_first_and_independent_of_device_order() {
        for mut pair in [
            vec![(RADIO.into(), true), (USB.into(), false)],
            vec![(USB.into(), false), (RADIO.into(), true)],
        ] {
            let targets = Outputs::from_devices(pair.clone()).unwrap();
            let mut visits = Vec::new();
            let failed = targets
                .attach(|id| {
                    visits.push(id.to_string());
                    if id == USB {
                        return Err("occupied".into());
                    }
                    Ok(())
                })
                .unwrap_err();
            assert!(failed.to_string().contains("USB"));
            assert_eq!(visits, [RADIO, USB]);
            assert!(targets
                .verify(|id| Ok(id == USB))
                .unwrap_err()
                .to_string()
                .contains("Wireless"));
            assert!(targets.needs_binding(|id| Ok(id == USB)).unwrap());
            assert!(!targets.needs_binding(|_| Ok(true)).unwrap());
            assert!(targets
                .needs_binding(|id| if id == USB {
                    Err("read".into())
                } else {
                    Ok(false)
                })
                .is_err());
            targets.check_token(&format!("{RADIO},{USB}")).unwrap();
            pair.pop();
            assert!(Outputs::from_devices(pair)
                .unwrap()
                .check_token(&targets.token())
                .is_err());
        }
    }

    #[test]
    fn playback_rejects_duplicate_ambiguous_and_injected_targets() {
        assert!(Outputs::from_devices(vec![(RADIO.into(), true), (USB.into(), true)]).is_err());
        assert!(Outputs::from_devices(vec![(RADIO.into(), true), (RADIO.into(), false)]).is_err());
        assert!(Outputs::from_devices(vec![("all".into(), false)]).is_err());
        let wireless = Outputs::from_devices(vec![(RADIO.into(), true)]).unwrap();
        assert!(wireless.check_token(&format!("{RADIO};all")).is_err());
        assert!(Outputs::default().check_token("").is_err());
        Outputs::default().attach(|_| panic!()).unwrap();
    }

    #[test]
    fn playback_reconnect_keeps_only_one_verified_opposite_transport() {
        let wireless = Outputs::from_devices(vec![(RADIO.into(), true)]).unwrap();
        let wired = Outputs::from_devices(vec![(USB.into(), false)]).unwrap();
        assert_eq!(
            wireless.include_known(vec![], |_| panic!()).unwrap(),
            [RADIO]
        );
        assert_eq!(
            wireless
                .include_known(vec![(USB.into(), false)], |_| Ok(false))
                .unwrap(),
            [RADIO]
        );
        assert_eq!(
            wireless
                .include_known(vec![(USB.into(), false)], |_| Ok(true))
                .unwrap(),
            [RADIO, USB]
        );
        assert_eq!(
            wired
                .include_known(vec![(RADIO.into(), true)], |_| Ok(true))
                .unwrap(),
            [RADIO, USB]
        );
        assert_eq!(
            wireless
                .include_known(vec![(USB.into(), false), (OLD.into(), false)], |_| Ok(true))
                .unwrap(),
            [RADIO]
        );
    }
}
