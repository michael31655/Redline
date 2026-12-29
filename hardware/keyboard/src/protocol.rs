use hidapi::{HidApi, HidDevice};
use std::io;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const FRAME_LEN: usize = 144 * 3;

pub fn open() -> Result<HidDevice> {
    let api = HidApi::new()?;
    let mut matches = api.device_list().filter(|device| {
        device.vendor_id() == crate::identity::INVENTORY.0
            && device.product_id() == crate::identity::INVENTORY.1
            && device.interface_number() == 1
            && (device.usage_page(), device.usage()) == (0xffc2, 4)
    });
    let device = matches.next().ok_or("Corsair K70 disconnected.")?;
    if matches.next().is_some() {
        return Err("More than one matching Corsair K70 is connected.".into());
    }
    Ok(device.open_device(&api)?)
}

fn write(device: &HidDevice, data: &[u8]) -> Result<()> {
    let mut report = [0; 65];
    report[1..1 + data.len()].copy_from_slice(data);
    if device.write(&report)? != report.len() {
        return Err(io::Error::new(io::ErrorKind::WriteZero, "partial K70 HID write").into());
    }
    Ok(())
}

pub fn firmware_playback(device: &HidDevice) -> Result<()> {
    write(device, &[0x07, 0x05, 0x01])
}

pub fn apply_frame(device: &HidDevice, frame: &[u8; FRAME_LEN]) -> Result<()> {
    write(device, &[0x07, 0x05, 0x02])?;
    for plane in 0..3 {
        for (index, length) in [(1, 60), (2, 60), (3, 48)] {
            let mut packet = [0; 64];
            packet[..3].copy_from_slice(&[0x7f, index, length]);
            let offset = usize::from(index - 1) * 60;
            for (position, rgb) in frame.as_chunks::<3>().0.iter()
                .skip(offset).take(usize::from(length)).enumerate()
            {
                packet[4 + position] = rgb[plane];
            }
            write(device, &packet)?;
        }
        let channel = plane as u8 + 1;
        write(device, &[0x07, 0x28, channel, 3, if channel == 3 { 2 } else { 1 }])?;
    }
    Ok(())
}
