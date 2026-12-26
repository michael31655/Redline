use crate::wire::{self, Controller, PumpLighting, Sample, ACCESS, BUSY};
use hidapi::{HidApi, HidDevice};

const RGB_UNKNOWN: u16 = u16::MAX;
pub const REPLY_LEN: usize = 31;
pub const FIRMWARE_TABLE_LEN: usize = 24;
pub const FIRMWARE_CURVE_RECORD_LEN: usize = 30;
pub const FIRMWARE_CURVE_DATA_LEN: usize = 1 + 7 * FIRMWARE_CURVE_RECORD_LEN;
pub const FIRMWARE_CURVE_REPORT_LEN: usize = 5 + FIRMWARE_CURVE_DATA_LEN;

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
        for (field, value) in bytes[1..17].as_chunks_mut::<2>().0.iter_mut().zip(sample) {
            field.copy_from_slice(&value.unwrap_or(u16::MAX).to_le_bytes());
        }
        for (index, field) in bytes[17..].as_chunks_mut::<2>().0.iter_mut().enumerate() {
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
    with_firmware_return(device, || {
        let sample = controller.sensors(device)?;
        let rgb = if include_topology { PumpLighting::read(device).ok() } else { None };
        Ok(Reading::Snapshot(sample, rgb))
    })
}

fn with_firmware_return<T>(
    device: &HidDevice,
    read: impl FnOnce() -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    if wire::icue_running() {
        return Err("iCUE is running. Redline left the controller in firmware mode.");
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wire::query(device, &[1, 3, 0, 2], None)?;
        if wire::mode(device)? != 2 {
            return Err("The Commander did not enter software mode for the snapshot.");
        }
        read()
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

// These readers never enter a software-owned controller or write device settings.
fn in_firmware_snapshot<T>(
    controller: &Controller,
    read: impl FnOnce(&HidDevice, [u8; 3]) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    if !controller.pump {
        return Err("Firmware cooling checks require a supported liquid cooler.");
    }
    let _access = ACCESS.try_lock().map_err(|_| BUSY)?;
    let api = HidApi::new().map_err(|_| BUSY)?;
    let device = controller.open(&api)?;
    if wire::mode(&device)? != 1 {
        return Err("Use firmware and close other cooling controllers before checking firmware.");
    }
    let firmware = wire::query(&device, &[2, 0x13], None)?;
    let version: [u8; 3] = firmware.get(..3).and_then(|bytes| bytes.try_into().ok())
        .ok_or("Missing Commander firmware version.")?;
    if version[0] != 2 {
        return Err("This firmware cooling table format is unverified.");
    }
    with_firmware_return(&device, || read(&device, version))
}

fn firmware_endpoint<T>(
    device: &HidDevice, address: u8, read: impl FnOnce() -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    let result = wire::query(device, &[0x0d, 0, address, 0x6d], None).and_then(|_| read());
    wire::query(device, &[0x05, 1, 0], None)?;
    result
}

pub fn firmware_fan_table(controller: &Controller) -> Result<[u8; FIRMWARE_TABLE_LEN], &'static str> {
    in_firmware_snapshot(controller, |device, version| {
        let modes = firmware_endpoint(device, 0x60, || wire::query(device, &[0x08, 0, 1], Some(3)))?;
        let duties = firmware_endpoint(device, 0x61, || wire::query(device, &[0x08, 0, 1], Some(4)))?;
        if modes.first() != Some(&7) || duties.first() != Some(&7)
            || modes.len() < 8 || duties.len() < 15
        {
            return Err("Unrecognized Commander firmware cooling table.");
        }
        let mut reply = [0; FIRMWARE_TABLE_LEN];
        reply[..3].copy_from_slice(&version);
        reply[3..10].copy_from_slice(&modes[1..8]);
        reply[10..].copy_from_slice(&duties[1..15]);
        Ok(reply)
    })
}

/// Inspect both reported curve selectors. A type match is evidence of a readable
/// table. Whether the controller executes or retains it is a separate check.
pub fn firmware_curve_reports(controller: &Controller) -> Result<Vec<u8>, &'static str> {
    in_firmware_snapshot(controller, |device, version| {
        let identity = device.get_device_info().map_err(|_| BUSY)?;
        if identity.product_id() != 0x0c32 || version != [2, 0, 19] {
            return Err("Curve probing is only validated for Commander ST firmware 2.0.19.");
        }
        let mut reports = Vec::with_capacity(2 * FIRMWARE_CURVE_REPORT_LEN);
        for address in [0x62, 0x64] {
            let mut report = [0; FIRMWARE_CURVE_REPORT_LEN];
            report[0] = address;
            let outcome = firmware_endpoint(device, address, || {
                let first = wire::query(device, &[0x08, 0, 1], None)?;
                let (kind, initial) = first.split_first_chunk::<2>().ok_or("Short curve response.")?;
                report[1..3].copy_from_slice(kind);
                if *kind != [5, 0] {
                    return Ok(());
                }
                let mut data = initial.to_vec();
                for packet in [2, 3] {
                    if data.len() >= FIRMWARE_CURVE_DATA_LEN {
                        break;
                    }
                    data.extend(wire::query(device, &[0x08, 0, packet], None)?);
                }
                let count = data.len().min(FIRMWARE_CURVE_DATA_LEN);
                report[3..5].copy_from_slice(&(count as u16).to_le_bytes());
                report[5..5 + count].copy_from_slice(&data[..count]);
                Ok(())
            });
            if outcome.is_err() {
                // An endpoint rejecting the read should not hide the other selector.
                // The firmware return is verified by the outer snapshot guard.
                report[1..].fill(0xff);
            }
            reports.extend(report);
        }
        Ok(reports)
    })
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
