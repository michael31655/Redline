use crate::Result;
#[path = "mic_light.rs"]
pub(crate) mod mic_light;
use crate::hardware::headset::{wire as op, Reader};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Battery {
    pub percent: u32,
    pub charging: bool,
    pub wireless: bool,
}

impl Battery {
    pub fn label(self) -> String {
        format!(
            "{}%{}",
            self.percent,
            if self.charging { " · Charging" } else { "" }
        )
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Status {
    pub connected: bool,
    pub wireless: bool,
    pub battery: Option<Battery>,
    pub polling_hz: Option<u32>,
    pub brightness: Option<u32>,
    pub sleep: Option<(bool, u32)>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) enum PairingEndpoint {
    #[default]
    Missing,
    Ambiguous,
    Unverified,
    Verified,
}

impl PairingEndpoint {
    pub fn label(self) -> &'static str {
        match self {
            Self::Missing => "Not detected",
            Self::Ambiguous => "Multiple matching devices",
            Self::Unverified => "Detected but could not verify identity",
            Self::Verified => "Identity verified",
        }
    }
}

#[derive(Default)]
pub(super) struct ReceiverStatus {
    pub receiver: PairingEndpoint,
    pub wired_headset: PairingEndpoint,
    pub wireless_link: bool,
}

struct Backend(crate::hardware::Module);

impl Backend {
    fn open() -> Result<Self> {
        Reader::open_module().map(Self)
    }

    fn request<const N: usize>(&self, operation: u32, payload: &[u8]) -> Result<[u8; N]> {
        let mut reply = [0; N];
        if self.0.call(operation, payload, &mut reply)? != N {
            return Err("Unexpected headset module reply length.".into());
        }
        Ok(reply)
    }
}

fn flag(value: u8) -> Result<bool> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("Invalid headset module flag.".into()),
    }
}

fn decode_battery([percent, charging, wireless]: [u8; 3]) -> Result<Battery> {
    if percent > 100 {
        return Err("Invalid headset battery level.".into());
    }
    Ok(Battery {
        percent: u32::from(percent),
        charging: flag(charging)?,
        wireless: flag(wireless)?,
    })
}

fn decode_receiver([receiver, wired, link]: [u8; 3]) -> Result<ReceiverStatus> {
    let endpoint = |code| -> Result<PairingEndpoint> {
        match code {
            0 => Ok(PairingEndpoint::Missing),
            1 => Ok(PairingEndpoint::Ambiguous),
            2 => Ok(PairingEndpoint::Unverified),
            3 => Ok(PairingEndpoint::Verified),
            _ => Err("Invalid headset identity status.".into()),
        }
    };
    let receiver = endpoint(receiver)?;
    let wireless_link = flag(link)?;
    if wireless_link && receiver != PairingEndpoint::Verified {
        return Err("Wireless link reported without a verified receiver.".into());
    }
    Ok(ReceiverStatus { receiver, wired_headset: endpoint(wired)?, wireless_link })
}

fn decode_status(bytes: [u8; 11]) -> Result<(Status, ReceiverStatus)> {
    let battery = decode_battery(bytes[..3].try_into()?)?;
    let polling_hz = u32::from(u16::from_le_bytes([bytes[3], bytes[4]]));
    let model = crate::hardware::headset::model()?;
    if polling_hz != 0 && !model.rates.contains(&(polling_hz as u16)) {
        return Err("Invalid headset polling rate.".into());
    }
    let brightness = match bytes[5] {
        op::OMIT => None,
        amount @ 0..=100 => Some(u32::from(amount)),
        _ => return Err("Invalid headset brightness.".into()),
    };
    let sleep = match (bytes[6], bytes[7]) {
        (op::OMIT, 0) => None,
        (on, minutes @ 1..) if u32::from(minutes) <= model.max_sleep => Some((flag(on)?, u32::from(minutes))),
        _ => return Err("Invalid headset sleep setting.".into()),
    };
    Ok((
        Status {
            connected: true,
            wireless: battery.wireless,
            battery: Some(battery),
            polling_hz: (polling_hz != 0).then_some(polling_hz),
            brightness,
            sleep,
        },
        decode_receiver(bytes[8..].try_into()?)?,
    ))
}

