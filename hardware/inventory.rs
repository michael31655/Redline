pub fn encode(entries: &[(u16, u16, &str)], output: &mut [u8]) -> Result<usize, &'static str> {
    if !(1..=8).contains(&entries.len()) {
        return Err("Invalid model count.");
    }
    let mut required = 2;
    for (i, &(vendor, product, label)) in entries.iter().enumerate() {
        if vendor == 0 || entries[..i].iter().any(|&(v, p, _)| (v, p) == (vendor, product)) {
            return Err("Invalid or duplicate USB identity.");
        }
        if label.len() > 64 || label.trim().is_empty() || label.chars().any(char::is_control) {
            return Err("Invalid model label.");
        }
        required += 5 + label.len();
    }
    if output.len() < required {
        return Err("Inventory buffer too small.");
    }
    let mut offset = 2;
    for &(vendor, product, label) in entries {
        let end = offset + 5 + label.len();
        let entry = &mut output[offset..end];
        entry[..2].copy_from_slice(&vendor.to_le_bytes());
        entry[2..4].copy_from_slice(&product.to_le_bytes());
        entry[4] = label.len() as u8;
        entry[5..].copy_from_slice(label.as_bytes());
        offset = end;
    }
    output[..2].copy_from_slice(&[1, entries.len() as u8]);
    Ok(offset)
}
