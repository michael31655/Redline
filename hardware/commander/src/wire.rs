// Commander wire protocol, ported verbatim from the host driver
// (`src/window/cooling/sensors.rs` and `sensors/drive.rs`) so the module and
// the pre-split host emit identical HID frames (CONTRACT §10).
use hidapi::{HidApi, HidDevice};
use std::{
    ffi::CString,
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};

// Six fan ports, followed by the pump and coolant (in tenths of a degree).
pub type Sample = [Option<u16>; 8];
pub type Reading = Result<Sample, &'static str>;

#[derive(Clone)]
pub struct Controller {
    pub path: CString,
    pub pump: bool,
}

// Private Commander handle. Passive sampling only opens sensor endpoints.
// A separate, explicitly started session owns temporary fan control.
pub const HANDLE: u8 = 0xed;
pub static ACCESS: Mutex<()> = Mutex::new(());
pub const BUSY: &str = "Controller busy or disconnected. Retrying…";
const TIMEOUT: &str = "No sensor response. Check controller access and rescan.";
const INVALID: &str = "Unrecognized sensor response. Check controller firmware.";

pub fn query(device: &HidDevice, command: &[u8], kind: Option<u8>) -> Result<Vec<u8>, &'static str> {
    let mut request = [0u8; 65];
    request[1] = 8;
    request[2..2 + command.len()].copy_from_slice(command);
    device.write(&request).map_err(|_| BUSY)?;
    let start = Instant::now();
    let mut reply = [0; 96];
    while start.elapsed() < Duration::from_millis(350) {
        let n = device.read_timeout(&mut reply, 100).map_err(|_| BUSY)?;
        if n < 3 || reply[0] != 0 || reply[1] != command[0] {
            continue;
        }
        if reply[2] != 0 {
            return Err("Commander rejected a request.");
        }
        if let Some(kind) = kind {
            if n < 6 || reply[3..5] != [kind, 0] {
                continue;
            }
            return Ok(reply[5..n].to_vec());
        }
        return Ok(reply[3..n].to_vec());
    }
    Err(TIMEOUT)
}

pub fn endpoint(device: &HidDevice, address: u8, kind: u8) -> Result<Vec<u8>, &'static str> {
    let result = query(device, &[0x0d, HANDLE, address], None)
        .and_then(|_| query(device, &[0x08, HANDLE], Some(kind)));
    let close = query(device, &[0x05, 1, HANDLE, address], None);
    close?;
    result
}

pub fn decode(pump: bool, speeds: &[u8], ports: &[u8], temps: &[u8]) -> Reading {
    let offset = usize::from(pump);
    let count = 6 + offset;
    if speeds.len() < 1 + count * 2
        || speeds[0] as usize != count
        || ports.len() < 1 + count
        || ports[0] as usize != count
    {
        return Err(INVALID);
    }
    let mut sample = [None; 8];
    for channel in 0..count {
        let slot = if pump && channel == 0 {
            6
        } else {
            channel - offset
        };
        let pos = 1 + 2 * channel;
        let rpm = u16::from_le_bytes([speeds[pos], speeds[pos + 1]]);
        if matches!(ports[1 + channel], 0x07 | 0x02) && rpm <= 30000 {
            sample[slot] = Some(rpm);
        }
    }
    if pump && temps.len() >= 4 && temps[0] > 0 && temps[1] == 0 {
        let temp = u16::from_le_bytes([temps[2], temps[3]]);
        sample[7] = (1..=1000).contains(&temp).then_some(temp);
    }
    Ok(sample)
}

pub fn parse_light_ports(data: &[u8]) -> Result<[usize; 7], &'static str> {
    if data.first() != Some(&7) || data.len() < 29 {
        return Err("Unrecognized cooler LED topology.");
    }
    let mut ports = [0; 7];
    for (port, entry) in ports.iter_mut().zip(data[1..].as_chunks::<4>().0) {
        if u16::from_le_bytes([entry[0], entry[1]]) == 2 {
            *port = usize::from(u16::from_le_bytes([entry[2], entry[3]]));
            if *port > 128 {
                return Err("Cooler reported an unsupported LED count.");
            }
        }
    }
    Ok(ports)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PumpLighting {
    pub firmware: [u8; 3],
    pub ports: [usize; 7],
}

impl PumpLighting {
    pub fn check_frame(self, frame: &[[u8; 3]]) -> Result<(), &'static str> {
        if self.firmware[0] != 2 {
            return Err("This cooler firmware has no verified pump RGB frame format.");
        }
        if !matches!(self.ports[0], 24 | 29) || frame.len() != self.ports[0] {
            return Err("Pump colors do not match the detected LED layout.");
        }
        if self.ports[1..].iter().any(|&count| count != 0) {
            return Err("The pump shares its RGB stream with connected fan LEDs.");
        }
        Ok(())
    }

    pub fn read(device: &HidDevice) -> Result<Self, &'static str> {
        let firmware = query(device, &[2, 0x13], None)?;
        let firmware = firmware.get(..3).ok_or(INVALID)?.try_into().map_err(|_| INVALID)?;
        let ports = parse_light_ports(&endpoint(device, 0x20, 0x0f)?)?;
        Ok(Self { firmware, ports })
    }
}

