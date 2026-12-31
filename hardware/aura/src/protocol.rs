use hidapi::{HidApi, HidDevice};
use std::{hash::{DefaultHasher, Hash, Hasher}, io};
pub(crate) type Color = [u8; 3];
pub(crate) type Profile = [Option<Color>; 7];
pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const LOGO_DIRECT_CHANNEL: u8 = 4;

pub(crate) fn identify() -> Result<(HidDevice, u64)> {
    let api = HidApi::new()?;
    let (vendor, product, _) = crate::aura_identity::INVENTORY;
    let mut devices = api.device_list().filter(|info| {
        info.vendor_id() == vendor && info.product_id() == product &&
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
fn inspect_firmware(device: &HidDevice, identity: u64) -> Result<([u8; 10], bool)> {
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
    Ok((data, channels.verified_logo_and_header3))
}

fn inspect_shutdown(device: &HidDevice, identity: u64) -> Result<[u8; 11]> {
    let (legacy, header3) = inspect_firmware(device, identity)?;
    let mut token = [0; 11];
    token[..10].copy_from_slice(&legacy);
    token[10] = 1 | (u8::from(header3) << 1);
    Ok(token)
}

pub(crate) fn shutdown_snapshot() -> Result<[u8; 11]> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    inspect_shutdown(&device, identity)
}

pub(crate) fn save_shutdown(expected: [u8; 11], colors: [Option<Color>; 2]) -> Result<()> {
    let reports = shutdown_packets(expected, colors)?;
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    if inspect_shutdown(&device, identity)? != expected {
        return Err("The Aura controller changed before saving. Reopen Shutdown lighting and retry.".into());
    }
    for report in reports {
        write(&device, &report)?;
    }
    Ok(())
}

pub(crate) fn firmware_snapshot() -> Result<[u8; 10]> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    inspect_firmware(&device, identity).map(|(legacy, _)| legacy)
}

pub(crate) fn save_firmware(expected: [u8; 10], color: Color) -> Result<()> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    if inspect_firmware(&device, identity)?.0 != expected {
        return Err("The Aura controller changed while the confirmation was open.".into());
    }
    for report in logo_packets(expected[8], expected[9], color)? {
        write(&device, &report)?;
    }
    Ok(())
}

pub(crate) fn static_boot(expected: u64, colors: [Color; 2], commit: bool) -> Result<()> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    if expected != identity {
        return Err("The Aura controller changed. Repeat the preview.".into());
    }
    let topology = aura_topology_unlocked(&device)?;
    let firmware = aura_version(&device)?;
    let reports = static_boot_packets(&firmware, &topology, colors, commit)?;
    reports.iter().try_for_each(|report| write(&device, report))
}

fn static_boot_packets(
    firmware: &[u8],
    topology: &AuraTopology,
    [logo, strip]: [Color; 2],
    commit: bool,
) -> Result<Vec<[u8; 65]>> {
    let channels = topology.channels(firmware)?;
    if !channels.verified_logo_and_header3 || (logo == [0; 3] && strip == [0; 3]) {
        return Err("Expected a supported Aura layout and visible boot colors.".into());
    }
    let mut reports = vec![
        effect_packet(channels.logo_effect, false, 1),
        effect_color_packet(0, topology.onboard, false, logo),
        effect_packet(channels.first_header_effect + 2, false, 1),
        effect_color_packet(topology.onboard + 2, 1, false, strip),
    ];
    if commit {
        reports.push(commit_packet());
    }
    Ok(reports)
}

pub(crate) fn configure_dark_boot(expected_identity: Option<u64>) -> Result<()> {
    let _lock = lock_aura_reports()?;
    let (device, identity) = identify()?;
    if expected_identity.is_some_and(|expected| expected != identity) {
        return Err("The Aura controller changed before configuring dark boot.".into());
    }
    let topology = aura_topology_unlocked(&device)?;
    let firmware = aura_version(&device)?;
    for packet in dark_boot_packets(&firmware, &topology)? {
        write(&device, &packet)?;
    }
    Ok(())
}

fn dark_boot_packets(firmware: &[u8], topology: &AuraTopology) -> Result<Vec<[u8; 65]>> {
    if firmware != b"AULA3-AR32-0309" || topology.headers != 3 || topology.onboard != 2 {
        return Err("Dark boot is unavailable for this Aura firmware and layout.".into());
    }
    let channels = topology.channels(firmware)?;
    let mut packets = Vec::with_capacity(9);
    let zones = std::iter::once((channels.logo_effect, 0, topology.onboard))
        .chain((0..topology.headers).map(|header| {
            (channels.first_header_effect + header, topology.onboard + header, 1)
        }));
    for (channel, first, count) in zones {
        packets.push(effect_packet(channel, false, 0));
        packets.push(effect_color_packet(first, count, false, [0; 3]));
    }
    packets.push(commit_packet());
    Ok(packets)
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
    verified_logo_and_header3: bool,
}

