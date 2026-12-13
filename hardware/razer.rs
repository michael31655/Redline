use hidapi::HidDevice;
use std::{thread, time::Duration};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn razer_report(transaction: u8, class: u8, command: u8, args: &[u8]) -> [u8; 91] {
    let mut report = [0; 91];
    report[2] = transaction;
    report[6..9].copy_from_slice(&[args.len() as u8, class, command]);
    report[9..9 + args.len()].copy_from_slice(args);
    report[89] = report[3..89]
        .iter()
        .fold(0, |checksum, byte| checksum ^ byte);
    report
}

pub fn exchange(
    device: &HidDevice,
    transaction: u8,
    class: u8,
    command: u8,
    args: &[u8],
) -> Result<[u8; 91]> {
    let request = razer_report(transaction, class, command, args);
    device.send_feature_report(&request)?;
    thread::sleep(Duration::from_millis(20));
    let mut response = [0; 91];
    let received = device.get_feature_report(&mut response)?;
    if received < 9 + usize::from(response[6])
        || (command & 0x80 != 0 && received < 9 + args.len())
        || response[1] != 2
        || response[7..9] != request[7..9]
    {
        return Err(format!(
            "Razer command {command:02X} returned status {:02X}",
            response[1]
        )
        .into());
    }
    Ok(response)
}