fn settings(brightness: Option<u32>, sleep: Option<(bool, u32)>) -> Result<[u8; 3]> {
    let brightness = match brightness {
        Some(value @ 0..=100) => value as u8,
        None => op::OMIT,
        _ => return Err("Brightness must be 0–100%.".into()),
    };
    let limit = crate::hardware::headset::model()?.max_sleep;
    let (on, minutes) = match sleep {
        Some((enabled, mins @ 1..)) if mins <= limit => (enabled as u8, mins as u8),
        None if brightness != op::OMIT => (op::OMIT, 0),
        _ => return Err(format!("Sleep must be 1 to {limit} minutes or omitted with brightness set.").into()),
    };
    Ok([brightness, on, minutes])
}

pub(super) fn receiver_status(check_link: bool) -> Result<ReceiverStatus> {
    decode_receiver(Backend::open()?.request(op::RECEIVER, &[check_link as u8])?)
}

pub(super) fn status() -> Result<(Status, ReceiverStatus)> {
    decode_status(Backend::open()?.request(op::STATUS, &[])?)
}

pub(super) fn battery() -> Result<Battery> {
    decode_battery(Backend::open()?.request(op::BATTERY, &[])?)
}

pub(super) fn recovery_pending() -> bool {
    recovery_for(true) || recovery_for(false)
}

fn recovery_for(wireless: bool) -> bool {
    op::recovery_path(wireless).is_some_and(|path| path.is_file())
}

fn recover_interrupted(wireless: bool) -> Result<bool> {
    let operation = if wireless { op::RECOVER } else { op::RECOVER_USB };
    flag(Backend::open()?.request::<1>(operation, &[])?[0])
}

pub(super) fn wireless() -> Result<bool> {
    flag(Backend::open()?.request::<1>(op::WIRELESS, &[])?[0])
}

pub(super) fn apply(brightness: Option<u32>, sleep: Option<(bool, u32)>) -> Result<()> {
    let bytes = settings(brightness, sleep)?;
    Backend::open()?.request::<0>(op::APPLY, &bytes)?;
    Ok(())
}

fn indicator(muted: bool, hide: bool) -> u8 {
    if muted { op::MUTED } else if hide { op::DARK } else { op::ACTIVE }
}

#[test]
fn mute_always_overrides_the_active_indicator_choice() {
    for hide in [true, false] {
        assert_eq!(indicator(true, hide), op::MUTED);
    }
    assert_eq!(indicator(false, true), op::DARK);
    assert_eq!(indicator(false, false), op::ACTIVE);
}

fn poll_result(expected_wireless: bool, reply: [u8; 4]) -> Result<Option<(u8, Battery)>> {
    if !expected_wireless && reply == op::RADIO_RETURNED {
        return Ok(None);
    }
    let [presses, percent, charging, wireless] = reply;
    let battery = decode_battery([percent, charging, wireless])?;
    if battery.wireless != expected_wireless {
        return Err("The headset connection changed.".into());
    }
    Ok(Some((presses, battery)))
}

#[test]
fn only_a_clean_usb_to_radio_transition_can_end_polling_without_an_error() {
    assert_eq!(poll_result(false, op::RADIO_RETURNED).unwrap(), None);
    assert!(poll_result(true, op::RADIO_RETURNED).is_err());
    for unexpected in [[1,255,0,1], [0,255,1,1], [0,99,0,1], [0,255,0,0]] {
        assert!(poll_result(false, unexpected).is_err());
    }
    for wireless in [true, false] {
        for presses in 0..=2 {
            let (n, sample) = poll_result(wireless, [presses, 77, 0, wireless as u8]).unwrap().unwrap();
            assert_eq!((n, sample.wireless), (presses, wireless));
        }
    }
}

