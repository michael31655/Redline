use hidapi::{HidApi, HidDevice};
use std::{hash::{DefaultHasher, Hash, Hasher}, io};
pub(crate) type Color = [u8; 3];
pub(crate) type Profile = [Option<Color>; 7];
pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(crate) fn identify() -> Result<(HidDevice, u64)> {
    let api = HidApi::new()?;
    let mut devices = api.device_list().filter(|info| {
        info.vendor_id() == 0x0b05 && info.product_id() == 0x19af &&
        info.interface_number() == 2 && (info.usage_page(), info.usage()) == (0xff72, 0x00a1)
    });
    let device = devices.next().ok_or("Aura controller disconnected.")?;
    if devices.next().is_some() {
        return Err("More than one Aura controller matched.".into());
    }
    let mut hash = DefaultHasher::new();
    device.path().hash(&mut hash);
    Ok((device.open_device(&api)?, hash.finish()))
}

fn write(device: &HidDevice, packet: &[u8]) -> Result<()> {
    if device.write(packet)? != packet.len() {
        return Err(io::Error::new(io::ErrorKind::WriteZero, "partial Aura HID write").into());
    }
    Ok(())
}

#[cfg_attr(not(windows), allow(dead_code))]
fn inspect_firmware(device: &HidDevice, identity: u64) -> Result<[u8; 10]> {
    let topology = aura_topology_unlocked(device)?;
    if !aura_argb_first(device)? {
        return Err("Firmware logo writes are unavailable for this Aura firmware.".into());
    }
    let channel = topology.logo_effect(true);
    logo_packets(channel, topology.onboard, [0; 3])?;
    let mut data = [0; 10];
    data[..8].copy_from_slice(&identity.to_le_bytes());
    data[8..].copy_from_slice(&[channel, topology.onboard]);
    Ok(data)
}

pub(crate) fn firmware_snapshot() -> Result<[u8; 10]> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    inspect_firmware(&device, identity)
}

pub(crate) fn save_firmware(expected: [u8; 10], color: Color) -> Result<()> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    if inspect_firmware(&device, identity)? != expected {
        return Err("The Aura controller changed while the confirmation was open.".into());
    }
    for report in logo_packets(expected[8], expected[9], color)? {
        write(&device, &report)?;
    }
    Ok(())
}

pub(crate) fn apply_aura(device: &HidDevice, profile: Profile, counts: [u8; 3]) -> Result<()> {
    let _reports = lock_aura_reports()?;
    let topology = aura_topology_unlocked(device)?;
    let argb_first = aura_argb_first(device)?;
    for (effect, direct, count, color) in topology.zones(argb_first, profile, counts) {
        let mut mode = [0; 65];
        mode[0] = 0xec;
        mode[1..6].copy_from_slice(&[0x35, effect, 0, 0, 0xff]);
        write(device, &mode)?;
        for offset in (0..count).step_by(20) {
            let length = (count - offset).min(20);
            let commit = if offset + length == count { 0x80 } else { 0 };
            let mut packet = [0; 65];
            packet[..5].copy_from_slice(&[0xec, 0x40, direct | commit, offset, length]);
            for led in packet[5..5 + usize::from(length) * 3].as_chunks_mut::<3>().0 {
                led.copy_from_slice(&color);
            }
            write(device, &packet)?;
        }
    }
    Ok(())
}

pub(crate) struct AuraTopology {
    pub(crate) headers: u8,
    pub(crate) onboard: u8,
    pub(crate) connected: [bool; 3],
}

impl AuraTopology {
    pub(crate) fn logo_effect(&self, argb_first: bool) -> u8 {
        if argb_first { self.headers } else { 0 }
    }

    fn zones(&self, argb_first: bool, colors: Profile, counts: [u8; 3]) -> Vec<(u8, u8, u8, Color)> {
        let first_header = u8::from(!argb_first && self.onboard != 0);
        let mut zones = Vec::new();
        if let Some(color) = colors[0].filter(|_| self.onboard != 0) {
            zones.push((self.logo_effect(argb_first), 4, self.onboard, color));
        }
        for index in 0..self.headers.min(3) {
            let count = counts[usize::from(index)];
            if let Some(color) = colors[4 + usize::from(index)].filter(|_| count != 0) {
                zones.push((first_header + index, index, count, color));
            }
        }
        zones
    }
}

static AURA_REPORT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn lock_aura_reports() -> Result<std::sync::MutexGuard<'static, ()>> {
    AURA_REPORT_LOCK.lock().map_err(|_| "Aura report access was interrupted.".into())
}

pub(crate) fn aura_topology(device: &HidDevice) -> Result<AuraTopology> {
    let _reports = lock_aura_reports()?;
    aura_topology_unlocked(device)
}