// Enumeration mirrors the host scan (`src/window/cooling.rs` detect()):
// vid 0x1b1c on interface 0; Commander Pro (0x0c10) is a fan-only hub.
pub struct Entry {
    pub path: CString,
    pub name: String,
    pub controller: bool,
    pub pump: bool,
}

pub fn enumerate() -> Result<Vec<Entry>, &'static str> {
    let api = HidApi::new().map_err(|_| BUSY)?;
    let mut sources: Vec<Entry> = Vec::new();
    for device in api
        .device_list()
        .filter(|device| device.vendor_id() == 0x1b1c && device.interface_number() == 0)
    {
        let name = match device.product_id() {
            0x0c32 => "Corsair Commander ST",
            0x0c1c => "Corsair Commander Core",
            0x0c2a => "Corsair Commander Core XT",
            0x0c10 => "Corsair Commander Pro",
            _ => continue,
        };
        let suffix = sources
            .iter()
            .filter(|entry| entry.name.starts_with(name))
            .count()
            + 1;
        sources.push(Entry {
            path: device.path().to_owned(),
            name: if suffix == 1 {
                name.into()
            } else {
                format!("{name} ({suffix})")
            },
            controller: device.product_id() != 0x0c10,
            pump: matches!(device.product_id(), 0x0c32 | 0x0c1c),
        });
    }
    Ok(sources)
}

impl Controller {
    // Wired into the op table in Phase 3/4 (UI sampling path); kept complete
    // now so the module is self-contained when the host stops owning pages.
    #[allow(dead_code)]
    pub fn pump_lighting(&self) -> Result<PumpLighting, &'static str> {
        let _connection = ACCESS.try_lock().map_err(|_| BUSY)?;
        let api = HidApi::new().map_err(|_| BUSY)?;
        let device = api.open_path(&self.path).map_err(|_| BUSY)?;
        PumpLighting::read(&device)
    }
    pub fn sample(&self, api: &HidApi) -> Reading {
        let _lock = ACCESS.try_lock().map_err(|_| BUSY)?;
        let device = api.open_path(&self.path).map_err(|_| BUSY)?;
        self.sensors(&device)
    }

    pub fn sensors(&self, device: &HidDevice) -> Reading {
        let speeds = endpoint(device, 0x17, 6)?;
        let ports = endpoint(device, 0x1a, 9)?;
        let temps = if self.pump {
            endpoint(device, 0x21, 0x10).unwrap_or_default()
        } else {
            Vec::new()
        };
        decode(self.pump, &speeds, &ports, &temps)
    }

    #[allow(dead_code)]
    pub fn monitor(self) -> Monitor {
        let (sender, readings) = mpsc::sync_channel(1);
        let (stop, shutdown) = mpsc::channel();
        std::thread::spawn(move || {
            let Ok(api) = HidApi::new() else {
                let _ = sender.send(Err(BUSY));
                return;
            };
            loop {
                let start = Instant::now();
                let sample = self.sample(&api);
                let interval = Duration::from_secs(if sample.is_ok() { 2 } else { 6 });
                if sender.send(sample).is_err() {
                    return;
                }
                if !matches!(
                    shutdown.recv_timeout(interval.saturating_sub(start.elapsed())),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    return;
                }
            }
        });
        Monitor {
            readings,
            _stop: stop,
        }
    }
}

#[allow(dead_code)]
pub struct Monitor {
    pub readings: mpsc::Receiver<Reading>,
    // Dropping the view disconnects the channel and wakes the worker immediately.
    _stop: mpsc::Sender<()>,
}

// Lighting and fan write path, ported from `sensors/drive.rs`.
pub fn led_count(ports: &[u8]) -> Result<usize, &'static str> {
    if ports.is_empty() {
        return Err("Missing cooler LED topology.");
    }
    let count = parse_light_ports(ports)?.into_iter().sum();
    if !(1..=256).contains(&count) { return Err("No supported cooler LEDs detected."); }
    Ok(count)
}

pub fn rgb_payload(mut colors: impl ExactSizeIterator<Item = [u8; 3]>) -> Vec<u8> {
    let leds = colors.len();
    let mut payload = Vec::with_capacity(6 + leds * 3);
    payload.extend(((leds * 3 + 2) as u16).to_le_bytes());
    payload.extend([0, 0, 0x12, 0]);
    for color in colors.by_ref() { payload.extend(color); }
    payload
}

// Commander Core color endpoint. It runs on the fan session's existing
// connection and never changes ownership or the configured pump speed.
pub fn set_lighting(device: &HidDevice, color: [u8; 3]) -> Result<(), &'static str> {
    let leds = led_count(&endpoint(device, 0x20, 0x0f)?)?;
    send_lighting(device, &rgb_payload(std::iter::repeat_n(color, leds)))
}