struct MicSession {
    wireless: bool,
    backend: Backend,
    token: [u8; 8],
    closed: bool,
}

impl MicSession {
    fn prepare(wireless: bool) -> Result<Self> {
        let backend = Backend::open()?;
        let operation = if wireless { op::PREPARE } else { op::PREPARE_USB };
        let token = backend.request(operation, &[])?;
        Ok(Self {
            wireless,
            backend,
            token,
            closed: false,
        })
    }

    fn take(&self) -> Result<()> {
        self.backend.request::<0>(op::TAKE, &self.token)?;
        Ok(())
    }

    fn initialize(&self) -> Result<()> {
        self.backend.request::<0>(op::INITIALIZE, &self.token)?;
        Ok(())
    }

    fn poll(&self, wait: bool) -> Result<Option<(u8, Battery)>> {
        let mut request = [0; 9];
        request[..8].copy_from_slice(&self.token);
        request[8] = wait as u8;
        poll_result(self.wireless, self.backend.request(op::POLL, &request)?)
    }

    fn show(&self, muted: bool, hide_led: bool, logo: [u8; 3]) -> Result<()> {
        let mut request = [0; 12];
        request[..8].copy_from_slice(&self.token);
        request[8] = indicator(muted, hide_led);
        request[9..].copy_from_slice(&logo);
        self.backend.request::<0>(op::LIGHT, &request)?;
        Ok(())
    }

    fn configure(&self, brightness: Option<u32>, sleep: Option<(bool, u32)>) -> Result<()> {
        let mut request = [0; 11];
        request[..8].copy_from_slice(&self.token);
        request[8..].copy_from_slice(&settings(brightness, sleep)?);
        self.backend.request::<0>(op::CONFIGURE, &request)?;
        Ok(())
    }

    fn restore(&mut self) -> Result<()> {
        self.backend.request::<0>(op::RESTORE, &self.token)?;
        self.closed = true;
        Ok(())
    }
}

impl Drop for MicSession {
    fn drop(&mut self) {
        if !self.closed {
            if let Err(error) = self.restore() {
                crate::settings::log(
                    "mic-light",
                    &format!("Firmware return unconfirmed. {error}"),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn receiver_link_requires_verified_identity_even_with_a_wired_headset() {
        for receiver in 0..4 {
            for wired in 0..4 {
                assert!(!decode_receiver([receiver, wired, 0]).unwrap().wireless_link);
                assert_eq!(decode_receiver([receiver, wired, 1]).is_ok(), receiver == 3);
            }
        }
    }

    #[test]
    fn validates_status_and_preserves_missing_properties() {
        let mut bytes = [90, 0, 1, 232, 3, 255, 1, 30, 3, 0, 0];
        let (status, receiver) = decode_status(bytes).unwrap();
        assert_eq!(status.battery.unwrap().percent, 90);
        assert!(status.wireless);
        assert_eq!(status.brightness, None);
        assert_eq!(status.sleep, Some((true, 30)));
        assert_eq!(status.polling_hz, Some(1000));
        assert_eq!(receiver.receiver, PairingEndpoint::Verified);
        assert_eq!(receiver.wired_headset, PairingEndpoint::Missing);
        for (index, value) in [
            (0, 101),
            (1, 2),
            (2, 2),
            (3, 1),
            (5, 101),
            (6, 2),
            (7, 91),
            (8, 4),
            (10, 2),
        ] {
            let old = std::mem::replace(&mut bytes[index], value);
            assert!(decode_status(bytes).is_err());
            bytes[index] = old;
        }
    }

    #[test]
    fn encodes_only_valid_changed_properties_without_truncation() {
        assert_eq!(settings(Some(0), None).unwrap(), [0, 255, 0]);
        assert_eq!(settings(None, Some((false, 90))).unwrap(), [255, 0, 90]);
        assert!(settings(Some(256), None).is_err());
        assert!(settings(None, Some((true, 257))).is_err());
        assert!(settings(None, None).is_err());
    }
}