impl AuraTopology {
    fn channels(&self, firmware: &[u8]) -> Result<ChannelMap> {
        if !firmware.starts_with(b"AULA") {
            return Err("Aura controller firmware could not be identified.".into());
        }
        let ar32 = firmware.starts_with(b"AULA3-AR32");
        let confirmed_logo_first = firmware == b"AULA3-AR32-0309"
            && self.headers == 3 && self.onboard == 2;
        let logo_first = !ar32 || confirmed_logo_first;
        Ok(ChannelMap {
            logo_effect: if logo_first { 0 } else { self.headers },
            first_header_effect: u8::from(logo_first && self.onboard != 0),
            firmware_logo: ar32 && self.headers != 0,
            verified_logo_and_header3: confirmed_logo_first,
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
    decode_topology(&payload)
}

fn decode_topology(payload: &[u8]) -> Result<AuraTopology> {
    if payload.len() < 63 || payload[5] > 4 {
        return Err("Aura controller did not return a usable topology".into());
    }
    let config = &payload[3..];
    let headers = config[2];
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
fn topology_requires_a_complete_report_and_positive_gen2_evidence() {
    let mut reply = [0; 63];
    reply[5] = 3;
    reply[30] = 2;
    for len in 0..reply.len() {
        assert!(decode_topology(&reply[..len]).is_err());
    }
    for index in 0..3 {
        for (enabled, generation, count, expected) in [
            (0, 2, 1, false), (1, 1, 1, false), (1, 2, 0, false),
            (1, 2, 1, true), (1, 2, 7, true), (1, 2, 8, false),
        ] {
            let mut report = reply;
            report[6 + index * 6] = enabled;
            report[7 + index * 6] = generation;
            report[35 + index] = count;
            let topology = decode_topology(&report).unwrap();
            assert_eq!((topology.headers, topology.onboard), (3, 2));
            assert_eq!(topology.connected, std::array::from_fn(|i| i == index && expected));
            report[5] = index as u8;
            assert_eq!(decode_topology(&report).unwrap().connected, [false; 3]);
        }
    }
    reply[5] = 5;
    assert!(decode_topology(&reply).is_err());
}

#[cfg(test)]
#[test]
fn each_ar32_output_routes_only_its_own_color_and_led_count() {
    let board = AuraTopology { headers: 3, onboard: 2, connected: [false; 3] };
    for (slot, effect, direct, count) in [(0, 0, 4, 2), (4, 1, 0, 9), (5, 2, 1, 18), (6, 3, 2, 27)] {
        let mut profile = [None; 7];
        let color = [slot as u8, 50, 123];
        profile[slot] = Some(color);
        let map = board.channels(b"AULA3-AR32-0309").unwrap();
        assert_eq!(board.zones(map, profile, [9, 18, 27]), [(effect, direct, count, color)]);
    }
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

fn shutdown_packets(token: [u8; 11], colors: [Option<Color>; 2]) -> Result<Vec<[u8; 65]>> {
    let [logo, header3] = colors;
    if logo.is_none() && header3.is_none() {
        return Err("Choose a shutdown color first.".into());
    }
    let mut packets = Vec::with_capacity(5);
    if let Some(color) = logo {
        if token[10] & 1 == 0 || token[8] > 4 || !(1..=16).contains(&token[9]) {
            return Err("Shutdown lighting is unavailable for this motherboard logo.".into());
        }
        packets.push(effect_packet(token[8], true, 1));
        packets.push(effect_color_packet(0, token[9], true, color));
    }
    if let Some(color) = header3 {
        if token[10] & 2 == 0 || token[8] != 0 || token[9] != 2 {
            return Err("Shutdown lighting is unavailable for ARGB header 3 on this controller.".into());
        }
        packets.push(effect_packet(3, true, 1));
        packets.push(effect_color_packet(4, 1, true, color));
    }
    packets.push(commit_packet());
    Ok(packets)
}

fn commit_packet() -> [u8; 65] {
    let mut commit = [0; 65];
    commit[..3].copy_from_slice(&[0xec, 0x3f, 0x55]);
    commit
}

fn effect_color_packet(first: u8, count: u8, shutdown: bool, color: Color) -> [u8; 65] {
    let mask = (((1u32 << count) - 1) << first) as u16;
    let [high, low] = mask.to_be_bytes();
    let start = 5 + usize::from(first) * 3;
    let end = start + usize::from(count) * 3;
    let mut packet = [0; 65];
    packet[..5].copy_from_slice(&[0xec, 0x36, high, low, u8::from(shutdown)]);
    for led in packet[start..end].as_chunks_mut::<3>().0 {
        *led = color;
    }
    packet
}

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
        assert!(!other_topology.channels(firmware).unwrap().verified_logo_and_header3);
        assert!(!topology.channels(b"AULA3-AR32-0308").unwrap().verified_logo_and_header3);
        assert!(topology.channels(firmware).unwrap().verified_logo_and_header3);
    }

    #[test]
    fn shutdown_profile_writes_only_off_state_and_checks_header_support() {
        let mut token = [0; 11];
        token[9..].copy_from_slice(&[2, 3]);
        let packets = shutdown_packets(token, [Some([11, 12, 13]), Some([21, 22, 23])]).unwrap();
        assert_eq!(packets.len(), 5);
        assert_eq!(&packets[0][..6], &[0xec, 0x35, 0, 0, 1, 1]);
        assert_eq!(&packets[1][..11], &[0xec, 0x36, 0, 3, 1, 11, 12, 13, 11, 12, 13]);
        assert_eq!(&packets[2][..6], &[0xec, 0x35, 3, 0, 1, 1]);
        assert_eq!(&packets[3][..5], &[0xec, 0x36, 0, 0x10, 1]);
        assert!(packets[3][5..17].iter().all(|&byte| byte == 0));
        assert_eq!(&packets[3][17..20], &[21, 22, 23]);
        assert_eq!(&packets[4][..3], &[0xec, 0x3f, 0x55]);
        assert_eq!(shutdown_packets(token, [None, Some([1; 3])]).unwrap().len(), 3);
        token[10] = 1;
        assert!(shutdown_packets(token, [None, Some([1; 3])]).is_err());
        assert!(shutdown_packets(token, [None; 2]).is_err());
    }

    #[test]
    fn boot_trial_preserves_shutdown_and_never_touches_unselected_headers() {
        let board = AuraTopology { headers: 3, onboard: 2, connected: [false; 3] };
        let colors = [[9, 80, 30], [40, 12, 250]];
        let preview = static_boot_packets(b"AULA3-AR32-0309", &board, colors, false).unwrap();
        assert_eq!(preview.len(), 4);
        assert_eq!(&preview[0][..6], &[0xec, 0x35, 0, 0, 0, 1]);
        assert_eq!(&preview[1][..11], &[0xec, 0x36, 0, 3, 0, 9, 80, 30, 9, 80, 30]);
        assert_eq!(&preview[2][..6], &[0xec, 0x35, 3, 0, 0, 1]);
        assert_eq!(&preview[3][..5], &[0xec, 0x36, 0, 16, 0]);
        assert_eq!(&preview[3][5..17], &[0; 12]);
        assert_eq!(&preview[3][17..20], &colors[1]);
        let saved = static_boot_packets(b"AULA3-AR32-0309", &board, colors, true).unwrap();
        assert_eq!(saved.len(), 5);
        assert_eq!(&saved[..4], &preview);
        assert_eq!(&saved[4][..3], &[0xec, 0x3f, 0x55]);
        assert!(static_boot_packets(b"AULA3-AR32-0207", &board, colors, true).is_err());
        assert!(static_boot_packets(b"AULA3-AR32-0309", &board, [[0; 3]; 2], true).is_err());
        let other = AuraTopology { onboard: 1, ..board };
        assert!(static_boot_packets(b"AULA3-AR32-0309", &other, colors, true).is_err());
    }

    #[test]
    fn dark_boot_addresses_only_known_aura_zones_before_one_commit() {
        let topology = AuraTopology { headers: 3, onboard: 2, connected: [false; 3] };
        let packets = dark_boot_packets(b"AULA3-AR32-0309", &topology).unwrap();
        assert_eq!(packets.len(), 9);
        for (channel, (reports, mask)) in packets[..8].as_chunks::<2>().0.iter().zip([3, 4, 8, 16]).enumerate() {
            assert_eq!(&reports[0][..6], &[0xec, 0x35, channel as u8, 0, 0, 0]);
            assert_eq!(&reports[1][..5], &[0xec, 0x36, 0, mask, 0]);
            assert!(reports[1][5..].iter().all(|byte| *byte == 0));
        }
        assert_eq!(&packets[8][..3], &[0xec, 0x3f, 0x55]);
        assert!(dark_boot_packets(b"AULA3-AR32-0207", &topology).is_err());
        let other_topology = AuraTopology { headers: 2, ..topology };
        assert!(dark_boot_packets(b"AULA3-AR32-0309", &other_topology).is_err());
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
