use crate::Result;
use std::cell::Cell;
#[path = "mic_light.rs"]
pub(crate) mod mic_light;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::time::{Duration, Instant};

const CORSAIR: u16 = 0x1b1c;
const VIRTUOSO: [u16; 2] = [0x0a3d, 0x0a3e];
const HEADSET: u8 = 9;
const RECEIVER: u8 = 8;
const GET: u8 = 2;
const SET: u8 = 1;
const MODE: u8 = 3;
const BRIGHTNESS: u8 = 2;
const SLEEP: u8 = 0x0d;
const SLEEP_MS: u8 = 0x0e;
const BATTERY: u8 = 0x0f;
const CHARGE: u8 = 0x10;
const DEVICE_VENDOR: u8 = 0x11;
const DEVICE_PRODUCT: u8 = 0x12;
const FIRMWARE: u8 = 0x13;
pub const MAX_SLEEP_MINUTES: u32 = 90;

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

fn interfaces(api: &HidApi, pid: u16) -> impl Iterator<Item = &DeviceInfo> {
    api.device_list().filter(move |info| {
        info.vendor_id() == CORSAIR
            && info.product_id() == pid
            && info.interface_number() == 3
            && info.usage_page() == 0xff42
            && info.usage() == 1
    })
}

// Read identities only. Existing resources can include link keys and are not
// accessed by the Device page or included in diagnostic output.
pub(super) fn receiver_status(check_link: bool) -> Result<ReceiverStatus> {
    receiver_status_with(&HidApi::new()?, check_link)
}

pub(super) fn receiver_status_with(api: &HidApi, check_link: bool) -> Result<ReceiverStatus> {
    let probe = |pid, wireless| {
        let mut devices = interfaces(api, pid);
        let Some(info) = devices.next() else {
            return (PairingEndpoint::Missing, false);
        };
        if devices.next().is_some() {
            return (PairingEndpoint::Ambiguous, false);
        }
        let Ok(hid) = info.open_device(api) else {
            return (PairingEndpoint::Unverified, false);
        };
        let device = Device { hid, wireless, level: 0, button: Cell::default() };
        if device.get(RECEIVER, DEVICE_VENDOR).ok() != Some(u32::from(CORSAIR))
            || device.get(RECEIVER, DEVICE_PRODUCT).ok() != Some(u32::from(pid))
            || !device.get(RECEIVER, FIRMWARE).is_ok_and(|version| version != 0)
        {
            return (PairingEndpoint::Unverified, false);
        }
        let linked = wireless
            && check_link
            && device.get_headset(BATTERY).ok().and_then(valid_battery).is_some();
        (PairingEndpoint::Verified, linked)
    };
    let (wired_headset, _) = probe(VIRTUOSO[0], false);
    let (receiver, wireless_link) = probe(VIRTUOSO[1], true);
    Ok(ReceiverStatus {
        receiver,
        wired_headset,
        wireless_link,
    })
}

pub(super) struct Device {
    hid: HidDevice,
    wireless: bool,
    level: u32,
    button: Cell<mic_light::Button>,
}

impl Device {
    pub fn wireless(&self) -> bool {
        self.wireless
    }

    fn headset_target(&self) -> u8 {
        if self.wireless {
            HEADSET
        } else {
            RECEIVER
        }
    }

    fn get_headset(&self, property: u8) -> Result<u32> {
        self.get(self.headset_target(), property)
    }

    pub fn open() -> Result<Self> {
        if !crate::hardware::Device::Headset.enabled() {
            return Err("The headset module was omitted during setup.".into());
        }
        // Bragi framing and the Virtuoso SE's interface are documented by
        // https://github.com/Sapd/HeadsetControl/pull/570 .
        Self::open_with(&HidApi::new()?)
    }

