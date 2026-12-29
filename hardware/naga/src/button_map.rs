//! Offline Trinity control map. Only the model owns source order and positions.
use super::wire::{naga_assignable, DEFAULT_DPI_PAIR};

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
        (DEFAULT_DPI_PAIR.0, "DPI down".into()),
        (DEFAULT_DPI_PAIR.1, "DPI up".into()),
        (3, "Wheel click".into()),
        (4, "Mouse button 4".into()),
        (5, "Mouse button 5".into()),
        (0x34, "Wheel tilt left".into()),
        (0x35, "Wheel tilt right".into()),
    ];
    for &(first, count) in PLATES[1..].iter().rev() {
        buttons.extend((0..count).map(|index| {
            (
                first + index as u8,
                format!("{count}-button plate: {}", index + 1),
            )
        }));
    }
    buttons
}

const TOP: [(&str, Option<u8>); 9] = [
    ("Left click", Some(1)),
    ("Right click", Some(2)),
    ("Wheel click", Some(3)),
    ("Scroll up", Some(6)),
    ("Scroll down", Some(7)),
    ("Tilt left", Some(8)),
    ("Tilt right", Some(9)),
    ("DPI up", None),
    ("DPI down", None),
];

// Each callout has a side, a row, and a point on the rendered mouse.
const CALLOUTS: [(bool, u8, u8, u8); TOP.len()] = [
    (false, 0, 52, 51),
    (true, 0, 123, 51),
    (false, 1, 88, 61),
    (true, 1, 88, 43),
    (true, 3, 88, 79),
    (false, 2, 78, 64),
    (true, 2, 99, 64),
    (false, 3, 88, 100),
    (true, 4, 88, 119),
];

fn side_bounds(view: usize, index: usize) -> [i32; 4] {
    let (cx, cy) = (141, 116);
    match view {
        1 => [cx - 115 + 120 * index as i32, cy - 26, 110, 52],
        2 => {
            let turn = index as f32 * std::f32::consts::TAU / 7.0;
            [
                cx - 25 + (turn.sin() * 96.0).round() as i32,
                cy - 19 - (turn.cos() * 81.0).round() as i32,
                50,
                38,
            ]
        }
        _ => [
            cx - 112 + 78 * (index % 3) as i32,
            cy - 95 + 50 * (index / 3) as i32,
            68,
            40,
        ],
    }
}

fn label(out: &mut Vec<u8>, name: &str) {
    out.push(name.len() as u8);
    out.extend_from_slice(name.as_bytes());
}

pub fn encode() -> Vec<u8> {
    let mut out = vec![1, TOP.len() as u8];
    for (i, (name, code)) in TOP.iter().enumerate() {
        let (right, row, x, y) = CALLOUTS[i];
        out.extend([
            u8::from(right),
            row,
            x,
            y,
            code.unwrap_or(0),
            naga_map_source(0, i).unwrap_or(0),
        ]);
        label(&mut out, name);
    }
    out.push(PLATES.len() as u8);
    for (i, &(_, count)) in PLATES.iter().enumerate() {
        let view = i + 1;
        out.push(count as u8);
        for index in 0..count {
            let source = naga_map_source(view, index).expect("validated Trinity plate");
            out.extend([source, if view == 1 { source } else { 0 }]);
            for value in side_bounds(view, index) {
                out.extend((value as u16).to_le_bytes());
            }
        }
    }
    let choices = naga_physical_buttons();
    out.push(choices.len() as u8);
    for (source, name) in choices {
        out.push(source);
        label(&mut out, &name);
    }
    out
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
