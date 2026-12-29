pub fn encode(entries: &[(u16, u16, &str)], output: &mut [u8]) -> Result<usize, &'static str> {
    if !(1..=8).contains(&entries.len()) {
        return Err("Invalid model count.");
    }
    let mut offset = 2;
    for &(vendor, product, label) in entries {
        if !(1..=64).contains(&label.len()) || label.chars().any(char::is_control) {
            return Err("Invalid model label.");
        }
        let end = offset + 5 + label.len();
        let entry = output.get_mut(offset..end).ok_or("Inventory buffer too small.")?;
        entry[..2].copy_from_slice(&vendor.to_le_bytes());
        entry[2..4].copy_from_slice(&product.to_le_bytes());
        entry[4] = label.len() as u8;
        entry[5..].copy_from_slice(label.as_bytes());
        offset = end;
    }
    output[..2].copy_from_slice(&[1, entries.len() as u8]);
    Ok(offset)
}
