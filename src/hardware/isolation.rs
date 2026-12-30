use super::Device;
use std::{env, fs, path::Path, process::Command};

const PROBE: &str = "REDLINE_TEST_MODULE_FIXTURE";
const DLLS: [Device; Device::ALL.len()] = Device::ALL;

fn selected(case: &str, device: Device) -> bool {
    if let Some(mask) = case.strip_prefix("mask-") {
        let index = DLLS.iter().position(|&d| d == device).unwrap();
        return mask.parse::<u16>().unwrap() & (1 << index) != 0;
    }
    if let Some(id) = case.strip_prefix("damaged-") {
        return device.id() != id;
    }
    if case.starts_with("empty-") || case.starts_with("incompatible-") {
        return true;
    }
    match case {
        "portable" | "all" | "missing" | "missing-ram" | "swapped" | "portable-missing" => true,
        "missing-transport" => device == Device::Pump,
        "both" => matches!(device, Device::Mouse | Device::Headset),
        _ => case == device.id(),
    }
}

fn available(case: &str, device: Device) -> bool {
    selected(case, device)
        && !matches!(case, "missing" | "swapped" | "portable-missing")
        && !(case == "missing-ram" && device == Device::Ram)
        && case.strip_prefix("empty-") != Some(device.id())
        && case.strip_prefix("incompatible-") != Some(device.id())
}

fn has_transport(case: &str, feature: Device) -> bool {
    available(case, feature)
        && case != "missing-transport"
        && (!selected(case, Device::Cooling) || available(case, Device::Cooling))
}

