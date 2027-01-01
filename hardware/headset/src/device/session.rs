use super::*;
use crate::wire as op;
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

fn battery_bytes(b: Battery) -> [u8; 3] {
    [b.percent as u8, b.charging as u8, b.wireless as u8]
}

fn receiver_bytes(r: ReceiverStatus) -> [u8; 3] {
    [
        r.receiver as u8,
        r.wired_headset as u8,
        r.wireless_link as u8,
    ]
}

fn status_bytes(s: Status, receiver: ReceiverStatus) -> [u8; 11] {
    let mut bytes = [0; 11];
    bytes[..3].copy_from_slice(&battery_bytes(s.battery));
    bytes[3..5].copy_from_slice(&(s.polling_hz.unwrap_or(0) as u16).to_le_bytes());
    bytes[5] = s.brightness.map_or(op::OMIT, |v| v as u8);
    bytes[6..8].copy_from_slice(
        &s.sleep
            .map_or([op::OMIT, 0], |(on, mins)| [on as u8, mins as u8]),
    );
    bytes[8..].copy_from_slice(&receiver_bytes(receiver));
    bytes
}

struct Settings {
    brightness: Option<u32>,
    sleep: Option<(bool, u32)>,
}

fn settings(bytes: &[u8]) -> Result<Settings> {
    let &[brightness, enabled, minutes] = bytes else {
        return Err("Invalid headset settings length.".into());
    };
    let brightness = match brightness {
        0..=100 => Some(u32::from(brightness)),
        op::OMIT => None,
        _ => return Err("Invalid headset brightness.".into()),
    };
    let sleep = match (enabled, u32::from(minutes)) {
        (0 | 1, mins @ 1..=MAX_SLEEP_MINUTES) => Some((enabled != 0, mins)),
        (op::OMIT, 0) if brightness.is_some() => None,
        _ => return Err("Invalid or empty headset settings.".into()),
    };
    Ok(Settings { brightness, sleep })
}

pub(crate) fn dispatch(operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
    if matches!(operation, crate::description_wire::MODEL | crate::description_wire::ENDPOINT | crate::description_wire::PRESET) {
        return crate::metadata::dispatch(operation, input, output);
    }
    let size = match operation {
        op::IDENTIFY | op::PREPARE | op::PREPARE_USB => 8,
        op::RECEIVER | op::BATTERY => 3,
        op::STATUS => 11,
        op::WIRELESS | op::RECOVER | op::RECOVER_USB => 1,
        op::POLL => 4,
        op::APPLY | op::TAKE | op::INITIALIZE | op::LIGHT | op::CONFIGURE | op::RESTORE => 0,
        _ => return Err("Unsupported headset request.".into()),
    };
    let reply = output
        .get_mut(..size)
        .ok_or("Short headset reply buffer.")?;
    if operation == op::IDENTIFY && input.is_empty() {
        reply.copy_from_slice(&op::ID);
        return Ok(size);
    }
    let mut current = SESSION.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(session) = current.as_mut() {
        let payload = input
            .strip_prefix(&session.token)
            .ok_or("Headset session busy or expired.")?;
        if operation == op::RESTORE && payload.is_empty() {
            current.take().unwrap().restore()?;
        } else {
            session.request(operation, payload, reply)?;
        }
        return Ok(size);
    }

    match (operation, input) {
        (op::RECEIVER, [check @ 0..=1]) => {
            reply.copy_from_slice(&receiver_bytes(receiver_status(*check != 0)?))
        }
        (op::BATTERY, []) => reply.copy_from_slice(&battery_bytes(Device::open()?.battery())),
        (op::STATUS, []) => {
            let api = HidApi::new()?;
            let status = Device::open_with(&api)?.status();
            reply.copy_from_slice(&status_bytes(status, receiver_status_with(&api, false)?));
        }
        (op::WIRELESS, []) => reply[0] = Device::open()?.wireless() as u8,
        (op::APPLY, bytes) => {
            let requested = settings(bytes)?;
            Device::open()?.apply(requested.brightness, requested.sleep)?;
        }
        (op::RECOVER | op::RECOVER_USB, []) => {
            reply[0] = recover_interrupted(operation == op::RECOVER)? as u8;
        }
        (op::PREPARE | op::PREPARE_USB, []) => {
            let session = Session::prepare(operation == op::PREPARE)?;
            reply.copy_from_slice(&session.token);
            *current = Some(session);
        }
        _ => return Err("Invalid headset request or inactive session.".into()),
    }
    Ok(size)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Firmware,
    Transitioning,
    Taken,
    Ready,
}