    pub(super) fn open_with(api: &HidApi) -> Result<Self> {
        let mut problem = None;
        for (index, pid) in VIRTUOSO.into_iter().enumerate() {
            let mut candidates = interfaces(api, pid);
            let Some(info) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() {
                return Err("More than one matching Virtuoso SE is connected.".into());
            }
            let result = (|| -> Result<Self> {
                let mut device = Self {
                    hid: info.open_device(api)?,
                    wireless: index == 1,
                    level: 0,
                    button: Cell::default(),
                };
                device.level = device.get_headset(BATTERY)?;
                valid_battery(device.level)
                    .ok_or("The headset returned an invalid battery level.")?;
                Ok(device)
            })();
            match result {
                Ok(device) => return Ok(device),
                Err(error) => problem = Some(error),
            }
        }
        Err(problem.unwrap_or_else(|| "Connect or power on your Virtuoso SE.".into()))
    }

    pub fn battery(&self) -> Battery {
        Battery {
            percent: self.level / 10,
            charging: self.get_headset(CHARGE).ok() == Some(1),
            wireless: self.wireless,
        }
    }

    pub fn status(&self) -> Status {
        let battery = Some(self.battery());
        let polling_hz = self
            .wireless
            .then(|| self.get(RECEIVER, 1).ok())
            .flatten()
            .and_then(polling_hz);
        let brightness = self
            .get_headset(BRIGHTNESS)
            .ok()
            .filter(|value| *value <= 1000)
            .map(|value| (value + 5) / 10);
        let sleep = (|| -> Option<_> {
            let enabled = self.get_headset(SLEEP).ok()?;
            let timeout = self.get_headset(SLEEP_MS).ok()?;
            let minutes = timeout.div_ceil(60_000);
            (enabled <= 1 && minutes <= MAX_SLEEP_MINUTES)
                .then_some((enabled != 0, if minutes == 0 { 30 } else { minutes }))
        })();
        Status {
            connected: true,
            wireless: self.wireless,
            battery,
            polling_hz,
            brightness,
            sleep,
        }
    }

    pub fn apply(&self, brightness: Option<u32>, sleep: Option<(bool, u32)>) -> Result<()> {
        self.apply_in_mode(brightness, sleep, 1)
    }

    fn apply_in_mode(&self, brightness: Option<u32>, sleep: Option<(bool, u32)>, mode: u32) -> Result<()> {
        if brightness.is_some_and(|value| value > 100)
            || sleep.is_some_and(|(_, minutes)| !(1..=MAX_SLEEP_MINUTES).contains(&minutes))
        {
            return Err("Brightness must be 0–100% and sleep must be 1–90 minutes.".into());
        }
        let mut changes = Vec::with_capacity(3);
        if let Some(value) = brightness {
            changes.push((BRIGHTNESS, value * 10));
        }
        if let Some((enabled, minutes)) = sleep {
            if enabled {
                changes.push((SLEEP_MS, minutes * 60_000));
            }
            changes.push((SLEEP, u32::from(enabled)));
        }
        let changes = changes
            .into_iter()
            .map(|(property, value)| {
                let prior = self.get_headset(property)?;
                Ok((property, prior, value))
            })
            .collect::<Result<Vec<_>>>()?;
        let changes: Vec<_> = changes
            .into_iter()
            .filter(|(_, prior, value)| prior != value)
            .collect();
        if changes.is_empty() {
            return Ok(());
        }
        if self.get_headset(MODE)? != mode {
            return Err("Headset firmware control is unavailable. Close any app controlling the headset and retry.".into());
        }
        for (index, &(property, _, value)) in changes.iter().enumerate() {
            if let Err(error) = self.write_verified(property, value) {
                let mut restored = true;
                for &(property, prior, _) in changes[..=index].iter().rev() {
                    restored &= self.get_headset(property).is_ok_and(|value| value == prior)
                        || self.write_verified(property, prior).is_ok();
                }
                return Err(if restored {
                    error
                } else {
                    format!("{error} Previous headset settings could not be verified.").into()
                });
            }
        }
        Ok(())
    }