fn check_fixture(case: &str) {
    let mut expected = Vec::new();
    for device in Device::ALL {
        let enabled = selected(case, device);
        assert_eq!(device.enabled(), enabled, "{case}: {device:?}");
        let available = available(case, device);
        let result = device.module();
        assert_eq!(result.is_ok(), available, "{case}: {device:?}");
        if !available {
            if device == Device::Ram {
                assert!(super::ram::open().is_err());
            }
            if device == Device::Headset {
                assert!(super::headset::model().is_err());
                assert!(super::headset::Reader::open().is_err());
                assert!(super::headset::preset(0).is_err());
            }
            if device == Device::Firefly {
                assert!(super::firefly::layout().is_err(), "{case}: unexpected mousepad");
            }
            if device == Device::Aura {
                assert!(super::aura::layout().is_err(), "{case}: unexpected board layout");
            }
            continue;
        }
        let module = result.unwrap();
        if matches!(device, Device::Aura | Device::Cooling | Device::Keyboard) {
            assert!(module.call(33, &[], &mut [0; 4]).is_err());
            assert!(module.call(33, &[2], &mut [0; 560]).is_err());
        }
        match device {
            Device::Aura => expected.push((0x0b05, 0x19af, "ASUS Aura")),
            Device::Keyboard => expected.push((0x1b1c, 0x1b49, "Corsair K70 RGB MK.2")),
            Device::Cooling => expected.extend([
                (0x1b1c, 0x0c2a, "Corsair Commander Core XT"),
                (0x1b1c, 0x0c10, "Corsair Commander Pro"),
            ]),
            _ => {}
        }
        match device {
            Device::Firefly => {
                assert_eq!(super::firefly::layout().unwrap(), super::firefly::fixture());
                assert!(module.call(32, &[], &mut [0; 8]).is_err());
                assert!(module.call(32, &[1], &mut [0; 512]).is_err());
            }
            Device::Aura => {
                let layout = super::aura::layout().unwrap();
                assert_eq!(layout.zones.iter().map(|z| z.slot).collect::<Vec<_>>(), [0, 4, 5, 6]);
                assert_eq!(layout.zones[3].caption, "ARGB header 3");
                assert_eq!(layout.zones[0].picker, "ASUS motherboard logo");
                assert_eq!(layout.owner, "Aura");
                assert!(module.call(8, &[], &mut [0; 2]).is_err());
                assert!(module.call(8, &[1], &mut [0; 512]).is_err());
            }
            Device::Keyboard => {
                let actual = super::keyboard::layout().unwrap();
                let expected = super::keyboard::fixture();
                assert_eq!(actual, expected);
            }
            Device::Mouse | Device::Headset => {
                if device == Device::Mouse {
                    let map = crate::devices::naga_button_map().unwrap();
                    assert_eq!(map, crate::devices::naga_map_fixture());
                    crate::devices::verify_preview();
                    crate::devices::verify_mouse_rules();
                    assert!(module.call(14, &[], &mut [0; 127]).is_err());
                    assert!(module.call(14, &[1], &mut [0; 128]).is_err());
                    for op in 15..=21 {
                        assert!(module.call(op, &[], &mut []).is_err());
                    }
                }
                if device == Device::Headset {
                    super::headset::verify_metadata();
                    assert!(module.call(6, &[], &mut [0; 511]).is_err());
                    assert!(module.call(6, &[1], &mut [0; 512]).is_err());
                    assert!(module.call(7, &[255, 255], &mut [0; 1]).is_err());
                    assert!(module.call(7, &[1, 0, 255], &mut [0; 1]).is_err());
                    assert!(module.call(8, &[0], &mut [0; 8]).is_err());
                    assert!(module.call(8, &[3], &mut [0; 4096]).is_err());
                }
                let magic = if device == Device::Mouse {
                    b"RLNAGA01"
                } else {
                    b"RLINEHS1"
                };
                let mut identity = [0; 8];
                assert_eq!(module.call(0, &[], &mut identity).unwrap(), 8);
                assert_eq!(&identity, magic);
                assert!(module.call(0, &[], &mut [0; 7]).is_err());
                assert!(module.call(u32::MAX, &[], &mut []).is_err());
            }
            Device::Pump => {
                super::aio::manifest().unwrap();
            }
            Device::Ram => {
                let ram = super::ram::open().unwrap();
                assert!(ram.call(14, &[0; 4], &mut [0; 17]).is_err());
                assert!(ram.call(14, &4u32.to_le_bytes(), &mut [0; 16]).is_err());
                let mut frame = [0; 74];
                frame[..2].fill(15);
                for op in [0, 1, 2, 4] {
                    let mut out = [0xaa];
                    assert_eq!(ram.call(op, &frame, &mut out).unwrap_err().to_string(), super::ram::PRESET_ONLY);
                    assert_eq!(out, [0xaa]);
                }
            }
            _ => {}
        }
        let entry = match device {
            Device::Keyboard => c"redline_keyboard_v1",
            Device::Firefly => c"redline_firefly_v1",
            _ => c"redline_backend_v1",
        };
        module.0.entry(entry).unwrap();
    }
    if has_transport(case, Device::Cooling) || has_transport(case, Device::Pump) {
        expected.extend([
            (0x1b1c, 0x0c32, "Corsair Commander ST"),
            (0x1b1c, 0x0c1c, "Corsair Commander Core"),
        ]);
    }
    let inventory = super::inventory::models();
    let mut actual: Vec<_> = inventory.iter().map(|(v, p, n)| (*v, *p, n.as_str())).collect();
    expected.sort_unstable();
    actual.sort_unstable();
    assert_eq!(actual, expected, "{case}: USB model inventory");
    if case == "cooling" {
        crate::window::check_cooling_resize();
    }
    if case == "ram" {
        crate::window::check_ram_only();
    }
    if case == "firefly" {
        crate::window::check_mousepad_only();
    }
    for feature in [Device::Cooling, Device::Pump] {
        let available = has_transport(case, feature);
        assert_eq!(
            feature.commander_transport().is_ok(),
            available,
            "{case}: {feature:?}"
        );
    }
    if available(case, Device::Mouse) {
        assert_eq!(crate::devices::naga_raw_id().unwrap(), "VID_1532&PID_0067");
    } else {
        assert!(crate::devices::naga_raw_id().is_err());
        assert!(crate::devices::mouse_model().is_err());
        if !selected(case, Device::Mouse) {
            assert!(crate::devices::DpiProfiles::parse("0\n1\n800\n1800\n4500\n9000\n16000").is_ok());
        }
    }
}

