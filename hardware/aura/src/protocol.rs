use hidapi::{HidApi, HidDevice};
use std::{hash::{DefaultHasher, Hash, Hasher}, io};
pub(crate) type Color = [u8; 3];
pub(crate) type Profile = [Option<Color>; 7];
pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LOGO_DIRECT_CHANNEL: u8 = 4;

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
    let channels = topology.channels(&aura_version(device)?)?;
    if !channels.firmware_logo {
        return Err("Firmware logo writes are unavailable for this Aura firmware.".into());
    }
    let channel = channels.logo_effect;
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
    let channels = topology.channels(&aura_version(device)?)?;
    for (effect, direct, count, color) in topology.zones(channels, profile, counts) {
        write(device, &effect_packet(effect, false, 0xff))?;
        for offset in (0..count).step_by(20) {
            let length = (count - offset).min(20);
            let packet = direct_packet(direct, offset, length, offset + length == count, color);
            write(device, &packet)?;
        }
    }
    Ok(())
}

fn effect_packet(channel: u8, shutdown: bool, mode: u8) -> [u8; 65] {
    let mut packet = [0; 65];
    packet[..6].copy_from_slice(&[0xec, 0x35, channel, 0, u8::from(shutdown), mode]);
    packet
}

fn direct_packet(channel: u8, offset: u8, length: u8, last: bool, color: Color) -> [u8; 65] {
    let mut packet = [0; 65];
    packet[..5].copy_from_slice(&[0xec, 0x40, channel | (u8::from(last) << 7), offset, length]);
    for led in packet[5..5 + usize::from(length) * 3].as_chunks_mut::<3>().0 {
        led.copy_from_slice(&color);
    }
    packet
}

pub(crate) struct AuraTopology {
    pub(crate) headers: u8,
    pub(crate) onboard: u8,
    pub(crate) connected: [bool; 3],
}

struct ChannelMap {
    logo_effect: u8,
    first_header_effect: u8,
    firmware_logo: bool,
}

impl AuraTopology {
    fn channels(&self, firmware: &[u8]) -> Result<ChannelMap> {
        if !firmware.starts_with(b"AULA") {
            return Err("Aura controller firmware could not be identified.".into());
        }
        let ar32 = firmware.starts_with(b"AULA3-AR32");
        // On this firmware and topology, effect channel 3 belongs to header 3.
        // The live logo test confirmed effect channel 0 and direct channel 4.
        let confirmed_logo_first = firmware == b"AULA3-AR32-0309"
            && self.headers == 3 && self.onboard == 2;
        let logo_first = !ar32 || confirmed_logo_first;
        Ok(ChannelMap {
            logo_effect: if logo_first { 0 } else { self.headers },
            first_header_effect: u8::from(logo_first && self.onboard != 0),
            firmware_logo: ar32 && self.headers != 0,
        })
    }

    fn zones(&self, channels: ChannelMap, colors: Profile, counts: [u8; 3]) -> Vec<(u8, u8, u8, Color)> {
        let mut zones = Vec::new();
        if let Some(color) = colors[0].filter(|_| self.onboard != 0) {
            zones.push((channels.logo_effect, LOGO_DIRECT_CHANNEL, self.onboard, color));
        }
        for index in 0..self.headers.min(3) {
            let count = counts[usize::from(index)];
            if let Some(color) = colors[4 + usize::from(index)].filter(|_| count != 0) {
                zones.push((channels.first_header_effect + index, index, count, color));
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

fn aura_version(device: &HidDevice) -> Result<Vec<u8>> {
    let payload = aura_reply(device, 0x82, 0x02)?;
    Ok(payload[1..].split(|byte| *byte == 0).next().unwrap_or_default().to_vec())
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
    let headers_first = topology.channels(b"AULA3-AR32-0207").unwrap();
    let logo_first = topology.channels(b"AULA3-6K75-0206").unwrap();
    assert_eq!(topology.zones(headers_first, colors, [30; 3]), [(3, 4, 2, [255, 0, 0]), (0, 0, 30, [0, 0, 255])]);
    assert_eq!(topology.zones(logo_first, colors, [30; 3]), [(0, 4, 2, [255, 0, 0]), (1, 0, 30, [0, 0, 255])]);
}

#[cfg(test)]
#[test]
#[ignore = "reads the local Aura controller"]
fn read_connected_aura() -> Result<()> {
    let (device, _) = identify()?;
    let _reports = lock_aura_reports()?;
    let topology = aura_topology_unlocked(&device)?;
    let version = aura_version(&device)?;
    let channels = topology.channels(&version)?;
    println!("{}: {} headers, {} onboard LEDs, presence {:?}, logo effect channel {}",
        String::from_utf8_lossy(&version), topology.headers, topology.onboard, topology.connected, channels.logo_effect);
    Ok(())
}

// Effect RGB packs onboard LEDs into a 16-bit mask. Shutdown uses the
// same logo channel with the low-power flag. See OpenRGB's Aura USB docs.
fn logo_packets(channel: u8, count: u8, color: Color) -> Result<[[u8; 65]; 5]> {
    if !(1..=16).contains(&count) || channel > 4 {
        return Err("Aura returned an unsupported firmware logo layout.".into());
    }
    let mut output = [[0; 65]; 5];
    let mask = ((1u32 << count) - 1) as u16;
    let [upper, lower] = mask.to_be_bytes();
    for flag in [0u8, 1] {
        let index = usize::from(flag) * 2;
        output[index] = effect_packet(channel, flag != 0, 1);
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
    fn ar32_0309_routes_logo_and_third_header_independently() {
        let topology = AuraTopology { headers: 3, onboard: 2, connected: [false; 3] };
        let firmware = b"AULA3-AR32-0309";
        let color = [25, 95, 190];
        for (index, expected_effect, expected_direct, count) in [
            (0, 0, 0x84, 2), (4, 1, 0x80, 12), (5, 2, 0x81, 12), (6, 3, 0x82, 12),
        ] {
            let mut colors = [None; 7];
            colors[index] = Some(color);
            let zones = topology.zones(topology.channels(firmware).unwrap(), colors, [12; 3]);
            let [(effect, direct, leds, rgb)] = zones.as_slice() else {
                panic!("expected exactly one selected zone");
            };
            assert_eq!(&effect_packet(*effect, false, 0xff)[..6], &[0xec, 0x35, expected_effect, 0, 0, 0xff]);
            assert_eq!(&direct_packet(*direct, 0, *leds, true, *rgb)[..8], &[0xec, 0x40, expected_direct, 0, count, 25, 95, 190]);
        }

        let channels = topology.channels(firmware).unwrap();
        assert!(channels.firmware_logo);
        let packets = logo_packets(channels.logo_effect, topology.onboard, color).unwrap();
        assert_eq!(&packets[0][..6], &[0xec, 0x35, 0, 0, 0, 1]);
        assert_eq!(&packets[2][..6], &[0xec, 0x35, 0, 0, 1, 1]);

        let other_topology = AuraTopology { onboard: 4, ..topology };
        assert_eq!(other_topology.channels(firmware).unwrap().logo_effect, 3);
    }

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