pub fn send_lighting(device: &HidDevice, payload: &[u8]) -> Result<(), &'static str> {
    let mut command = Vec::with_capacity(63);
    query(device, &[0x0d, 0, 0x22], None)?;
    let result = (|| {
        for (index, chunk) in payload.chunks(61).enumerate() {
            command.clear();
            command.extend([if index == 0 { 0x06 } else { 0x07 }, 0]);
            command.extend(chunk);
            query(device, &command, None)?;
        }
        Ok(())
    })();
    let close = query(device, &[0x05, 1, 0, 0x22], None).map(|_| ());
    result.and(close)
}

pub fn fan_command(duties: [Option<u8>; 6]) -> Vec<u8> {
    let mut command = vec![6, HANDLE, 0, 0, 0, 0, 7, 0, 0];
    for (index, duty) in duties.into_iter().enumerate() {
        if let Some(duty) = duty {
            // Channel zero belongs to the pump and is always omitted.
            command.extend([index as u8 + 1, 0, duty, 0]);
            command[8] += 1;
        }
    }
    command[2] = (command.len() - 6) as u8;
    command
}

pub fn send_fans(device: &HidDevice, duties: [Option<u8>; 6]) -> Result<(), &'static str> {
    let result = query(device, &[0x0d, HANDLE, 0x18], None)
        .and_then(|_| query(device, &fan_command(duties), None));
    query(device, &[5, 1, HANDLE, 0x18], None)?;
    result.map(|_| ())
}

pub fn mode(device: &HidDevice) -> Result<u8, &'static str> {
    query(device, &[2, 3, 0], None)?
        .first()
        .copied()
        .ok_or(BUSY)
}

pub fn icue_running() -> bool {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::*,
    };
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut process = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Process32FirstW(snapshot, &mut process) == 0;
        while !found {
            let name = process
                .szExeFile
                .split(|&unit| unit == 0)
                .next()
                .unwrap_or_default();
            if name.len() == 8 && String::from_utf16_lossy(name).eq_ignore_ascii_case("iCUE.exe") {
                found = true;
            } else if Process32NextW(snapshot, &mut process) == 0 {
                break;
            }
        }
        CloseHandle(snapshot);
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pump_is_separate_from_fans_and_zero_is_a_reading() {
        let speeds = [7, 0xed, 8, 0x57, 3, 0, 0, 0xff, 0xff, 1, 3, 2, 3, 3, 3];
        let ports = [7, 7, 7, 2, 0, 7, 7, 7];
        let sample = decode(true, &speeds, &ports, &[1, 0, 47, 1]).unwrap();
        assert_eq!(
            sample,
            [
                Some(855),
                Some(0),
                None,
                Some(769),
                Some(770),
                Some(771),
                Some(2285),
                Some(303)
            ]
        );
        assert!(decode(true, &speeds[..10], &ports, &[]).is_err());
        assert!(decode(false, &speeds, &ports, &[]).is_err());
    }

    #[test]
    fn fan_only_hub_has_no_pump_or_coolant() {
        let speeds = [6, 10, 3, 0, 0, 0, 0, 0, 0, 0, 0, 20, 3];
        let sample = decode(false, &speeds, &[6, 7, 0, 0, 0, 0, 7], &[]).unwrap();
        assert_eq!(
            sample,
            [Some(778), None, None, None, None, Some(788), None, None]
        );
    }

    #[test]
    fn pump_only_frames_reject_other_rgb_ports_and_mismatched_layouts() {
        let mut lighting = PumpLighting { firmware: [2, 0, 19], ports: [29, 0, 0, 0, 0, 0, 0] };
        assert!(lighting.check_frame(&[[0; 3]; 29]).is_ok());
        assert!(lighting.check_frame(&[[0; 3]; 24]).is_err());
        lighting.ports[1] = 8;
        assert!(lighting.check_frame(&[[0; 3]; 29]).is_err());
    }

    #[test]
    fn cooler_rgb_payload_uses_verified_connected_led_count() {
        let mut layout = vec![0; 29];
        layout[0] = 7;
        layout[1..5].copy_from_slice(&[2, 0, 33, 0]);
        layout[5..9].copy_from_slice(&[2, 0, 8, 0]);
        layout[9..13].copy_from_slice(&[3, 0, 8, 0]);
        let leds = led_count(&layout).unwrap();
        assert_eq!(leds, 41);
        let packet = rgb_payload(std::iter::repeat_n([255, 128, 0], leds));
        assert_eq!(&packet[..9], &[125, 0, 0, 0, 0x12, 0, 255, 128, 0]);
        assert_eq!(packet.chunks(61).count(), 3);
        layout[3] = 255;
        assert!(led_count(&layout).is_err());
    }

    #[test]
    fn fan_packet_omits_pump_and_missing_channels() {
        let packet = fan_command([Some(40), None, None, None, None, Some(70)]);
        assert_eq!(
            &packet[2..],
            &[11, 0, 0, 0, 7, 0, 2, 1, 0, 40, 0, 6, 0, 70, 0]
        );
    }
}