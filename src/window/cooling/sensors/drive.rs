use super::super::{Plan, FIXED_PERCENT, FIXED_RPM};
use super::{query, Controller, HidApi, HidDevice, PumpLighting, Reading, Sample, ACCESS, BUSY, HANDLE};
use crate::Color;
use std::{
    cell::RefCell,
    sync::{mpsc, Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::Diagnostics::ToolHelp::*,
};

const OCCUPIED: &str = "Another app owns cooling. Exit iCUE before starting Redline control.";
const UNHEALTHY: &str = "Cooling stopped. Check pump, coolant and fan readings.";
const STOP_FAILED: &str = "Could not confirm firmware control. Check the controller.";

struct Session {
    controller: Controller,
    notify: mpsc::Sender<Command>,
    task: JoinHandle<Result<(), &'static str>>,
    latest: Arc<Mutex<Option<Reading>>>,
    color: Arc<Mutex<Option<Color>>>,
    plan: Arc<Mutex<Plan>>,
    pump: Arc<Mutex<PumpOutput>>,
}

enum Command { Stop, PumpFrame }

#[derive(Default)]
struct PumpOutput {
    hardware: Option<PumpLighting>,
    frame: Vec<Color>,
    revision: u32,
    result: Option<(u32, Result<(), &'static str>)>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Session>> = const { RefCell::new(None) };
}

pub fn active() -> bool {
    ACTIVE.with(|slot| slot.borrow().is_some())
}

pub fn matches(controller: &Controller) -> bool {
    ACTIVE.with(|slot| {
        slot.borrow()
            .as_ref()
            .is_some_and(|s| s.controller.path == controller.path)
    })
}

pub fn latest() -> Option<Reading> {
    ACTIVE.with(|slot| slot.borrow().as_ref()?.latest.lock().ok()?.take())
}

pub fn pump_hardware() -> Option<PumpLighting> {
    ACTIVE.with(|slot| slot.borrow().as_ref()?.pump.lock().ok()?.hardware)
}

pub fn pump_result(revision: u32) -> Option<Result<(), &'static str>> {
    ACTIVE.with(|slot| {
        let active = slot.borrow();
        let session = active.as_ref()?;
        let result = session.pump.lock().ok()?.result
            .filter(|(applied, _)| *applied == revision).map(|(_, result)| result);
        result.or_else(|| session.task.is_finished().then_some(Err("Cooling control ended before sending the RGB frame.")))
    })
}

pub fn set_pump_frame(frame: Vec<Color>) -> Result<u32, &'static str> {
    if !crate::hardware::Device::Pump.enabled() {
        return Err("The pump lighting module was omitted during setup.");
    }
    ACTIVE.with(|slot| {
        let active = slot.borrow();
        let session = active.as_ref().ok_or("Start Redline cooling control to send pump lighting.")?;
        let mut pump = session.pump.lock().map_err(|_| BUSY)?;
        pump.hardware.ok_or("The pump LED count is not ready.")?.check_frame(&frame)?;
        pump.frame = frame;
        pump.revision = pump.revision.wrapping_add(1);
        pump.result = None;
        session.notify.send(Command::PumpFrame).map_err(|_| BUSY)?;
        Ok(pump.revision)
    })
}

pub fn set_color(color: Option<Color>) {
    ACTIVE.with(|slot| {
        if let Some(session) = slot.borrow().as_ref() {
            if let Ok(mut desired) = session.color.lock() { *desired = color; }
        }
    });
}

pub fn finished() -> bool {
    ACTIVE.with(|slot| slot.borrow().as_ref().is_some_and(|s| s.task.is_finished()))
}

pub fn stop() -> Result<(), &'static str> {
    let Some(session) = ACTIVE.with(|slot| slot.take()) else {
        return Ok(());
    };
    let _ = session.notify.send(Command::Stop);
    session.task.join().unwrap_or(Err(STOP_FAILED))
}

