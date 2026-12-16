use crate::wire::{self, Controller, PumpLighting, Sample, ACCESS, BUSY};
use hidapi::{HidApi, HidDevice};

const RGB_UNKNOWN: u16 = u16::MAX;
pub const REPLY_LEN: usize = 31;

#[derive(Clone, Copy)]
enum Reading {
    Firmware,
    Live(Sample, Option<PumpLighting>),
    Snapshot(Sample, Option<PumpLighting>),
}

impl Reading {
    fn bytes(self) -> [u8; REPLY_LEN] {
        let (kind, sample, rgb) = match self {
            Self::Firmware => (0, [None; 8], None),
            Self::Live(sample, rgb) => (1, sample, rgb),
            Self::Snapshot(sample, rgb) => (2, sample, rgb),
        };
        let mut bytes = [0; REPLY_LEN];
        bytes[0] = kind;
        for (field, value) in bytes[1..17].chunks_exact_mut(2).zip(sample) {
            field.copy_from_slice(&value.unwrap_or(u16::MAX).to_le_bytes());
        }
        for (index, field) in bytes[17..].chunks_exact_mut(2).enumerate() {
            // The transport exposes counts. It does not infer attachment models.
            let count = rgb.map_or(RGB_UNKNOWN, |rgb| rgb.ports[index] as u16);
            field.copy_from_slice(&count.to_le_bytes());
        }
        bytes
    }
}

pub fn read(controller: &Controller, capture: u8) -> Result<[u8; REPLY_LEN], &'static str> {
    let mut access = ACCESS.try_lock();
    if capture != 0 {
        // A passive read may still be finishing. Wait briefly
        // for that read, with a deadline even if another session holds the lock.
        for _ in 0..8 {
            if !matches!(&access, Err(std::sync::TryLockError::WouldBlock)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(35));
            access = ACCESS.try_lock();
        }
    }
    let _access = access.map_err(|_| BUSY)?;
    let api = HidApi::new().map_err(|_| BUSY)?;
    let device = controller.open(&api)?;
    let reading = match wire::mode(&device)? {
        1 if capture == 0 => Reading::Firmware,
        1 if controller.pump => read_with_firmware_return(controller, &device, capture == 1)?,
        2 => {
            let sample = controller.sensors(&device)?;
            let rgb = if capture == 1 && controller.pump { PumpLighting::read(&device).ok() } else { None };
            Reading::Live(sample, rgb)
        }
        _ => return Err("The Commander cannot safely provide telemetry in this mode."),
    };
    Ok(reading.bytes())
}

fn read_with_firmware_return(controller: &Controller, device: &HidDevice, include_topology: bool) -> Result<Reading, &'static str> {
    if wire::icue_running() {
        return Err("iCUE is running. Redline left the controller in firmware mode.");
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wire::query(device, &[1, 3, 0, 2], None)?;
        if wire::mode(device)? != 2 {
            return Err("The Commander did not enter software mode for the snapshot.");
        }
        let sample = controller.sensors(device)?;
        let rgb = if include_topology { PumpLighting::read(device).ok() } else { None };
        Ok(Reading::Snapshot(sample, rgb))
    }));
    // If the application owning the device changed during the read, leave it
    // alone instead of forcing a mode change behind that application's back.
    if wire::icue_running() {
        return Err("iCUE opened during the snapshot. Check the controller in iCUE.");
    }
    wire::query(device, &[1, 3, 0, 1], None).map_err(|_| "Could not restore Commander firmware control.")?;
    if wire::mode(device) != Ok(1) {
        return Err("Could not verify Commander firmware control.");
    }
    result.unwrap_or(Err("The Commander snapshot ended unexpectedly. Firmware control returned."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_report_has_unknown_ports_and_no_sample() {
        let bytes = Reading::Firmware.bytes();
        assert_eq!(bytes[0], 0);
        assert!(bytes[1..].iter().all(|&byte| byte == 255));
    }

    #[test]
    fn snapshots_separate_pwm_rpm_from_rgb_occupancy() {
        let sample = [Some(0), None, Some(1400), None, None, None, Some(2370), Some(278)];
        let rgb = PumpLighting { firmware: [2, 0, 19], ports: [29, 0, 8, 0, 0, 0, 0] };
        let bytes = Reading::Snapshot(sample, Some(rgb)).bytes();
        assert_eq!(bytes[0], 2);
        assert_eq!(&bytes[1..7], &[0, 0, 255, 255, 120, 5]);
        assert_eq!(&bytes[17..23], &[29, 0, 0, 0, 8, 0]);
    }
}
