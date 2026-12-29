pub const INVENTORY: (u16, u16, &str) = (0x1532, 0x0c04, "Razer Firefly V2");

pub fn encode() -> Vec<u8> {
    use super::wire::{Ink::*, STRIPES, VERSION};
    let (vendor, product, name) = INVENTORY;
    let mut data = vec![VERSION];
    data.extend(vendor.to_le_bytes());
    data.extend(product.to_le_bytes());
    for text in [name, "Synapse", "Set the mousepad lighting color."] {
        data.push(u8::try_from(text.len()).unwrap());
        data.extend(text.as_bytes());
    }
    data.push(151);
    let layers = [
        ([-2i16, -117, 4, 43], 0, Outline, Outline),
        ([-166, -79, 332, 158], 11, Edge, Edge),
        ([-165, -78, 330, 156], 10, Dim, Dim),
        ([-164, -77, 328, 154], 9, Light, Light),
        ([-161, -74, 322, 148], 6, Field, Field),
        ([-160, -73, 320, 146], 5, Surface, Surface),
        ([-28, -83, 56, 11], 4, Field, Outline),
        ([128, -59, 20, 10], STRIPES, Light, Surface),
    ];
    data.push(layers.len() as u8);
    for (bounds, shape, fill, edge) in layers {
        for value in bounds {
            data.extend(value.to_le_bytes());
        }
        data.extend([shape, fill as u8, edge as u8]);
    }
    data
}