impl Phase {
    fn take(&mut self, write: impl FnOnce(u32) -> Result<()>) -> Result<()> {
        *self = Self::Transitioning;
        write(2)?;
        *self = Self::Taken;
        Ok(())
    }

    fn initialize(&mut self, route: u8, mut send: impl FnMut(&[u8; 64]) -> Result<()>) -> Result<()> {
        let open = command(route, &[OPEN_LIGHT, 0, 1]);
        if let Err(error) = send(&open) {
            if !matches!(
                error.downcast_ref::<LedRejection>(),
                Some(LedRejection(OPEN_LIGHT, 3))
            ) {
                return Err(error);
            }
            send(&command(route, &[RELEASE_LIGHT, 1, 0]))?;
            std::thread::sleep(Duration::from_millis(20));
            send(&open)?;
        }
        *self = Self::Ready;
        Ok(())
    }

    fn restore(&mut self, write: impl FnOnce(u32) -> Result<()>) -> Result<()> {
        if *self != Self::Firmware {
            write(1)?;
            *self = Self::Firmware;
        }
        Ok(())
    }
}

fn product(wireless: bool) -> u16 {
    if wireless { WIRELESS_RECEIVER } else { USB_HEADSET }
}

fn mic_input(wireless: bool, vid: u16, pid: u16, interface: i32, page: u16, usage: u16) -> bool {
    vid == CORSAIR && pid == product(wireless) && interface == 3 && page == 0xff42 && usage == 2
}

fn has_button_report(mut descriptor: &[u8]) -> bool {
    let (mut id, mut width, mut count) = (0, 0, 0);
    let mut bits = 0u32;
    while let Some((&tag, rest)) = descriptor.split_first() {
        let size = [0, 1, 2, 4][(tag & 3) as usize];
        if tag == 0xfe || rest.len() < size {
            return false;
        }
        let mut data = [0; 4];
        data[..size].copy_from_slice(&rest[..size]);
        let value = u32::from_le_bytes(data);
        descriptor = &rest[size..];
        match tag & 0xfc {
            0x84 => id = value,
            0x74 => width = value,
            0x94 => count = value,
            0xa4 | 0xb4 => return false,
            0x80 if id == 3 && value & 1 == 0 => {
                bits = bits.saturating_add(width.saturating_mul(count));
            }
            _ => {}
        }
    }
    (24..=504).contains(&bits)
}

fn verify_usb_events(events: &HidDevice) -> Result<()> {
    let mut data = [0; 4096];
    let len = events.get_report_descriptor(&mut data)?;
    if len == data.len() || !has_button_report(&data[..len]) {
        return Err("USB microphone button report unavailable. Firmware retains control.".into());
    }
    Ok(())
}

fn receiver_key(info: &DeviceInfo) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    info.path().to_bytes().hash(&mut hash);
    info.serial_number().hash(&mut hash);
    hash.finish()
}

fn verify_link(device: &Device, wireless: bool) -> Result<()> {
    if device.wireless() != wireless {
        return Err("Headset connection changed. Waiting for a fresh reading.".into());
    }
    if device.get(RECEIVER, DEVICE_VENDOR)? != u32::from(CORSAIR)
        || device.get(RECEIVER, DEVICE_PRODUCT)? != u32::from(product(wireless))
        || (wireless && device.get_headset(DEVICE_VENDOR)? != u32::from(CORSAIR))
    {
        return Err("Cannot verify the Virtuoso SE connection.".into());
    }
    Ok(())
}

fn require_firmware(mode: u32) -> Result<()> {
    match mode {
        1 => Ok(()),
        2 => Err(
            "Mic already in software mode. Close other headset apps, then restart the headset."
                .into(),
        ),
        _ => Err("Headset mode unavailable. Check power and connection.".into()),
    }
}

fn hand_back(mode: u32, mut write: impl FnMut(u32) -> Result<()>) -> Result<bool> {
    match mode {
        1 => Ok(false),
        2 => {
            write(1)?;
            Ok(true)
        }
        _ => Err("Unexpected headset mode. No recovery attempted.".into()),
    }
}

