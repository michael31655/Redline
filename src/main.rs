use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::{env, error::Error, io, process::ExitCode, thread, time::Duration};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Color = [u8; 3];
type Profile = [Option<Color>; 7];
const APP_NAME: &str = "Redline";

mod devices;
mod settings;
#[cfg(windows)]
#[cfg_attr(not(test), allow(dead_code))]
mod eq_dsp;
#[cfg(windows)]
mod eq_shared;

#[cfg(windows)]
mod window;

const DEVICES: [(u16, u16, &str); 7] = [
    (0x0b05, 0x19af, "ASUS Aura"),
    (0x1b1c, 0x1b49, "Corsair K70 RGB MK.2"),
    (0x1532, 0x0067, "Razer Naga Trinity"),
    (0x1532, 0x0c04, "Razer Firefly V2"),
    (0x1b1c, 0x0c32, "Corsair Commander ST"),
    (0x1b1c, 0x0a3d, "Corsair Virtuoso SE USB (inventory only)"),
    (
        0x1b1c,
        0x0a3e,
        "Corsair Virtuoso SE receiver (inventory only)",
    ),
];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{APP_NAME}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        #[cfg(windows)]
        Some("--install-headset-eq") if args.len() == 1 => return window::install_headset_eq(),
        #[cfg(windows)]
        Some("--install-headset-boost") if args.len() == 1 => return window::install_headset_boost(),
        #[cfg(windows)]
        Some("--export-audio-component") if args.len() == 2 => {
            return window::export_audio_component(std::path::Path::new(&args[1]));
        }
        #[cfg(windows)]
        Some("--attach-installed-audio") if args.len() == 1 => return window::attach_installed_audio(),
        #[cfg(windows)]
        Some("--detach-installed-audio") if args.len() == 1 => return window::detach_installed_audio(),
        #[cfg(windows)]
        Some("check-receiver") if args.len() == 1 => return window::check_receiver(),
        #[cfg(windows)]
        Some("check-headset-audio") if args.len() == 1 => return window::check_headset_audio(),
        #[cfg(windows)]
        Some("check-ram-driver") if args.len() == 1 => return window::check_ram_driver(),
        Some("list") if args.len() == 1 => {
            let api = HidApi::new()?;
            for info in api.device_list() {
                if let Some((vid, pid, name)) = DEVICES
                    .iter()
                    .find(|&&(vid, pid, _)| (vid, pid) == (info.vendor_id(), info.product_id()))
                {
                    println!(
                        "{name} {vid:04X}:{pid:04X} interface {} usage {:04X}:{:04X}",
                        info.interface_number(),
                        info.usage_page(),
                        info.usage()
                    );
                }
            }
            if let Ok(device) = devices::device(&api, 0x0b05, 0x19af) {
                if let Ok(topology) = aura_topology(&device) {
                    for (index, connected) in topology
                        .connected
                        .into_iter()
                        .enumerate()
                        .take(topology.headers.into())
                    {
                        println!(
                            "ARGB header {}: {}",
                            index + 1,
                            if connected { "Connected" } else { "Unknown" }
                        );
                    }
                }
            }
        }
        Some(command @ ("apply" | "enable-startup")) if (2..=3).contains(&args.len()) => {
            let color = parse_color(&args[1])?;
            let counts = args
                .get(2)
                .map(|value| parse_counts(value))
                .transpose()?
                .unwrap_or([0; 3]);
            if command == "apply" {
                println!(
                    "{}",
                    apply([Some(color); 7], counts).map_err(io::Error::other)?
                );
            } else {
                save_profile([Some(color); 7], counts)?;
                startup(true)?;
            }
        }
        Some("naga-onboard") if args.len() == 1 => devices::probe_naga_onboard()?,
        Some("disable-startup") if args.len() == 1 => startup(false)?,
        Some("check-storage") if args.len() == 1 => {
            println!("Redline can create and replace files in {}", settings::check_storage()?.display());
        }
        Some("--startup") if args.len() == 1 => {
            #[cfg(windows)]
            {
                window::start_at_sign_in();
                return window::run(window::background_enabled());
            }
            #[cfg(not(windows))]
            {
                let (profile, counts) = load_profile()?;
                apply_saved(profile, counts).map_err(io::Error::other)?;
            }
        }
        #[cfg(windows)]
        None => window::run(false)?,
        Some("--help" | "-h") => print_help(),
        _ => return Err("invalid arguments; run redline --help".into()),
    }
    Ok(())
}