#[test]
#[ignore = "requires freshly built Astra DLLs, offline metadata, hidden editor and profile checks only"]
fn astra_selection() {
    if let Ok(case) = env::var(PROBE) {
        return check_fixture(&case);
    }

    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let validation = target.join("validation/astra");
    fs::create_dir_all(&validation).unwrap();
    let source = if env::var_os("REDLINE_TEST_SPLIT").is_some() {
        validation.join("split/modules")
    } else {
        target.join("astra/beta/Hardware")
    };
    let root = validation.join(format!("module-check-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let test = root.join("module-check.exe");
    fs::copy(env::current_exe().unwrap(), &test).unwrap();
    let fixed = [
        "portable",
        "all",
        "both",
        "neither",
        "missing",
        "swapped",
        "portable-missing",
        "missing-transport",
        "missing-ram",
    ];
    let masks = (0..=super::ALL_DEVICES).map(|mask| format!("mask-{mask}"));
    let failures = DLLS.into_iter().flat_map(|device| {
        ["damaged", "empty", "incompatible"].map(|kind| format!("{kind}-{}", device.id()))
    });
    let cases = fixed.into_iter().chain(DLLS.map(Device::id)).map(str::to_owned)
        .chain(masks).chain(failures);
    let mut passed = 0;
    for name in cases {
        let case = name.as_str();
        let dir = root.join("Hardware");
        fs::create_dir(&dir).unwrap();
        if !case.starts_with("portable") {
            fs::write(dir.join("catalog-v1"), "1").unwrap();
            if let Some(id) = case.strip_prefix("damaged-") {
                fs::write(dir.join(format!("{id}.module")), [0xff]).unwrap();
            }
            for device in Device::ALL
                .into_iter()
                .filter(|&device| selected(case, device))
            {
                fs::write(dir.join(format!("{}.module", device.id())), device.id()).unwrap();
            }
        }
        for (i, device) in DLLS.into_iter().enumerate() {
            let needed = selected(case, device)
                || (device == Device::Cooling && selected(case, Device::Pump));
            if (case.starts_with("mask-") && !needed)
                || matches!(case, "missing" | "portable-missing")
                || (device == Device::Cooling && case == "missing-transport")
                || (device == Device::Ram && case == "missing-ram")
                || (case == "pump" && !matches!(device, Device::Pump | Device::Cooling))
                || (case == "cooling" && device != Device::Cooling)
                || (case == "firefly" && device != Device::Firefly)
                || (case == "mouse" && device != Device::Mouse)
                || (case == "headset" && device != Device::Headset)
                || (case == "ram" && device != Device::Ram)
            {
                continue;
            }
            let file = device.binary().0;
            if case.strip_prefix("empty-") == Some(device.id()) {
                fs::write(dir.join(file), []).unwrap();
                continue;
            }
            let input = if case == "swapped" || case.strip_prefix("incompatible-") == Some(device.id()) {
                DLLS[(i + 1) % DLLS.len()].binary().0
            } else {
                file
            };
            fs::copy(source.join(input), dir.join(file)).unwrap();
        }
        let output = Command::new(&test)
            .args([
                "--ignored",
                "--exact",
                "hardware::isolation::astra_selection",
            ])
            .env(PROBE, case)
            .output()
            .unwrap();
        let log = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && log.contains("1 passed"),
            "{case}: {log} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        for entry in fs::read_dir(&dir).unwrap() {
            fs::remove_file(entry.unwrap().path()).unwrap();
        }
        fs::remove_dir(dir).unwrap();
        passed += 1;
    }
    assert_eq!(passed, fixed.len() + 4 * DLLS.len() + (1usize << DLLS.len()));
    fs::remove_file(test).unwrap();
    fs::remove_dir(root).unwrap();
}