fn recover_interrupted(wireless: bool) -> Result<bool> {
    let api = HidApi::new()?;
    let mut candidates = interfaces(&api, product(wireless));
    let Some(info) = candidates.next() else {
        return Ok(false);
    };
    if candidates.next().is_some() {
        return Err("Multiple headset connections. Mic recovery skipped.".into());
    }
    let Some(lease) = recovery::Lease::interrupted(receiver_key(info), wireless)? else {
        return Ok(false);
    };
    let device = Device::open_with(&api)?;
    verify_link(&device, wireless)?;
    let changed = hand_back(device.get_headset(MODE)?, |mode| {
        device.write_verified(MODE, mode)
    })?;
    lease.clear()?;
    Ok(changed)
}

fn twice<T>(mut read: impl FnMut() -> Result<T>) -> Result<T> {
    read().or_else(|_| read())
}

fn health_check_due(presses: u8, elapsed: Duration) -> bool {
    presses == 0 && elapsed >= Duration::from_secs(5)
}

struct Session {
    receiver: u64,
    lease: Option<recovery::Lease>,
    token: [u8; 8],
    device: Device,
    events: HidDevice,
    button: Button,
    phase: Phase,
    refresh: Instant,
    battery: Battery,
    previous: Option<[u8; 64]>,
}

impl Session {
    fn prepare(wireless: bool) -> Result<Self> {
        let api = HidApi::new()?;
        let device = Device::open_with(&api)?;
        verify_link(&device, wireless)?;
        require_firmware(device.get_headset(MODE)?)?;
        let mut inputs = api.device_list().filter(|i| {
            mic_input(
                wireless,
                i.vendor_id(),
                i.product_id(),
                i.interface_number(),
                i.usage_page(),
                i.usage(),
            )
        });
        let input = inputs
            .next()
            .ok_or("Headset microphone button input missing.")?;
        let control = interfaces(&api, product(wireless))
            .next()
            .ok_or("Headset control interface missing.")?;
        if inputs.next().is_some() || input.serial_number() != control.serial_number() {
            return Err("Ambiguous headset microphone button input.".into());
        }
        let events = input.open_device(&api)?;
        if !wireless {
            verify_usb_events(&events)?;
        }
        Ok(Self {
            receiver: receiver_key(control),
            lease: None,
            events,
            button: Button::new(wireless),
            token: NEXT.fetch_add(1, Ordering::Relaxed).to_le_bytes(),
            battery: device.battery(),
            device,
            phase: Phase::Firmware,
            refresh: Instant::now(),
            previous: None,
        })
    }

    fn request(&mut self, operation: u32, payload: &[u8], reply: &mut [u8]) -> Result<()> {
        let d = &self.device;
        match (self.phase, operation, payload) {
            (Phase::Firmware, op::TAKE, []) => {
                require_firmware(d.get_headset(MODE)?)?;
                self.button
                    .drain(false, |buf, ms| Ok(self.events.read_timeout(buf, ms)?))?;
                self.phase.take(|mode| d.write_verified(MODE, mode))?;
                self.lease = recovery::Lease::begin(self.receiver, d.wireless())?;
            }
            (Phase::Taken, op::INITIALIZE, []) => {
                std::thread::sleep(Duration::from_millis(20));
                self.phase.initialize(d.headset_target(), |frame| d.send_led(frame))?;
                std::thread::sleep(Duration::from_millis(40));
            }
            (Phase::Ready, op::POLL, [wait @ 0..=1]) => {
                let presses = self.button.drain(*wait == 1, |buf, ms| {
                    Ok(self.events.read_timeout(buf, ms)?)
                })?;
                if health_check_due(presses, self.refresh.elapsed()) {
                    if !d.wireless() && !self.button.held
                        && probe(&HidApi::new()?, WIRELESS_RECEIVER, true).1
                    {
                        reply.copy_from_slice(&op::RADIO_RETURNED);
                        return Ok(());
                    }
                    if twice(|| d.get_headset(MODE))? != 2 {
                        return Err("Headset changed modes.".into());
                    }
                    self.battery.percent = battery_percent(twice(|| d.get_headset(BATTERY))?)
                        .ok_or("Invalid headset battery reading.")?;
                    self.battery.charging = twice(|| d.get_headset(CHARGE))? == 1;
                    self.refresh = Instant::now();
                }
                reply[0] = presses;
                reply[1..].copy_from_slice(&battery_bytes(self.battery));
            }
            (Phase::Ready, op::LIGHT, [indicator @ op::DARK..=op::ACTIVE, r, g, b]) => {
                let frame = lighting(*indicator, self.battery, [*r, *g, *b]);
                if self.previous != Some(frame) {
                    d.send_led(&frame)?;
                    self.previous = Some(frame);
                }
            }
            (Phase::Ready, op::CONFIGURE, bytes) => {
                let requested = settings(bytes)?;
                d.apply_in_mode(requested.brightness, requested.sleep, 2)?;
            }
            _ => return Err("Invalid headset session request or handover order.".into()),
        }
        Ok(())
    }