fn print_help() {
    println!("redline list");
    println!("redline apply RRGGBB [HEADER1,HEADER2,HEADER3]");
    println!("redline enable-startup RRGGBB [HEADER1,HEADER2,HEADER3]");
    println!("redline disable-startup");
    println!("redline check-storage");
    #[cfg(windows)]
    {
        println!("redline check-receiver");
        println!("redline check-headset-audio");
        println!("redline check-ram-driver");
    }
    println!("Each header takes its LED count (0 to skip, maximum 120).");
}

fn parse_color(text: &str) -> Result<Color> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("expected a six-digit hexadecimal color".into());
    }
    let value = u32::from_str_radix(hex, 16)?.to_be_bytes();
    Ok([value[1], value[2], value[3]])
}

fn parse_counts(text: &str) -> Result<[u8; 3]> {
    let mut parts = text.split(',');
    let mut counts = [0; 3];
    for count in &mut counts {
        *count = parts
            .next()
            .ok_or("expected three header LED counts")?
            .parse()?;
        if *count > 120 {
            return Err("header LED count must be between 0 and 120".into());
        }
    }
    if parts.next().is_some() {
        return Err("expected three header LED counts".into());
    }
    Ok(counts)
}

#[cfg(windows)]
fn startup(enabled: bool) -> Result<()> {
    Ok(settings::set_startup(enabled)?)
}

#[cfg(not(windows))]
fn startup(_: bool) -> Result<()> {
    Err("startup registration requires Windows".into())
}

fn apply(profile: Profile, counts: [u8; 3]) -> std::result::Result<String, String> {
    let brightness = lighting_brightness();
    let scaled = profile.map(|color| color.map(|color| dim_color(color, brightness)));
    let api = HidApi::new().map_err(|error| error.to_string())?;
    let mut messages = Vec::new();
    let mut failed = false;
    for (index, &(vid, pid, name)) in DEVICES[..4].iter().enumerate() {
        let color = profile[index];
        if color.is_none() && (index != 0 || profile[4..].iter().all(Option::is_none)) {
            continue;
        }
        let mut candidates = api.device_list().filter(|entry| {
            entry.vendor_id() == vid && entry.product_id() == pid && lighting_interface(pid, entry)
        });
        let result = match (candidates.next(), candidates.next()) {
            (Some(info), None) => info
                .open_device(&api)
                .map_err(Into::into)
                .and_then(|device| match pid {
                    0x19af => apply_aura(&device, scaled, counts),
                    0x1b49 => {
                        apply_keyboard(&device, color.expect("selected keyboard has a color"))
                    }
                    _ => apply_razer(
                        &device,
                        pid,
                        scaled[index].expect("selected Razer device has a color"),
                    ),
                }),
            (None, _) => Err("lighting interface unavailable".into()),
            _ => Err("multiple lighting interfaces matched".into()),
        };
        match result {
            Ok(()) => messages.push(format!("{name}: sent")),
            Err(error) => {
                failed = true;
                messages.push(format!("{name}: {error}"));
            }
        }
    }
    let summary = messages.join("\n");
    if failed {
        Err(summary)
    } else {
        Ok(summary)
    }
}

fn lighting_interface(pid: u16, info: &DeviceInfo) -> bool {
    let interface = info.interface_number();
    let usage = (info.usage_page(), info.usage());
    match pid {
        0x19af => interface == 2 && usage == (0xff72, 0x00a1),
        0x1b49 => interface == 1 && usage == (0xffc2, 4),
        0x0067 => interface == 0 && usage == (1, 2),
        0x0c04 => interface == 0 && usage == (1, 2),
        _ => false,
    }
}

