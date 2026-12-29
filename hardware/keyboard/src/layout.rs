//! Device geometry in the 1128 x 273 editor canvas. No HID access.
// NXP LED addresses for the K70 RGB MK.2 ANSI layout.
const ROWS: &[&[(&str, usize)]] = &[
    &[
        ("Profile", 0x7d),
        ("Light", 0x89),
        ("Lock", 8),
        ("Mute", 0x14),
        ("Stop", 0x20),
        ("Prev", 0x2c),
        ("Play", 0x38),
        ("Next", 0x44),
    ],
    &[
        ("Esc", 0),
        ("F1", 0xc),
        ("F2", 0x18),
        ("F3", 0x24),
        ("F4", 0x30),
        ("F5", 0x3c),
        ("F6", 0x48),
        ("F7", 0x54),
        ("F8", 0x60),
        ("F9", 0x6c),
        ("F10", 0x78),
        ("F11", 0x84),
        ("F12", 6),
        ("PrtSc", 0x12),
        ("ScrLk", 0x1e),
        ("Pause", 0x2a),
    ],
    &[
        ("`", 1),
        ("1", 0xd),
        ("2", 0x19),
        ("3", 0x25),
        ("4", 0x31),
        ("5", 0x3d),
        ("6", 0x49),
        ("7", 0x55),
        ("8", 0x61),
        ("9", 0x6d),
        ("0", 0x79),
        ("-", 0x85),
        ("=", 7),
        ("Bksp", 0x1f),
        ("Ins", 0x36),
        ("Home", 0x42),
        ("PgUp", 0x4e),
        ("Num", 0x50),
        ("N/", 0x5c),
        ("N*", 0x68),
        ("N-", 0x74),
    ],
    &[
        ("Tab", 2),
        ("Q", 0xe),
        ("W", 0x1a),
        ("E", 0x26),
        ("R", 0x32),
        ("T", 0x3e),
        ("Y", 0x4a),
        ("U", 0x56),
        ("I", 0x62),
        ("O", 0x6e),
        ("P", 0x7a),
        ("[", 0x86),
        ("]", 0x5a),
        ("\\", 0x66),
        ("Del", 0x2b),
        ("End", 0x37),
        ("PgDn", 0x43),
        ("N7", 9),
        ("N8", 0x15),
        ("N9", 0x21),
        ("N+", 0x80),
    ],
    &[
        ("Caps", 3),
        ("A", 0xf),
        ("S", 0x1b),
        ("D", 0x27),
        ("F", 0x33),
        ("G", 0x3f),
        ("H", 0x4b),
        ("J", 0x57),
        ("K", 0x63),
        ("L", 0x6f),
        (";", 0x7b),
        ("'", 0x87),
        ("Enter", 0x7e),
        ("N4", 0x39),
        ("N5", 0x45),
        ("N6", 0x51),
    ],
    &[
        ("LShift", 4),
        ("Z", 0x1c),
        ("X", 0x28),
        ("C", 0x34),
        ("V", 0x40),
        ("B", 0x4c),
        ("N", 0x58),
        ("M", 0x64),
        (",", 0x70),
        (".", 0x7c),
        ("/", 0x88),
        ("RShift", 0x4f),
        ("Up", 0x67),
        ("N1", 0x5d),
        ("N2", 0x69),
        ("N3", 0x75),
        ("NEnt", 0x8c),
    ],
    &[
        ("LCtrl", 5),
        ("LWin", 0x11),
        ("LAlt", 0x1d),
        ("Space", 0x35),
        ("RAlt", 0x59),
        ("RWin", 0x65),
        ("Menu", 0x71),
        ("RCtrl", 0x5b),
        ("Left", 0x73),
        ("Down", 0x7f),
        ("Right", 0x8b),
        ("N0", 0x81),
        ("N.", 0x8d),
    ],
];

fn key_bounds(row: usize, column: usize, name: &str, x: i32) -> (i32, i32, i32) {
    let nav_start = [usize::MAX, 13, 14, 14, usize::MAX, 12, 8][row];
    let pad_start = [usize::MAX, usize::MAX, 17, 17, 13, 13, 11][row];
    let start = if column >= pad_start {
        940 + (column - pad_start) as i32 * 49
    } else if row == 5 && column == nav_start {
        824
    } else if column >= nav_start {
        775 + (column - nav_start) as i32 * 49
    } else {
        match (row, column) {
            (0, 3) => 776,
            (1, 1) => 111,
            (1, 5) | (1, 9) => x + 14,
            _ => x,
        }
    };
    let width = match (row, name) {
        (0, "Profile") => 108,
        (0, "Light" | "Lock") => 68,
        (0, _) => 67,
        (2, "Bksp") => 94,
        (3, "Tab" | "\\") => 69,
        (4, "Caps") => 81,
        (4, "Enter") => 106,
        (5, "LShift") => 97,
        (5, "RShift") => 136,
        (6, "Space") => 305,
        (6, "N0") => 94,
        (6, "N.") => return (1038, 45, 34),
        (6, "LCtrl" | "LWin" | "LAlt" | "RAlt" | "RWin" | "Menu" | "RCtrl") => 55,
        _ => 45,
    };
    let height = if matches!(name, "N+" | "NEnt") {
        73
    } else {
        34
    };
    (start, width, height)
}

fn compact(name: &str) -> &str {
    match name {
        "Menu" => "≡",
        "Light" => "Lt",
        "Lock" => "Lk",
        "PrtSc" => "PS",
        "ScrLk" => "SL",
        "Pause" => "P",
        "PgUp" => "PU",
        "PgDn" => "PD",
        "Home" => "Hm",
        "Left" => "←",
        "Right" => "→",
        "Up" => "↑",
        "Down" => "↓",
        "Num" => "NL",
        "NEnt" => "↵",
        "LCtrl" | "RCtrl" => "Ctl",
        "LWin" | "RWin" => "Win",
        "LAlt" | "RAlt" => "Alt",
        _ => name,
    }
}

pub fn encode() -> Vec<u8> {
    let model = b"Corsair K70 RGB MK.2";
    let mut bytes = vec![1, model.len() as u8];
    bytes.extend_from_slice(model);
    bytes.push(ROWS.iter().map(|row| row.len()).sum::<usize>() as u8);
    for (row, keys) in ROWS.iter().enumerate() {
        let mut x = 24;
        for (column, &(name, led)) in keys.iter().enumerate() {
            let (left, width, height) = key_bounds(row, column, name, x);
            let top = 6 + row as i32 * 37;
            let height = height - if height == 73 { 4 } else { 2 };
            bytes.push(led as u8);
            for value in [left - 18, top, width, height] {
                bytes.extend_from_slice(&(value as u16).to_le_bytes());
            }
            bytes.push(name.len() as u8);
            bytes.extend_from_slice(name.as_bytes());
            let short = compact(name);
            bytes.push(if name == "Menu" { 42 } else { 34 });
            bytes.push(short.len() as u8);
            bytes.extend_from_slice(short.as_bytes());
            x = left + width + 4;
        }
    }
    bytes
}