    fn restore(&mut self) -> Result<()> {
        self.phase
            .restore(|mode| self.device.write_verified(MODE, mode))?;
        if let Some(lease) = self.lease.take() {
            lease.clear()?;
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_can_only_return_software_mode_to_firmware() {
        for mode in [0, 1, 3, 4, u32::MAX] {
            let result = hand_back(mode, |_| panic!("unexpected write"));
            assert_eq!(result.is_ok(), mode == 1);
        }
        let mut writes = Vec::new();
        assert!(hand_back(2, |mode| {
            writes.push(mode);
            Ok(())
        })
        .unwrap());
        assert_eq!(writes, [1]);
        assert!(hand_back(2, |_| Err("readback failed".into())).is_err());
        assert!(require_firmware(2)
            .unwrap_err()
            .to_string()
            .contains("software mode"));
    }

    #[test]
    #[ignore = "live Virtuoso receiver identity and mode queries only"]
    fn inspect_wireless_mic_readiness() -> Result<()> {
        let api = HidApi::new()?;
        let mut candidates = interfaces(&api, WIRELESS_RECEIVER);
        let info = candidates.next().ok_or("No wireless receiver")?;
        if candidates.next().is_some() {
            return Err("Multiple receivers".into());
        }
        let device = Device {
            hid: info.open_device(&api)?,
            wireless: true,
            level: 0,
        };
        let receiver_matches = device.get(RECEIVER, DEVICE_VENDOR)? == u32::from(CORSAIR)
            && device.get(RECEIVER, DEVICE_PRODUCT)? == u32::from(WIRELESS_RECEIVER);
        println!("Receiver identity matches: {receiver_matches}");
        if !receiver_matches {
            return Err("Unexpected receiver".into());
        }
        println!(
            "Headset vendor matches: {}",
            device.get_headset(DEVICE_VENDOR)? == u32::from(CORSAIR)
        );
        println!("Headset operating mode: {}", device.get_headset(MODE)?);
        Ok(())
    }

    #[test]
    fn usb_button_descriptor_requires_real_report_three_input() {
        let valid = [0x85, 3, 0x75, 8, 0x95, 63, 0x81, 2];
        assert!(has_button_report(&valid));
        for length in 0..valid.len() {
            assert!(!has_button_report(&valid[..length]));
        }
        for (offset, bad) in [(1, 1), (5, 2), (5, 64), (6, 0x91), (7, 3)] {
            let mut invalid = valid;
            invalid[offset] = bad;
            assert!(!has_button_report(&invalid));
        }
    }

    #[test]
    #[ignore = "live USB headset button observation only, no control reports"]
    fn inspect_usb_button() -> Result<()> {
        let api = HidApi::new()?;
        let mut inputs = api.device_list().filter(|i| {
            mic_input(false, i.vendor_id(), i.product_id(), i.interface_number(), i.usage_page(), i.usage())
        });
        let input = inputs.next().ok_or("No USB headset button input")?;
        if inputs.next().is_some() {
            return Err("Multiple USB button interfaces".into());
        }
        let events = input.open_device(&api)?;
        verify_usb_events(&events)?;
        println!("USB button report present. Press mute twice within 15 seconds.");
        let mut data = [0; 64];
        let end = Instant::now() + Duration::from_secs(15);
        let mut observed = Vec::new();
        while Instant::now() < end && observed.len() < 4 {
            let n = events.read_timeout(&mut data, 150)?;
            if let [3, source, 2, state, ..] = data[..n] {
                observed.push((source, state));
            }
        }
        println!("USB mic events (source, state): {observed:?}");
        if observed != [(0, 1), (0, 0), (0, 1), (0, 0)] {
            return Err("Wired button pattern unconfirmed. Do not assume software mute works.".into());
        }
        Ok(())
    }

    #[test]
    fn event_collection_must_match_the_selected_connection() {
        assert!(mic_input(true, 0x1b1c, 0x0a3e, 3, 0xff42, 2));
        assert!(mic_input(false, 0x1b1c, 0x0a3d, 3, 0xff42, 2));
        assert!(!mic_input(false, CORSAIR, WIRELESS_RECEIVER, 3, 0xff42, 2));
        assert!(!mic_input(false, CORSAIR, USB_HEADSET, 3, 0xff42, 1));
        for (vid, pid, iface, page, usage) in [
            (CORSAIR, WIRELESS_RECEIVER, 3, 0xff42, 1),
            (CORSAIR, USB_HEADSET, 3, 0xff42, 2),
            (CORSAIR, WIRELESS_RECEIVER, 2, 0xff42, 2),
            (CORSAIR, WIRELESS_RECEIVER, 3, 0x0c, 2),
            (0, WIRELESS_RECEIVER, 3, 0xff42, 2),
        ] {
            assert!(!mic_input(true, vid, pid, iface, page, usage));
        }
    }

    #[test]
    fn stale_hold_is_ignored_and_presses_during_initialization_survive() {
        let mut state = Button::new(true);
        let down = [3, 1, 2, 1];
        let up = [3, 1, 2, 0];
        let mut poll = |wait: bool, reports: &[[u8; 4]]| {
            let mut index = 0;
            state
                .drain(wait, |out, timeout| {
                    assert_eq!(timeout, if wait && index == 0 { 100 } else { 0 });
                    let Some(report) = reports.get(index) else {
                        return Ok(0);
                    };
                    out[..4].copy_from_slice(report);
                    index += 1;
                    Ok(4)
                })
                .unwrap()
        };
        let _stale = poll(false, &[down]);
        assert_eq!(poll(false, &[down, up, [1, 1, 2, 0], down, down]), 1);
        assert_eq!(poll(true, &[down, up]), 0);
        assert_eq!(poll(true, &[down, up, down, up]), 2);
        assert_eq!(poll(true, &[]), 0);
    }

    #[test]
    fn one_lost_reply_is_retried_and_presses_are_never_dropped_by_a_health_check() {
        for lost in 0..3 {
            let mut calls = 0;
            let result = twice(|| {
                calls += 1;
                if calls > lost { Ok(2) } else { Err("No headset response.".into()) }
            });
            assert_eq!(result.is_ok(), lost < 2);
            assert_eq!(calls, (lost + 1).min(2));
        }
        assert!(health_check_due(0, Duration::from_secs(5)));
        assert!(!health_check_due(0, Duration::from_secs(4)));
        assert!(!health_check_due(1, Duration::from_secs(60)));
    }

    #[test]
    fn input_failure_or_flood_stops_the_session() {
        let mut button = Button::new(true);
        assert!(button
            .drain(true, |_, _| Err("disconnected".into()))
            .is_err());
        let flood = button.drain(true, |_, _| Ok(4)).unwrap_err();
        assert!(flood.to_string().contains(op::MUTE_UNCERTAIN));
    }

    #[test]
    fn offline_identity_and_malformed_requests_do_not_open_devices() {
        let mut reply = [0; 11];
        assert_eq!(dispatch(op::IDENTIFY, &[], &mut reply).unwrap(), 8);
        assert_eq!(&reply[..8], b"RLINEHS1");
        for (operation, input, size) in [
            (op::RECOVER, &[][..], 0),
            (op::RECOVER, &[1], 1),
            (op::RECOVER_USB, &[1], 1),
            (op::PREPARE_USB, &[1], 8),
            (op::PREPARE_USB, &[], 7),
            (op::PREPARE, &[][..], 7),
            (op::PREPARE, &[1], 8),
            (op::STATUS, &[], 10),
            (op::BATTERY, &[0], 3),
            (op::RECEIVER, &[2], 3),
            (op::WIRELESS, &[], 0),
            (op::APPLY, &[101, 1, 60], 0),
            (op::APPLY, &[255, 255, 0], 0),
            (op::APPLY, &[100, 1, 91], 0),
            (op::APPLY, &[100, 2, 1], 0),
            (op::TAKE, &[1; 8], 0),
            (op::LIGHT, &[1; 12], 0),
            (op::RESTORE, &[1; 8], 0),
        ] {
            assert!(dispatch(operation, input, &mut reply[..size]).is_err());
        }
    }

    #[test]
    fn fresh_takeover_opens_the_rgb_buffer_directly_and_requires_confirmation() {
        for status in [0, 4] {
            let mut phase = Phase::Taken;
            let result = phase.initialize(HEADSET, |frame| {
                assert_eq!(&frame[..5], &[2, 9, 0x0d, 0, 1]);
                assert!(frame[5..].iter().all(|&v| v == 0));
                assert!(light_ack(HEADSET, frame[2], &[1, 1, 0x0d, status])?);
                Ok(())
            });
            assert_eq!(result.is_ok(), status == 0);
            assert_eq!(phase == Phase::Ready, status == 0);
            let mut restored = false;
            phase
                .restore(|mode| {
                    assert_eq!(mode, 1);
                    restored = true;
                    Ok(())
                })
                .unwrap();
            assert!(restored && phase == Phase::Firmware);
        }
    }

    #[test]
    fn usb_initialization_never_sends_to_the_receiver_link() {
        let mut phase = Phase::Taken;
        let mut sent = Vec::new();
        phase.initialize(RECEIVER, |frame| {
            assert_eq!(frame[..2], [2, 8]);
            sent.push(frame[2]);
            if sent.len() == 1 {
                return Err(LedRejection(OPEN_LIGHT, 3).into());
            }
            Ok(())
        }).unwrap();
        assert_eq!(sent, [OPEN_LIGHT, RELEASE_LIGHT, OPEN_LIGHT]);
        assert!(phase == Phase::Ready);
    }

    #[test]
    fn only_an_explicit_open_rejection_allows_one_release_and_reopen() {
        for failed in [0, 2, 3] {
            let mut phase = Phase::Taken;
            let mut commands = Vec::new();
            let result = phase.initialize(HEADSET, |frame| {
                commands.push(frame[2]);
                if frame[2] == RELEASE_LIGHT {
                    assert_eq!(&frame[..5], &[2, 9, 5, 1, 0]);
                    assert!(frame[5..].iter().all(|&v| v == 0));
                }
                if commands.len() == 1 || commands.len() == failed {
                    return Err(LedRejection(frame[2], 3).into());
                }
                Ok(())
            });
            assert_eq!(result.is_ok(), failed == 0);
            assert_eq!(phase == Phase::Ready, failed == 0);
            let expected = [OPEN_LIGHT, RELEASE_LIGHT, OPEN_LIGHT];
            assert_eq!(commands, &expected[..if failed == 2 { 2 } else { 3 }]);
        }
        let mut calls = 0;
        assert!(Phase::Taken
            .initialize(HEADSET, |_| {
                calls += 1;
                Err("timeout".into())
            })
            .is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn failed_take_and_failed_return_both_require_cleanup() {
        let mut phase = Phase::Firmware;
        phase
            .restore(|_| panic!("read-only preparation must not write"))
            .unwrap();
        let mut writes = Vec::new();
        assert!(phase
            .take(|mode| {
                writes.push(mode);
                Err("ack lost".into())
            })
            .is_err());
        assert!(phase
            .restore(|mode| {
                writes.push(mode);
                Err("unverified".into())
            })
            .is_err());
        phase
            .restore(|mode| {
                writes.push(mode);
                Ok(())
            })
            .unwrap();
        phase.restore(|_| panic!("already restored")).unwrap();
        assert_eq!(writes, [2, 1, 1]);
    }

    #[test]
    fn handback_also_covers_interrupted_led_initialization() {
        for mut phase in [Phase::Taken, Phase::Ready] {
            phase
                .restore(|mode| {
                    assert_eq!(mode, 1);
                    Ok(())
                })
                .unwrap();
            assert!(phase == Phase::Firmware);
        }
    }

    #[test]
    fn settings_treat_omitted_properties_separately_from_off() {
        let a = settings(&[0, 255, 0]).unwrap();
        assert_eq!((a.brightness, a.sleep), (Some(0), None));
        let b = settings(&[255, 0, 90]).unwrap();
        assert_eq!((b.brightness, b.sleep), (None, Some((false, 90))));
        assert!(settings(&[0, 255, 1]).is_err());
    }

    #[test]
    fn status_has_stable_field_order_and_units() {
        let status = Status {
            battery: Battery {
                percent: 90,
                charging: false,
                wireless: true,
            },
            polling_hz: Some(1000),
            brightness: None,
            sleep: Some((true, 30)),
        };
        let receiver = ReceiverStatus {
            receiver: PairingEndpoint::Verified,
            wired_headset: PairingEndpoint::Missing,
            wireless_link: false,
        };
        assert_eq!(
            status_bytes(status, receiver),
            [90, 0, 1, 232, 3, 255, 1, 30, 3, 0, 0]
        );
    }
}