fn write(device: &HidDevice, packet: &[u8]) -> Result<()> {
    if device.write(packet)? != packet.len() {
        return Err(io::Error::new(io::ErrorKind::WriteZero, "partial HID write").into());
    }
    Ok(())
}

fn apply_aura(device: &HidDevice, profile: Profile, counts: [u8; 3]) -> Result<()> {
    let _reports = lock_aura_reports()?;
    let topology = aura_topology_unlocked(device)?;
    let argb_first = aura_argb_first(device)?;
    for (effect, direct, count, color) in topology.zones(argb_first, profile, counts) {
        let mut mode = [0; 65];
        mode[0] = 0xec;
        mode[1..6].copy_from_slice(&[0x35, effect, 0, 0, 0xff]);
        write(device, &mode)?;
        for offset in (0..count).step_by(20) {
            let length = (count - offset).min(20);
            let commit = if offset + length == count { 0x80 } else { 0 };
            let mut packet = [0; 65];
            packet[..5].copy_from_slice(&[0xec, 0x40, direct | commit, offset, length]);
            for led in packet[5..5 + usize::from(length) * 3].as_chunks_mut::<3>().0 {
                led.copy_from_slice(&color);
            }
            write(device, &packet)?;
        }
    }
    Ok(())
}

fn apply_keyboard(device: &HidDevice, color: Color) -> Result<()> {
    devices::write_keys(device, &[color; devices::KEY_COUNT])
}

fn razer_report(transaction: u8, class: u8, command: u8, args: &[u8]) -> [u8; 91] {
    let mut report = [0; 91];
    report[2] = transaction;
    report[6..9].copy_from_slice(&[args.len() as u8, class, command]);
    report[9..9 + args.len()].copy_from_slice(args);
    report[89] = report[3..89]
        .iter()
        .fold(0, |checksum, byte| checksum ^ byte);
    report
}

static RAZER_REPORT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn razer_exchange(
    device: &HidDevice,
    transaction: u8,
    class: u8,
    command: u8,
    args: &[u8],
) -> Result<[u8; 91]> {
    let _report = lock_razer_reports()?;
    razer_exchange_locked(device, transaction, class, command, args)
}

fn lock_razer_reports() -> Result<std::sync::MutexGuard<'static, ()>> {
    RAZER_REPORT_LOCK.lock().map_err(|_| "Razer report access was interrupted.".into())
}

