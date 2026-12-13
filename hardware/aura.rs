use crate::{write, Color, Profile, Result};
use hidapi::HidDevice;

#[cfg(test)]
use crate::{devices, HidApi};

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
    let api = HidApi::new()?;
    let device = devices::device(&api, 0x0b05, 0x19af)?;
    let _reports = lock_aura_reports()?;
    let topology = aura_topology_unlocked(&device)?;
    println!("{} headers, {} onboard LEDs, presence {:?}, AR32 mode map {}", topology.headers, topology.onboard, topology.connected, aura_argb_first(&device)?);
    Ok(())
}