fn aura_reply(device: &HidDevice, command: u8, kind: u8) -> Result<Vec<u8>> {
    let mut request = [0; 65];
    request[..2].copy_from_slice(&[0xec, command]);
    write(device, &request)?;
    let mut response = [0; 65];
    let length = device.read_timeout(&mut response, 350)?;
    let start = usize::from(response[0] == 0xec);
    let payload = &response[start..length.max(start)];
    if payload.first() != Some(&kind) {
        return Err("Aura controller returned an unexpected reply.".into());
    }
    Ok(payload.to_vec())
}

pub(crate) fn aura_argb_first(device: &HidDevice) -> Result<bool> {
    let payload = aura_reply(device, 0x82, 0x02)?;
    if !payload[1..].starts_with(b"AULA") {
        return Err("Aura controller firmware could not be identified.".into());
    }
    Ok(payload[1..].starts_with(b"AULA3-AR32"))
}

pub(crate) fn aura_topology_unlocked(device: &HidDevice) -> Result<AuraTopology> {
    let payload = aura_reply(device, 0xb0, 0x30)?;
    if payload.len() < 63 || payload[5] > 4 {
        return Err("Aura controller did not return a usable topology".into());
    }
    let config = &payload[3..];
    let headers = config[2];
    // Aura reports Gen 2 devices as subchannels. A zero count may also mean
    // Gen 1 hardware or a controller whose discovery data is unavailable.
    let connected = std::array::from_fn(|index| {
        index < usize::from(headers)
            && config[3 + index * 6] != 0
            && config[4 + index * 6] == 2
            && (1..=7).contains(&config[32 + index])
    });
    Ok(AuraTopology {
        headers,
        onboard: config[0x1b].min(120),
        connected,
    })
}

#[cfg(test)]
#[test]
fn aura_zone_selection_keeps_header_one_independent_of_the_logo() {
    let topology = AuraTopology { headers: 3, onboard: 2, connected: [false; 3] };
    let mut colors = [None; 7];
    colors[0] = Some([255, 0, 0]);
    colors[4] = Some([0, 0, 255]);
    assert_eq!(topology.zones(true, colors, [30; 3]), [(3, 4, 2, [255, 0, 0]), (0, 0, 30, [0, 0, 255])]);
    assert_eq!(topology.zones(false, colors, [30; 3]), [(0, 4, 2, [255, 0, 0]), (1, 0, 30, [0, 0, 255])]);
}

#[cfg(test)]
#[test]
#[ignore = "reads the local Aura controller"]
fn read_connected_aura() -> Result<()> {
    let (device, _) = identify()?;
    let _reports = lock_aura_reports()?;
    let topology = aura_topology_unlocked(&device)?;
    println!("{} headers, {} onboard LEDs, presence {:?}, AR32 mode map {}", topology.headers, topology.onboard, topology.connected, aura_argb_first(&device)?);
    Ok(())
}

// Effect RGB packs onboard LEDs into a 16-bit mask. Shutdown uses the
// same logo channel with the low-power flag. See OpenRGB's Aura USB docs.
fn logo_packets(channel: u8, count: u8, color: Color) -> Result<[[u8; 65]; 5]> {
    if !(1..=16).contains(&count) || !(1..=4).contains(&channel) {
        return Err("Aura returned an unsupported firmware logo layout.".into());
    }
    let mut output = [[0; 65]; 5];
    let mask = ((1u32 << count) - 1) as u16;
    let [upper, lower] = mask.to_be_bytes();
    for flag in [0u8, 1] {
        let index = usize::from(flag) * 2;
        output[index][..6].copy_from_slice(&[0xec, 0x35, channel, 0, flag, 1]);
        output[index + 1][..5].copy_from_slice(&[0xec, 0x36, upper, lower, flag]);
        for led in output[index + 1][5..5 + 3 * usize::from(count)]
            .as_chunks_mut::<3>()
            .0
        {
            *led = color;
        }
    }
    output[4][..3].copy_from_slice(&[0xec, 0x3f, 0x55]);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_and_shutdown_packets_address_only_the_firmware_logo() {
        let packets = logo_packets(3, 2, [255, 17, 49]).unwrap();
        assert_eq!(&packets[0][..6], &[0xec, 0x35, 3, 0, 0, 1]);
        assert_eq!(&packets[2][..6], &[0xec, 0x35, 3, 0, 1, 1]);
        assert_eq!(
            &packets[3][..11],
            &[0xec, 0x36, 0, 3, 1, 255, 17, 49, 255, 17, 49]
        );
        assert!(packets[3][11..].iter().all(|&value| value == 0));
        assert_eq!(&packets[4][..3], &[0xec, 0x3f, 0x55]);
        assert!(logo_packets(3, 17, [0; 3]).is_err());
    }
}