fn razer_exchange_locked(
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

fn apply_razer(device: &HidDevice, pid: u16, color: Color) -> Result<()> {
    let _reports = lock_razer_reports()?;
    let send = |transaction, command, args: &[u8]| {
        razer_exchange_locked(device, transaction, 0x0f, command, args).map(|_| ())
    };
    if pid == 0x0067 {
        send(0x1f, 2, &[0, 0, 8, 0, 0, 0])?;
        let mut args = [0; 14];
        args[4] = 2;
        for led in args[5..].as_chunks_mut::<3>().0 {
            led.copy_from_slice(&color);
        }
        send(0x1f, 3, &args)
    } else {
        let [r, g, b] = color;
        send(0x3f, 2, &[1, 0, 1, 0, 0, 1, r, g, b])
    }
}

fn profile_path() -> Result<std::path::PathBuf> {
    Ok(settings::directory()?.join("profile.txt"))
}

const BRIGHTNESS_FILE: &str = "lighting-brightness.txt";

fn parse_brightness(text: &str) -> Result<u8> {
    let percent = text.trim().parse::<u8>().ok().filter(|&percent| percent <= 100);
    percent.ok_or_else(|| "Enter brightness from 0 to 100.".into())
}

fn lighting_brightness() -> u8 {
    profile_path().ok()
        .and_then(|path| std::fs::read_to_string(path.with_file_name(BRIGHTNESS_FILE)).ok())
        .and_then(|text| parse_brightness(&text).ok())
        .unwrap_or(100)
}

fn dim_color(color: Color, percent: u8) -> Color {
    color.map(|channel| ((u16::from(channel) * u16::from(percent) + 50) / 100) as u8)
}

#[cfg(test)]
#[test]
fn shared_brightness_preserves_saved_color_at_full_output() {
    assert_eq!(dim_color([255, 31, 1], 100), [255, 31, 1]);
    assert_eq!(dim_color([255, 31, 1], 50), [128, 16, 1]);
    assert_eq!(dim_color([255, 31, 1], 0), [0, 0, 0]);
    assert!(parse_brightness("101").is_err());
}

fn save_profile(profile: Profile, counts: [u8; 3]) -> Result<()> {
    settings::atomic_write(&profile_path()?, encode_lighting(profile, counts).as_bytes())
}

fn encode_lighting(profile: Profile, counts: [u8; 3]) -> String {
    let mut lines = profile.map(format_color).to_vec();
    lines.push(format!("{},{},{}", counts[0], counts[1], counts[2]));
    lines.join("\n")
}

fn load_profile() -> Result<(Profile, [u8; 3])> {
    let text = std::fs::read_to_string(profile_path()?)?;
    decode_lighting(&text)
}

fn decode_lighting(text: &str) -> Result<(Profile, [u8; 3])> {
    let mut lines = text.split('\n');
    let mut profile = [None; 7];
    for slot in &mut profile {
        let hex = lines.next().ok_or("profile is missing a color field")?;
        if !hex.is_empty() {
            *slot = Some(parse_color(hex)?);
        }
    }
    let counts = parse_counts(lines.next().ok_or("profile is missing header counts")?)?;
    Ok((profile, counts))
}

fn format_color(color: Option<Color>) -> String {
    color
        .map(|[r, g, b]| format!("#{r:02X}{g:02X}{b:02X}"))
        .unwrap_or_default()
}

struct AuraTopology {
    headers: u8,
    onboard: u8,
    connected: [bool; 3],
}

impl AuraTopology {
    fn logo_effect(&self, argb_first: bool) -> u8 {
        if argb_first { self.headers } else { 0 }
    }

    fn zones(&self, argb_first: bool, colors: Profile, counts: [u8; 3]) -> Vec<(u8, u8, u8, Color)> {
        let first_header = u8::from(!argb_first && self.onboard != 0);
        let mut zones = Vec::new();
        if let Some(color) = colors[0].filter(|_| self.onboard != 0) {
            zones.push((self.logo_effect(argb_first), 4, self.onboard, color));
        }
        for index in 0..self.headers.min(3) {
            let count = counts[usize::from(index)];
            if let Some(color) = colors[4 + usize::from(index)].filter(|_| count != 0) {
                zones.push((first_header + index, index, count, color));
            }
        }
        zones
    }
}

static AURA_REPORT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn lock_aura_reports() -> Result<std::sync::MutexGuard<'static, ()>> {
    AURA_REPORT_LOCK.lock().map_err(|_| "Aura report access was interrupted.".into())
}

fn aura_topology(device: &HidDevice) -> Result<AuraTopology> {
    let _reports = lock_aura_reports()?;
    aura_topology_unlocked(device)
}

fn aura_reply(device: &HidDevice, command: u8, kind: u8) -> Result<Vec<u8>> {
    let mut request = [0; 65];
    request[..2].copy_from_slice(&[0xec, command]);
    write(device, &request)?;
    let mut response = [0; 65];
    let length = device.read_timeout(&mut response, 350)?;
    let start = usize::from(response[0] == 0xec);
    let payload = &response[start..length.max(start)];
    if payload.first() != Some(&kind) {
        return Err("Aura controller returned an unexpected reply.".into());
    }
    Ok(payload.to_vec())
}

fn aura_argb_first(device: &HidDevice) -> Result<bool> {
    let payload = aura_reply(device, 0x82, 0x02)?;
    if !payload[1..].starts_with(b"AULA") {
        return Err("Aura controller firmware could not be identified.".into());
    }
    Ok(payload[1..].starts_with(b"AULA3-AR32"))
}