pub fn start(controller: Controller, plan: Plan) -> Result<(), &'static str> {
    if !crate::hardware::Device::Cooling.enabled() {
        return Err("The cooling module was omitted during setup.");
    }
    if active() || !controller.pump {
        return Err("Select one supported liquid cooler.");
    }
    validate_plan(plan)?;
    if icue_running() {
        return Err(OCCUPIED);
    }
    let (notify, commands) = mpsc::channel();
    let latest = Arc::new(Mutex::new(None));
    let sink = latest.clone();
    let color = Arc::new(Mutex::new(super::super::saved_color().map(|color| crate::dim_color(color, crate::lighting_brightness()))));
    let desired_color = color.clone();
    let plan = Arc::new(Mutex::new(plan));
    let desired_plan = plan.clone();
    let pump = Arc::new(Mutex::new(PumpOutput {
        frame: if crate::hardware::Device::Pump.enabled() {
            crate::window::led_pages::load_pump().unwrap_or_default()
        } else {
            Vec::new()
        },
        ..Default::default()
    }));
    let desired_pump = pump.clone();
    let target = controller.clone();
    let task = std::thread::spawn(move || {
        let result = run(target, desired_plan, commands, sink, desired_color, desired_pump);
        crate::settings::log(
            "cooling",
            result.err().unwrap_or("Returned control to firmware."),
        );
        result
    });
    ACTIVE.with(|slot| {
        slot.replace(Some(Session {
            controller,
            notify,
            task,
            latest,
            color,
            plan,
            pump,
        }))
    });
    Ok(())
}

fn validate_plan(plan: Plan) -> Result<(), &'static str> {
    if plan.presets.contains(&FIXED_PERCENT) && plan.fixed_percent < 30 {
        return Err("Use at least 30% for fixed speed, or choose Zero RPM.");
    }
    Ok(())
}

pub fn update_plan(controller: &Controller, plan: Plan) -> Result<(), &'static str> {
    validate_plan(plan)?;
    ACTIVE.with(|slot| {
        let active = slot.borrow();
        let session = active.as_ref().filter(|session| session.controller.path == controller.path).ok_or(BUSY)?;
        *session.plan.lock().map_err(|_| BUSY)? = plan;
        Ok(())
    })
}

fn icue_running() -> bool {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut process = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Process32FirstW(snapshot, &mut process) == 0;
        while !found {
            let name = process
                .szExeFile
                .split(|&unit| unit == 0)
                .next()
                .unwrap_or_default();
            if name.len() == 8 && String::from_utf16_lossy(name).eq_ignore_ascii_case("iCUE.exe") {
                found = true;
            } else if Process32NextW(snapshot, &mut process) == 0 {
                break;
            }
        }
        CloseHandle(snapshot);
        found
    }
}

fn mode(device: &HidDevice) -> Result<u8, &'static str> {
    query(device, &[2, 3, 0], None)?
        .first()
        .copied()
        .ok_or(BUSY)
}

