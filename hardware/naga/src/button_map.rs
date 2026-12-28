//! Trinity layout metadata compiled into the host bridge so the editor
//! works while offline. The DLL still validates every physical write.
use super::wire::naga_assignable;

// View order follows the UI selector. These are physical IDs, not virtual keys.
const PLATES: [(u8, usize); 3] = [(4, 2), (0x50, 7), (0x40, 12)];

pub fn naga_plate_count(view: usize) -> Option<usize> {
    PLATES.get(view.checked_sub(1)?).map(|&(_, count)| count)
}

pub fn naga_map_source(view: usize, index: usize) -> Option<u8> {
    let id = match (view, index) {
        (0, 2) => 3,
        (0, 5) => 0x34,
        (0, 6) => 0x35,
        _ if index < naga_plate_count(view)? => PLATES[view - 1].0 + index as u8,
        _ => return None,
    };
    naga_assignable(id).then_some(id)
}

pub fn naga_physical_buttons() -> Vec<(u8, String)> {
    // Keep the first two entries stable for the previous/next DPI defaults.
    let mut buttons = vec![
        (0x0c, "DPI down".into()),
        (0x0b, "DPI up".into()),
        (3, "Wheel click".into()),
        (4, "Mouse button 4".into()),
        (5, "Mouse button 5".into()),
        (0x34, "Wheel tilt left".into()),
        (0x35, "Wheel tilt right".into()),
    ];
    for &(first, count) in PLATES[1..].iter().rev() {
        buttons.extend((0..count).map(|index| {
            (first + index as u8, format!("{count}-button plate: {}", index + 1))
        }));
    }
    buttons
}

#[test]
fn every_map_target_has_one_valid_onboard_id() {
    let buttons = naga_physical_buttons();
    let allowed: Vec<_> = (0..=u8::MAX).filter(|&id| naga_assignable(id)).collect();
    let mut ids: Vec<_> = buttons.iter().map(|entry| entry.0).collect();
    ids.sort_unstable();
    assert_eq!(ids, allowed);
    assert_eq!((buttons[0].0, buttons[1].0), (0x0c, 0x0b));
    for (view, count, base) in [(1, 2, 4), (2, 7, 0x50), (3, 12, 0x40)] {
        for index in 0..count {
            assert_eq!(naga_map_source(view, index), Some(base + index as u8));
        }
        assert_eq!(naga_map_source(view, count), None);
    }
    for index in [0, 1, 3, 4, 7, 8] {
        assert_eq!(naga_map_source(0, index), None);
    }
    assert_eq!(naga_map_source(4, 0), None);
}
