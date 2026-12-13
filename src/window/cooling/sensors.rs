use hidapi::{HidApi, HidDevice};
pub(super) mod drive;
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
const HANDLE: u8 = 0xed;
static ACCESS: Mutex<()> = Mutex::new(());
const TIMEOUT: &str = "No sensor response. Check controller access and rescan.";
const BUSY: &str = "Controller busy or disconnected. Retrying…";
const INVALID: &str = "Unrecognized sensor response. Check controller firmware.";

fn query(device: &HidDevice, command: &[u8], kind: Option<u8>) -> Result<Vec<u8>, &'static str> {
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

fn endpoint(device: &HidDevice, address: u8, kind: u8) -> Result<Vec<u8>, &'static str> {
    let result = query(device, &[0x0d, HANDLE, address], None)
        .and_then(|_| query(device, &[0x08, HANDLE], Some(kind)));
    let close = query(device, &[0x05, 1, HANDLE, address], None);
    close?;
    result
}

fn decode(pump: bool, speeds: &[u8], ports: &[u8], temps: &[u8]) -> Reading {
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

impl Controller {
    pub fn pump_lighting(&self) -> Result<PumpLighting, &'static str> {
        let _connection = ACCESS.try_lock().map_err(|_| BUSY)?;
        let api = HidApi::new().map_err(|_| BUSY)?;
        let device = api.open_path(&self.path).map_err(|_| BUSY)?;
        PumpLighting::read(&device)
    }
    fn sample(&self, api: &HidApi) -> Reading {
        let _lock = ACCESS.try_lock().map_err(|_| BUSY)?;
        let device = api.open_path(&self.path).map_err(|_| BUSY)?;
        self.sensors(&device)
    }

    fn sensors(&self, device: &HidDevice) -> Reading {
        let speeds = endpoint(device, 0x17, 6)?;
        let ports = endpoint(device, 0x1a, 9)?;
        let temps = if self.pump {
            endpoint(device, 0x21, 0x10).unwrap_or_default()
        } else {
            Vec::new()
        };
        decode(self.pump, &speeds, &ports, &temps)
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PumpLighting {
    pub firmware: [u8; 3],
    pub ports: [usize; 7],
}

impl PumpLighting {
    pub fn check_frame(self, frame: &[crate::Color]) -> Result<(), &'static str> {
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

    fn read(device: &HidDevice) -> Result<Self, &'static str> {
        let firmware = query(device, &[2, 0x13], None)?;
        let firmware = firmware.get(..3).ok_or(INVALID)?.try_into().map_err(|_| INVALID)?;
        let ports = parse_light_ports(&endpoint(device, 0x20, 0x0f)?)?;
        Ok(Self { firmware, ports })
    }
}

fn parse_light_ports(data: &[u8]) -> Result<[usize; 7], &'static str> {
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

#[cfg(test)]
#[test]
fn pump_only_frames_reject_other_rgb_ports_and_mismatched_layouts() {
    let mut lighting = PumpLighting { firmware: [2, 0, 19], ports: [29, 0, 0, 0, 0, 0, 0] };
    assert!(lighting.check_frame(&[[0; 3]; 29]).is_ok());
    assert!(lighting.check_frame(&[[0; 3]; 24]).is_err());
    lighting.ports[1] = 8;
    assert!(lighting.check_frame(&[[0; 3]; 29]).is_err());
}

pub struct Monitor {
    pub readings: mpsc::Receiver<Reading>,
    // Dropping the view disconnects the channel and wakes the worker immediately.
    _stop: mpsc::Sender<()>,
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
}