fn run(
    controller: Controller,
    plan: Arc<Mutex<Plan>>,
    commands: mpsc::Receiver<Command>,
    sink: Arc<Mutex<Option<Reading>>>,
    color: Arc<Mutex<Option<Color>>>,
    pump: Arc<Mutex<PumpOutput>>,
) -> Result<(), &'static str> {
    let api = HidApi::new().map_err(|_| BUSY)?;
    let _guard = ACCESS.lock().map_err(|_| BUSY)?;
    let device = api.open_path(&controller.path).map_err(|_| BUSY)?;
    let info = device.get_device_info().map_err(|_| BUSY)?;
    if info.vendor_id() != 0x1b1c
        || !matches!(info.product_id(), 0x0c32 | 0x0c1c)
        || info.interface_number() != 0
        || mode(&device)? != 1
        || icue_running()
    {
        return Err(OCCUPIED);
    }
    if matches!(commands.try_recv(), Ok(Command::Stop) | Err(mpsc::TryRecvError::Disconnected)) {
        return Ok(());
    }
    let mut duty = [60; 6];
    let mut stalled = [0; 6];
    let mut connected = [false; 6];
    let mut last_color = None;
    let result = (|| {
        query(&device, &[1, 3, 0, 2], None)?;
        let pump_hardware = crate::hardware::Device::Pump.enabled()
            .then(|| PumpLighting::read(&device).ok()).flatten();
        pump.lock().map_err(|_| BUSY)?.hardware = pump_hardware;
        let mut sent_revision = None;
        loop {
            if icue_running() || mode(&device)? != 2 {
                return Err(OCCUPIED);
            }
            let sample = controller.sensors(&device)?;
            let current_plan = *plan.lock().map_err(|_| BUSY)?;
            let next = demands(current_plan, sample, duty)?;
            for index in 0..6 {
                if connected[index] && sample[index].is_none() {
                    return Err(UNHEALTHY);
                }
                connected[index] = sample[index].is_some();
                if sample[index] == Some(0) && next[index].is_some_and(|value| value > 0) {
                    stalled[index] += 1;
                    if stalled[index] >= 4 {
                        return Err(UNHEALTHY);
                    }
                } else {
                    stalled[index] = 0;
                }
                duty[index] = next[index].unwrap_or(60);
            }
            if matches!(commands.try_recv(), Ok(Command::Stop) | Err(mpsc::TryRecvError::Disconnected)) {
                return Ok(());
            }
            if icue_running() {
                return Err(OCCUPIED);
            }
            send_fans(&device, next)?;
            *sink.lock().map_err(|_| BUSY)? = Some(Ok(sample));
            let (wanted, has_pump_frame) = (color.lock().ok().and_then(|value| *value),
                pump.lock().is_ok_and(|state| !state.frame.is_empty()));
            if wanted != last_color && !has_pump_frame {
                last_color = wanted;
                if let Some(color) = wanted {
                    if let Err(error) = set_lighting(&device, color) {
                        crate::settings::log("cooler-lighting", error);
                    }
                }
            }
            let next_sample = Instant::now() + Duration::from_secs(2);
            loop {
                let (revision, frame) = {
                    let desired = pump.lock().map_err(|_| BUSY)?;
                    (desired.revision, (sent_revision != Some(desired.revision)).then(|| desired.frame.clone()))
                };
                if let Some(frame) = frame.filter(|frame| !frame.is_empty()) {
                    let outcome = pump_hardware.ok_or("The pump LED count is unavailable.").and_then(|hardware| {
                        hardware.check_frame(&frame)?;
                        if icue_running() || mode(&device)? != 2 {
                            return Err(OCCUPIED);
                        }
                        send_lighting(&device, &rgb_payload(frame.into_iter()))
                    });
                    pump.lock().map_err(|_| BUSY)?.result = Some((revision, outcome));
                    sent_revision = Some(revision);
                }
                let remaining = next_sample.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match commands.recv_timeout(remaining) {
                    Ok(Command::PumpFrame) => {},
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    _ => return Ok(()),
                }
            }
        }
    })();
    // Never change the operating mode after another owner has taken over.
    if !icue_running() {
        query(&device, &[1, 3, 0, 1], None).map_err(|_| STOP_FAILED)?;
        if mode(&device) != Ok(1) {
            return Err(STOP_FAILED);
        }
    }
    result
}

fn led_count(ports: &[u8]) -> Result<usize, &'static str> {
    if ports.is_empty() {
        return Err("Missing cooler LED topology.");
    }
    let count = super::parse_light_ports(ports)?.into_iter().sum();
    if !(1..=256).contains(&count) { return Err("No supported cooler LEDs detected."); }
    Ok(count)
}

fn rgb_payload(mut colors: impl ExactSizeIterator<Item = Color>) -> Vec<u8> {
    let leds = colors.len();
    let mut payload = Vec::with_capacity(6 + leds * 3);
    payload.extend(((leds * 3 + 2) as u16).to_le_bytes());
    payload.extend([0, 0, 0x12, 0]);
    for color in colors.by_ref() { payload.extend(color); }
    payload
}

#[cfg(test)]
#[test]
fn cooler_rgb_payload_uses_verified_connected_led_count() {
    let mut layout = vec![0; 29];
    layout[0] = 7;
    layout[1..5].copy_from_slice(&[2, 0, 33, 0]);
    layout[5..9].copy_from_slice(&[2, 0, 8, 0]);
    layout[9..13].copy_from_slice(&[3, 0, 8, 0]);
    let leds = led_count(&layout).unwrap();
    assert_eq!(leds, 41);
    let packet = rgb_payload(std::iter::repeat_n([255, 128, 0], leds));
    assert_eq!(&packet[..9], &[125, 0, 0, 0, 0x12, 0, 255, 128, 0]);
    assert_eq!(packet.chunks(61).count(), 3);
    layout[3] = 255;
    assert!(led_count(&layout).is_err());
}

