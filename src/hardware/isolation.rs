//! Opt-in offline check for a freshly built, trusted Astra release. Each
//! fixture needs its own process because selection is cached for app life.
use super::Device;
use std::{env, fs, path::Path, process::Command};

const PROBE: &str = "REDLINE_TEST_MODULE_FIXTURE";
const DEVICES: [(Device, &str, &[u8; 8]); 2] = [
    (Device::Mouse, "RedlineNaga.dll", b"RLNAGA01"),
    (Device::Headset, "RedlineHeadset.dll", b"RLINEHS1"),
];

#[test]
#[ignore = "requires freshly built Astra DLLs, calls offline identity only"]
fn astra_selection() {
    if let Ok(case) = env::var(PROBE) {
        for (device, _, magic) in DEVICES {
            let omitted = case == "neither"
                || (case == "mouse" && device != Device::Mouse)
                || (case == "headset" && device != Device::Headset);
            assert_eq!(device.enabled(), !omitted);
            let result = device.module();
            if omitted || case == "missing" {
                assert!(result.is_err(), "{case}: {device:?} unexpectedly available");
                continue;
            }
            let module = result.unwrap();
            let mut identity = [0; 8];
            assert_eq!(module.call(0, &[], &mut identity).unwrap(), 8);
            assert_eq!(&identity == magic, case != "swapped");
            assert!(module.call(0, &[], &mut [0; 7]).is_err());
            assert!(module.call(u32::MAX, &[], &mut []).is_err());
        }
        if matches!(case.as_str(), "missing" | "swapped" | "headset" | "neither") {
            assert!(crate::devices::naga_raw_id().is_err());
        } else {
            assert_eq!(crate::devices::naga_raw_id().unwrap(), "VID_1532&PID_0067");
        }
        return;
    }

    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
    let source = target.join("astra/release/Hardware");
    let root = target
        .join("validation/astra")
        .join(format!("module-check-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let test = root.join("module-check.exe");
    fs::copy(env::current_exe().unwrap(), &test).unwrap();
    for case in [
        "portable", "both", "mouse", "headset", "neither", "missing", "swapped",
    ] {
        let dir = root.join("Hardware");
        fs::create_dir(&dir).unwrap();
        if case != "portable" {
            fs::write(dir.join("catalog-v1"), "1").unwrap();
        }
        for (i, (device, file, _)) in DEVICES.iter().enumerate() {
            if case == device.id() || matches!(case, "both" | "missing" | "swapped") {
                fs::write(dir.join(format!("{}.module", device.id())), device.id()).unwrap();
            }
            // Leave DLLs present even for deselected devices to check marker precedence.
            if case != "missing" {
                let input = if case == "swapped" {
                    DEVICES[1 - i].1
                } else {
                    *file
                };
                fs::copy(source.join(input), dir.join(file)).unwrap();
            }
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
    }
    fs::remove_file(test).unwrap();
    fs::remove_dir(root).unwrap();
}