fn aura_topology_unlocked(device: &HidDevice) -> Result<AuraTopology> {
    let payload = aura_reply(device, 0xb0, 0x30)?;
    if payload.len() < 63 || payload[5] > 4 {
        return Err("Aura controller did not return a usable topology".into());
    }
    let config = &payload[3..];
    let headers = config[2];
    // Aura reports Gen 2 devices as subchannels. A zero count may also mean
    // Gen 1 hardware or a controller whose discovery data is unavailable.
    let connected = std::array::from_fn(|index| {
        index < usize::from(headers)
            && config[3 + index * 6] != 0
            && config[4 + index * 6] == 2
            && (1..=7).contains(&config[32 + index])
    });
    Ok(AuraTopology {
        headers,
        onboard: config[0x1b].min(120),
        connected,
    })
}

#[cfg(test)]
#[test]
fn aura_zone_selection_keeps_header_one_independent_of_the_logo() {
    let topology = AuraTopology { headers: 3, onboard: 2, connected: [false; 3] };
    let mut colors = [None; 7];
    colors[0] = Some([255, 0, 0]);
    colors[4] = Some([0, 0, 255]);
    assert_eq!(topology.zones(true, colors, [30; 3]), [(3, 4, 2, [255, 0, 0]), (0, 0, 30, [0, 0, 255])]);
    assert_eq!(topology.zones(false, colors, [30; 3]), [(0, 4, 2, [255, 0, 0]), (1, 0, 30, [0, 0, 255])]);
}

#[cfg(test)]
#[test]
#[ignore = "reads the local Aura controller"]
fn read_connected_aura() -> Result<()> {
    let api = HidApi::new()?;
    let device = devices::device(&api, 0x0b05, 0x19af)?;
    let _reports = lock_aura_reports()?;
    let topology = aura_topology_unlocked(&device)?;
    println!("{} headers, {} onboard LEDs, presence {:?}, AR32 mode map {}", topology.headers, topology.onboard, topology.connected, aura_argb_first(&device)?);
    Ok(())
}

#[cfg(not(windows))]
fn apply_saved(profile: Profile, counts: [u8; 3]) -> std::result::Result<String, String> {
    apply_saved_settings(profile, counts, true)
}

#[cfg(windows)]
fn apply_saved_lighting(profile: Profile, counts: [u8; 3]) -> std::result::Result<String, String> {
    apply_saved_settings(profile, counts, false)
}

fn apply_saved_settings(mut profile: Profile, counts: [u8; 3], apply_dpi: bool) -> std::result::Result<String, String> {
    let keyboard_mode = profile_path().ok().and_then(|path| std::fs::read_to_string(path.with_file_name("keyboard-mode.txt")).ok());
    let keyboard = if keyboard_mode.as_deref() == Some("solid") {
        Ok(None)
    } else {
        optional_setting(devices::load_keys(0))
    };
    if matches!(keyboard, Ok(Some(_))) {
        profile[1] = None;
    }
    let lighting = apply(profile, counts);
    let mut failed = lighting.is_err();
    let mut messages = vec![lighting.unwrap_or_else(|message| message)];
    for (name, result) in [
        (
            "K70 per-key profile",
            keyboard.and_then(|keys| {
                let Some(keys) = keys else { return Ok(false) };
                let api = HidApi::new()?;
                devices::write_keys(&devices::device(&api, 0x1b1c, 0x1b49)?, &keys)?;
                Ok(true)
            }),
        ),
        (
            "Naga DPI",
            (if apply_dpi { optional_setting(devices::load_dpi()) } else { Ok(None) }).and_then(|dpi| {
                let Some(dpi) = dpi else { return Ok(false) };
                devices::apply_dpi(dpi)?;
                Ok(true)
            }),
        ),
    ] {
        match result {
            Ok(true) => messages.push(format!("{name}: applied")),
            Ok(false) => {}
            Err(error) => {
                failed = true;
                messages.push(format!("{name}: {error}"));
            }
        }
    }
    let summary = messages
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if failed {
        Err(summary)
    } else {
        Ok(summary)
    }
}

fn optional_setting<T>(setting: Result<T>) -> Result<Option<T>> {
    match setting {
        Ok(value) => Ok(Some(value)),
        Err(error)
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|error| error.kind() == io::ErrorKind::NotFound) =>
        {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}
