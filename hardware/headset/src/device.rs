use crate::Result;
#[cfg(test)]
use std::cell::Cell;
mod recovery;
pub(crate) mod session;
use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::time::{Duration, Instant};

use crate::identity::{CORSAIR, USB_HEADSET, WIRELESS_RECEIVER};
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
use crate::identity::{MAX_SLEEP_MINUTES, RATES};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Battery {
    pub percent: u32,
    pub charging: bool,
    pub wireless: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Status {
    pub battery: Battery,
    pub polling_hz: Option<u32>,
    pub brightness: Option<u32>,
    pub sleep: Option<(bool, u32)>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum PairingEndpoint {
    #[default]
    Missing,
    Ambiguous,
    Unverified,
    Verified,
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

pub(super) fn receiver_status(check_link: bool) -> Result<ReceiverStatus> {
    receiver_status_with(&HidApi::new()?, check_link)
}

pub(super) fn receiver_status_with(api: &HidApi, check_link: bool) -> Result<ReceiverStatus> {
    let (wired_headset, _) = probe(api, USB_HEADSET, false);
    let (receiver, wireless_link) = probe(api, WIRELESS_RECEIVER, check_link);
    Ok(ReceiverStatus {
        receiver,
        wired_headset,
        wireless_link,
    })
}

fn probe(api: &HidApi, pid: u16, check_link: bool) -> (PairingEndpoint, bool) {
    let wireless = pid == WIRELESS_RECEIVER;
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
    let device = Device {
        hid,
        wireless,
        level: 0,
    };
    if device.get(RECEIVER, DEVICE_VENDOR).ok() != Some(u32::from(CORSAIR))
        || device.get(RECEIVER, DEVICE_PRODUCT).ok() != Some(u32::from(pid))
        || !device
            .get(RECEIVER, FIRMWARE)
            .is_ok_and(|version| version != 0)
    {
        return (PairingEndpoint::Unverified, false);
    }
    let linked = wireless
        && check_link
        && device
            .get_headset(BATTERY)
            .ok()
            .and_then(battery_percent)
            .is_some();
    (PairingEndpoint::Verified, linked)
}

fn prefer_link<T, U>(
    mut find_unique: impl FnMut(u16) -> Result<Option<T>>,
    mut connect: impl FnMut(T, bool) -> Result<U>,
) -> Result<U> {
    let mut problem = None;
    for pid in [WIRELESS_RECEIVER, USB_HEADSET] {
        if let Some(candidate) = find_unique(pid)? {
            match connect(candidate, pid == WIRELESS_RECEIVER) {
                Ok(live) => return Ok(live),
                Err(error) => problem = Some(error),
            }
        }
    }
    Err(problem.unwrap_or_else(|| "Connect or power on your Virtuoso SE.".into()))
}

fn target(wireless: bool) -> u8 {
    if wireless { HEADSET } else { RECEIVER }
}

pub(super) struct Device {
    hid: HidDevice,
    wireless: bool,
    level: u32,
}

impl Device {
    pub fn wireless(&self) -> bool {
        self.wireless
    }

    fn headset_target(&self) -> u8 {
        target(self.wireless)
    }

    fn get_headset(&self, property: u8) -> Result<u32> {
        self.get(self.headset_target(), property)
    }

    pub fn open() -> Result<Self> {
        Self::open_with(&HidApi::new()?)
    }

    pub(super) fn open_with(api: &HidApi) -> Result<Self> {
        prefer_link(
            |pid| {
                let mut candidates = interfaces(api, pid);
                let device = candidates.next();
                if candidates.next().is_some() {
                    return Err("More than one matching Virtuoso SE is connected.".into());
                }
                Ok(device)
            },
            |info, wireless| {
                let mut device = Self {
                    hid: info.open_device(api)?,
                    wireless,
                    level: 0,
                };
                device.level = battery_percent(device.get_headset(BATTERY)?)
                    .ok_or("The headset returned an invalid battery level.")?;
                Ok(device)
            },
        )
    }

    pub fn battery(&self) -> Battery {
        Battery {
            percent: self.level,
            charging: self.get_headset(CHARGE).ok() == Some(1),
            wireless: self.wireless,
        }
    }

    pub fn status(&self) -> Status {
        let battery = self.battery();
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
            battery,
            polling_hz,
            brightness,
            sleep,
        }
    }

    pub fn apply(&self, brightness: Option<u32>, sleep: Option<(bool, u32)>) -> Result<()> {
        self.apply_in_mode(brightness, sleep, 1)
    }

    fn apply_in_mode(
        &self,
        brightness: Option<u32>,
        sleep: Option<(bool, u32)>,
        mode: u32,
    ) -> Result<()> {
        update_settings(
            brightness,
            sleep,
            mode,
            |property| self.get_headset(property),
            |property, value| self.write_verified(property, value),
        )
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
            if length == 0 {
                break;
            }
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
            if let Some(value) = decode(&reply[..length], target, command)? {
                return Ok(value);
            }
        }
        Err("No headset response. Check power, the USB cable or the wireless receiver.".into())
    }
}

fn update_settings(
    brightness: Option<u32>,
    sleep: Option<(bool, u32)>,
    mode: u32,
    mut read: impl FnMut(u8) -> Result<u32>,
    mut write_verified: impl FnMut(u8, u32) -> Result<()>,
) -> Result<()> {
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
            let prior = read(property)?;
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
    if read(MODE)? != mode {
        return Err("Headset firmware control is unavailable. Close any app controlling the headset and retry.".into());
    }
    for (index, &(property, _, value)) in changes.iter().enumerate() {
        if let Err(error) = write_verified(property, value) {
            let mut restored = true;
            for &(property, prior, _) in changes[..=index].iter().rev() {
                restored &= read(property).is_ok_and(|value| value == prior)
                    || write_verified(property, prior).is_ok();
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

fn battery_percent(raw: u32) -> Option<u32> {
    (raw <= 1000).then_some(raw / 10)
}

fn polling_hz(code: u32) -> Option<u32> {
    RATES.get(code.checked_sub(1)? as usize).copied().map(u32::from)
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
    if command == SET {
        return Ok(Some(0));
    }
    let value = bytes
        .get(4..8)
        .ok_or("Incomplete headset property reply.")?;
    Ok(Some(u32::from_le_bytes(value.try_into().unwrap())))
}

struct Button {
    source: u8,
    held: bool,
    pending: u8,
}

impl Button {
    fn new(wireless: bool) -> Self {
        Self { source: target(wireless) & 1, held: false, pending: 0 }
    }

    fn drain(
        &mut self,
        wait: bool,
        mut read: impl FnMut(&mut [u8], i32) -> Result<usize>,
    ) -> Result<u8> {
        let mut report = [0; 64];
        for i in 0..32 {
            let count = read(&mut report, if wait && i == 0 { 100 } else { 0 })?;
            if count == 0 {
                return Ok(std::mem::take(&mut self.pending));
            }
            self.report(&report[..count])?;
        }
        Err(format!("Too many queued headset events. {}", crate::wire::MUTE_UNCERTAIN).into())
    }

    fn report(&mut self, bytes: &[u8]) -> Result<()> {
        if let [3, source, 2, state, ..] = bytes {
            if self.source == 1 && *source != 1 {
                return Ok(());
            }
            if *source != self.source || *state > 1 {
                return Err(format!("Unexpected microphone button report. {}", crate::wire::MUTE_UNCERTAIN).into());
            }
            if *state == 1 && !self.held {
                self.pending = self.pending.saturating_add(1);
            }
            self.held = *state == 1;
        }
        Ok(())
    }
}

const OPEN_LIGHT: u8 = 0x0d;
const WRITE_LIGHT: u8 = 0x06;
const RELEASE_LIGHT: u8 = 0x05;

#[derive(Debug)]
struct LedRejection(u8, u8);

impl std::fmt::Display for LedRejection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Mic LED: {} ({:#04x}) rejected ({:#04x}).",
            light_step(self.0),
            self.0,
            self.1
        )
    }
}

impl std::error::Error for LedRejection {}

fn light_step(op: u8) -> &'static str {
    match op {
        OPEN_LIGHT => "open lighting",
        WRITE_LIGHT => "write color",
        RELEASE_LIGHT => "release lighting",
        _ => "unknown command",
    }
}

fn light_ack(route: u8, op: u8, reply: &[u8]) -> Result<bool> {
    if reply.len() < 4 || reply[..3] != [1, route & 1, op] {
        return Ok(false);
    }
    if reply[3] != 0 {
        return Err(LedRejection(op, reply[3]).into());
    }
    Ok(true)
}

impl Device {
    fn send_led(&self, frame: &[u8; 64]) -> Result<()> {
        if frame[1] != self.headset_target() {
            return Err("Headset lighting route changed.".into());
        }
        let op = frame[2];
        if self.hid.write(frame)? != frame.len() {
            return Err(format!("Mic LED: incomplete {} report.", light_step(op)).into());
        }
        let deadline = Instant::now() + Duration::from_millis(270);
        let mut reply = [0; 128];
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            let count = self
                .hid
                .read_timeout(&mut reply, left.as_millis().max(1) as i32)?;
            if light_ack(frame[1], op, &reply[..count])? {
                return Ok(());
            }
        }
        Err(format!("Mic LED: {} ({op:#04x}) timed out.", light_step(op)).into())
    }
}

fn command(route: u8, bytes: &[u8]) -> [u8; 64] {
    let mut report = [0; 64];
    report[..2].copy_from_slice(&[2, route]);
    report[2..2 + bytes.len()].copy_from_slice(bytes);
    report
}

fn lighting(indicator_mode: u8, battery: Battery, logo: [u8; 3]) -> [u8; 64] {
    let mut frame = command(target(battery.wireless), &[WRITE_LIGHT, 0, 9, 0, 0, 0]);
    let indicator = if battery.charging {
        [0, 90, 0]
    } else if battery.percent <= 15 {
        [120, 0, 0]
    } else {
        [0; 3]
    };
    for i in 0..3 {
        frame[8 + i * 3] = logo[i];
        frame[9 + i * 3] = indicator[i];
    }
    frame[10] = if indicator_mode == crate::wire::MUTED { 255 } else { 0 };
    frame[13] = if indicator_mode == crate::wire::ACTIVE { 255 } else { 0 };
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_readback_rolls_back_the_ambiguous_write_then_earlier_changes() {
        let mut writes = Vec::new();
        let mut prior = [0; 16];
        prior[BRIGHTNESS as usize] = 400;
        prior[SLEEP_MS as usize] = 30 * 60_000;
        prior[MODE as usize] = 1;
        let registers = prior.map(Cell::new);
        let result = update_settings(
            Some(90),
            Some((true, 60)),
            1,
            |property| Ok(registers[property as usize].get()),
            |property, value| {
                registers[property as usize].set(value);
                writes.push((property, value));
                if writes.len() == 2 {
                    Err("Readback failed.".into())
                } else {
                    Ok(())
                }
            },
        );
        assert!(result.is_err());
        assert_eq!(
            writes,
            [
                (BRIGHTNESS, 900),
                (SLEEP_MS, 60 * 60_000),
                (SLEEP_MS, 30 * 60_000),
                (BRIGHTNESS, 400)
            ]
        );
        assert_eq!(registers.map(Cell::into_inner), prior);
    }

    #[test]
    fn wrong_mode_or_incomplete_backup_never_writes() {
        for lost_read in [Some(SLEEP_MS), None] {
            assert!(update_settings(
                Some(20),
                Some((true, 30)),
                2,
                |property| if Some(property) == lost_read {
                    Err("Disconnected.".into())
                } else {
                    Ok(1)
                },
                |_, _| panic!("Must not touch settings"),
            )
            .is_err());
        }
    }

    #[test]
    fn timed_sleep_uses_little_endian_milliseconds() {
        let report = packet(HEADSET, SET, SLEEP_MS, Some(30 * 60_000));
        assert_eq!(&report[..9], &[2, 9, 1, 0x0e, 0, 0x40, 0x77, 0x1b, 0]);
    }

    #[test]
    fn status_and_session_refresh_use_whole_percent() {
        for (raw, percent) in [(0, 0), (159, 15), (160, 16), (900, 90), (1000, 100)] {
            assert_eq!(battery_percent(raw), Some(percent));
        }
        assert!(battery_percent(u32::MAX).is_none());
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
        assert_eq!(battery_percent(level), Some(90));
        assert_eq!(battery_percent(1001), None);
        assert!(decode(&[1, 1, GET, 5, 0, 0, 0, 0], HEADSET, GET).is_err());
    }
}

#[cfg(test)]
mod mic_tests {
    use super::*;

    #[test]
    fn logo_color_cannot_override_the_mic_indicator() {
        for wireless in [false, true] {
            let battery = Battery { percent: 99, charging: true, wireless };
            for (mode, expected) in [
                (crate::wire::MUTED, [255,0,0]), (crate::wire::DARK, [0,0,0]),
                (crate::wire::ACTIVE, [0,255,0]),
            ] {
                let frame = lighting(mode, battery, [8,12,200]);
                assert_eq!([frame[8], frame[11], frame[14]], [8,12,200]);
                assert_eq!([frame[10], frame[13], frame[16]], expected);
            }
        }
    }

    #[test]
    fn green_is_off_and_red_is_exclusive_to_mute() {
        for charging in [false, true] {
            let battery = Battery {
                percent: 10,
                charging,
                wireless: true,
            };
            let active = lighting(crate::wire::DARK, battery, [1, 2, 3]);
            let muted = lighting(crate::wire::MUTED, battery, [1, 2, 3]);
            assert_eq!(active[..8], [2, 9, 6, 0, 9, 0, 0, 0]);
            assert_eq!([active[8], active[11], active[14]], [1, 2, 3]);
            assert_eq!([active[10], active[13], active[16]], [0; 3]);
            assert_eq!([muted[10], muted[13], muted[16]], [255, 0, 0]);
        }
    }

    #[test]
    fn lighting_ack_requires_the_right_opcode_and_preserves_device_errors() {
        for (op, name) in [(OPEN_LIGHT, "open lighting"), (WRITE_LIGHT, "write color")] {
            for unrelated in [
                &[1, 1, op][..],
                &[1, 0, op, 0],
                &[1, 1, 5, 3],
                &[3, 1, 2, 1],
            ] {
                assert!(!light_ack(HEADSET, op, unrelated).unwrap());
            }
            assert!(light_ack(HEADSET, op, &[1, 1, op, 0]).unwrap());
            let rejection = light_ack(HEADSET, op, &[1, 1, op, 3]).unwrap_err().to_string();
            assert!(rejection.contains(name) && rejection.contains("0x03"));
        }
    }

    #[test]
    fn usb_frames_confirm_only_direct_replies_and_keep_the_mic_dark_until_muted() {
        let battery = Battery { percent: 100, charging: true, wireless: false };
        for muted in [true, false] {
            let frame = lighting(if muted { crate::wire::MUTED } else { crate::wire::DARK }, battery, [4, 5, 6]);
            assert_eq!(frame[..8], [2, 8, 6, 0, 9, 0, 0, 0]);
            assert_eq!([frame[8], frame[11], frame[14]], [4, 5, 6]);
            assert_eq!([frame[10], frame[13], frame[16]], [if muted { 255 } else { 0 }, 0, 0]);
        }
        for op in [OPEN_LIGHT, RELEASE_LIGHT, WRITE_LIGHT] {
            assert!(!light_ack(RECEIVER, op, &[1, 1, op, 0]).unwrap());
            assert!(light_ack(RECEIVER, op, &[1, 0, op, 0]).unwrap());
            assert!(light_ack(RECEIVER, op, &[1, 0, op, 3]).is_err());
        }
    }

    #[test]
    fn usb_button_rejects_unexpected_sources_and_counts_only_press_edges() {
        let mut button = Button::new(false);
        for state in [1, 1, 0, 0, 1, 0] {
            button.report(&[3, 0, 2, state]).unwrap();
        }
        assert!(button.report(&[3, 1, 2, 1]).is_err());
        assert!(button.report(&[3, 0, 2, 2]).is_err());
        assert_eq!(button.pending, 2);
    }

    #[test]
    fn charging_does_not_steal_a_live_wireless_connection() {
        let selected = prefer_link(
            |pid| {
                assert_eq!(pid, WIRELESS_RECEIVER, "must not open USB while linked");
                Ok(Some(pid))
            },
            |pid, wireless| Ok((pid, wireless)),
        )
        .unwrap();
        assert_eq!(selected, (WIRELESS_RECEIVER, true));
    }

    #[test]
    fn disconnected_or_missing_receiver_allows_real_usb_and_reconnect() {
        for receiver in [None, Some(false), Some(true)] {
            let selected = prefer_link(
                |pid| {
                    Ok(if pid == USB_HEADSET {
                        Some(true)
                    } else {
                        receiver
                    })
                },
                |responds, wireless| {
                    if responds {
                        Ok(wireless)
                    } else {
                        Err("offline".into())
                    }
                },
            )
            .unwrap();
            assert_eq!(selected, receiver == Some(true));
        }
        assert!(prefer_link::<(), ()>(
            |_| Err("ambiguous".into()),
            |_, _| panic!("must not connect after ambiguous enumeration")
        )
        .is_err());
        assert!(prefer_link::<(), ()>(
            |_| Ok(None),
            |_, _| panic!("must not connect without a candidate")
        )
        .is_err());
    }

    #[test]
    fn down_and_release_are_one_press_even_around_other_reports() {
        let mut b = Button::new(true);
        for packet in [
            &[3, 1, 2, 0][..],
            &[3, 1, 2],
            &[3, 1, 2, 1],
            &[1, 1, 1, 0],
            &[3, 1, 2, 1],
            &[3, 1, 2, 0],
        ] {
            b.report(packet).unwrap();
        }
        assert_eq!(b.pending, 1);
        b.report(&[3, 1, 2, 1]).unwrap();
        assert_eq!(b.pending, 2);
    }
}