    fn write_verified(&self, property: u8, value: u32) -> Result<()> {
        self.set(property, value)?;
        if self.get_headset(property)? != value {
            return Err("The headset did not confirm the saved value.".into());
        }
        Ok(())
    }

    fn get(&self, target: u8, property: u8) -> Result<u32> {
        self.exchange(target, GET, property, None)
    }

    fn set(&self, property: u8, value: u32) -> Result<()> {
        self.exchange(self.headset_target(), SET, property, Some(value))
            .map(|_| ())
    }

    fn exchange(&self, target: u8, command: u8, property: u8, value: Option<u32>) -> Result<u32> {
        let mut reply = [0; 128];
        for _ in 0..16 {
            let length = self.hid.read_timeout(&mut reply, 0)?;
            if length == 0 { break; }
            self.record_button(&reply[..length]);
        }
        let report = packet(target, command, property, value);
        if self.hid.write(&report)? < report.len() {
            return Err("Windows sent an incomplete headset report.".into());
        }
        let until = Instant::now() + Duration::from_millis(270);
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            let length = self
                .hid
                .read_timeout(&mut reply, left.as_millis().max(1) as i32)?;
            self.record_button(&reply[..length]);
            if let Some(value) = decode(&reply[..length], target, command)? {
                return Ok(value);
            }
        }
        Err("The headset did not respond. Check its power and wireless connection.".into())
    }
}

fn valid_battery(raw: u32) -> Option<u32> {
    (raw <= 1000).then_some(raw)
}

fn polling_hz(code: u32) -> Option<u32> {
    // Bragi uses an enum rather than a USB interval in milliseconds.
    match code {
        1 => Some(125),
        2 => Some(250),
        3 => Some(500),
        4 => Some(1000),
        _ => None,
    }
}

fn packet(target: u8, command: u8, property: u8, value: Option<u32>) -> [u8; 64] {
    let mut report = [0; 64];
    report[..4].copy_from_slice(&[2, target, command, property]);
    if let Some(value) = value {
        report[5..9].copy_from_slice(&value.to_le_bytes());
    }
    report
}

fn decode(bytes: &[u8], target: u8, command: u8) -> Result<Option<u32>> {
    if bytes.len() < 4 || bytes[..3] != [1, target & 1, command] {
        return Ok(None);
    }
    if bytes[3] != 0 {
        return Err(format!("Headset command was rejected ({:#04x}).", bytes[3]).into());
    }
    if command == SET { return Ok(Some(0)); }
    let value = bytes.get(4..8).ok_or("Incomplete headset property reply.")?;
    Ok(Some(u32::from_le_bytes(value.try_into().unwrap())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_sleep_uses_little_endian_milliseconds() {
        let report = packet(HEADSET, SET, SLEEP_MS, Some(30 * 60_000));
        assert_eq!(&report[..9], &[2, 9, 1, 0x0e, 0, 0x40, 0x77, 0x1b, 0]);
    }

    #[test]
    fn polling_rate_property_is_a_bragi_enum() {
        assert_eq!(
            [1, 2, 3, 4, 8].map(polling_hz),
            [Some(125), Some(250), Some(500), Some(1000), None]
        );
    }

    #[test]
    fn battery_ignores_receiver_replies_and_rejects_invalid_values() {
        assert_eq!(
            decode(&[1, 0, GET, 0, 0x84, 3, 0, 0], HEADSET, GET).unwrap(),
            None
        );
        let level = decode(&[1, 1, GET, 0, 0x84, 3, 0, 0], HEADSET, GET)
            .unwrap()
            .unwrap();
        assert_eq!(valid_battery(level), Some(900));
        assert_eq!(valid_battery(1001), None);
        assert!(decode(&[1, 1, GET, 5, 0, 0, 0, 0], HEADSET, GET).is_err());
    }
}