// Commander Core color endpoint. It runs on the fan session's existing
// connection and never changes ownership or the configured pump speed.
fn set_lighting(device: &HidDevice, color: Color) -> Result<(), &'static str> {
    let leds = led_count(&super::endpoint(device, 0x20, 0x0f)?)?;
    send_lighting(device, &rgb_payload(std::iter::repeat_n(color, leds)))
}

fn send_lighting(device: &HidDevice, payload: &[u8]) -> Result<(), &'static str> {
    let mut command = Vec::with_capacity(63);
    query(device, &[0x0d, 0, 0x22], None)?;
    let result = (|| {
        for (index, chunk) in payload.chunks(61).enumerate() {
            command.clear();
            command.extend([if index == 0 { 0x06 } else { 0x07 }, 0]);
            command.extend(chunk);
            query(device, &command, None)?;
        }
        Ok(())
    })();
    let close = query(device, &[0x05, 1, 0, 0x22], None).map(|_| ());
    result.and(close)
}

fn demands(plan: Plan, sample: Sample, previous: [u8; 6]) -> Result<[Option<u8>; 6], &'static str> {
    let temp = sample[7]
        .filter(|t| (50..=800).contains(t))
        .ok_or(UNHEALTHY)?;
    if sample[6].unwrap_or(0) < 300 || sample[..6].iter().all(Option::is_none) {
        return Err(UNHEALTHY);
    }
    Ok(std::array::from_fn(|index| {
        let rpm = sample[index]?;
        let preset = plan.presets[index];
        let requested = if preset == FIXED_RPM {
            let error = i32::from(plan.fixed_rpm) - i32::from(rpm);
            (i32::from(previous[index]) + (error / 40).clamp(-8, 8)).clamp(30, 100) as u8
        } else {
            let (points, _) = plan.preview(index);
            let segment = usize::from(temp > u16::from(points[1].0) * 10);
            let (t0, a) = points[segment];
            let (t1, b) = points[segment + 1];
            let span = u16::from(t1 - t0) * 10;
            let delta = temp.saturating_sub(u16::from(t0) * 10).min(span);
            (a + (b - a) * delta / span) as u8
        };
        // Only an explicit Zero RPM preset may stop a cool fan. Ramp all
        // presets to full speed over the last five degrees of the safety band.
        let floor = if preset == 6 && temp <= 300 { 0 } else { 30 };
        let thermal = (temp.saturating_sub(400) * 2).min(100) as u8;
        Some(requested.max(floor).max(thermal))
    }))
}

fn fan_command(duties: [Option<u8>; 6]) -> Vec<u8> {
    let mut command = vec![6, HANDLE, 0, 0, 0, 0, 7, 0, 0];
    for (index, duty) in duties.into_iter().enumerate() {
        if let Some(duty) = duty {
            // Channel zero belongs to the pump and is always omitted.
            command.extend([index as u8 + 1, 0, duty, 0]);
            command[8] += 1;
        }
    }
    command[2] = (command.len() - 6) as u8;
    command
}

fn send_fans(device: &HidDevice, duties: [Option<u8>; 6]) -> Result<(), &'static str> {
    let result = query(device, &[0x0d, HANDLE, 0x18], None)
        .and_then(|_| query(device, &fan_command(duties), None));
    query(device, &[5, 1, HANDLE, 0x18], None)?;
    result.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fan_packet_omits_pump_and_missing_channels() {
        let packet = fan_command([Some(40), None, None, None, None, Some(70)]);
        assert_eq!(
            &packet[2..],
            &[11, 0, 0, 0, 7, 0, 2, 1, 0, 40, 0, 6, 0, 70, 0]
        );
    }

    #[test]
    fn duty_responds_to_coolant_and_sensor_failure() {
        let mut plan = Plan::default();
        plan.presets = [1, FIXED_RPM, FIXED_PERCENT, 6, 3, 2];
        let mut sample = [Some(800); 8];
        sample[7] = Some(300);
        assert_eq!(
            demands(plan, sample, [50; 6]).unwrap(),
            [Some(55), Some(55), Some(40), Some(0), Some(52), Some(72)]
        );
        sample[7] = Some(450);
        assert_eq!(demands(plan, sample, [50; 6]).unwrap(), [Some(100); 6]);
        sample[6] = Some(0);
        assert!(demands(plan, sample, [50; 6]).is_err());
        sample[7] = None;
        assert!(demands(plan, sample, [50; 6]).is_err());
    }
}
