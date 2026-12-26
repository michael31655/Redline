// Fan/pump control session, ported from `sensors/drive.rs`. The exe's
// thread-local slot becomes a static (CONTRACT §6: single threaded entry per
// DLL). Host-side dependencies were removed: settings logging is the host's
// job (stop returns the outcome), device-enable checks and saved-state loads
// happen before the module is called (start receives the initial frame/color).
use crate::plan::{demands, validate_plan, Plan, UNHEALTHY};
use crate::wire::{self, Controller, PumpLighting, Reading, ACCESS, BUSY};
use hidapi::HidApi;
use std::{
    ffi::CString,
    sync::{atomic::{AtomicBool, AtomicU32, Ordering}, mpsc, Arc, Mutex},
    thread::JoinHandle,
    time::{Duration, Instant},
};

const OCCUPIED: &str = "Another app owns cooling. Exit iCUE before starting Redline control.";
const STOP_FAILED: &str = "Could not confirm firmware control. Check the controller.";

struct Session {
    controller: Controller,
    notify: mpsc::SyncSender<()>,
    stop: Arc<AtomicBool>,
    pump_rgb_enabled: bool,
    task: JoinHandle<Result<(), &'static str>>,
    latest: Arc<Mutex<Option<Reading>>>,
    color: Arc<Mutex<Option<[u8; 3]>>>,
    plan: Arc<Mutex<Plan>>,
    pump: Arc<Mutex<PumpOutput>>,
}


#[derive(Default)]
struct PumpOutput {
    hardware: Option<PumpLighting>,
    frame: Vec<[u8; 3]>,
    revision: u32,
    result: Option<Result<(), &'static str>>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static NEXT_FRAME: AtomicU32 = AtomicU32::new(1);

fn slot() -> Result<std::sync::MutexGuard<'static, Option<Session>>, &'static str> {
    SESSION.lock().map_err(|_| BUSY)
}

pub fn active() -> bool {
    slot().is_ok_and(|session| session.is_some())
}

/// Whether the live session's controller is a pump cooler (8 channels: 6 fans
/// plus pump and coolant) or a fan-only hub (6 channels). Read by the UI
/// timer feed so the module page draws the right card count.
pub fn pump() -> bool {
    slot().is_ok_and(|session| session.as_ref().is_some_and(|s| s.controller.pump))
}

pub fn matches(path: &CString) -> bool {
    slot().is_ok_and(|session| {
        session
            .as_ref()
            .is_some_and(|s| s.controller.path == *path)
    })
}

pub fn latest() -> Option<Reading> {
    slot()
        .ok()?
        .as_ref()?
        .latest
        .lock()
        .ok()?
        .take()
}

pub fn pump_hardware() -> Option<PumpLighting> {
    slot().ok()?.as_ref()?.pump.lock().ok()?.hardware
}

pub fn pump_result(revision: u32) -> Option<Result<(), &'static str>> {
    let sessions = slot().ok()?;
    let session = sessions.as_ref()?;
    let pump = session.pump.lock().ok()?;
    if pump.revision != revision {
        return Some(Err("A newer pump lighting frame replaced this request."));
    }
    let result = pump.result;
    result.or_else(|| {
        session
            .task
            .is_finished()
            .then_some(Err("Cooling control ended before sending the RGB frame."))
    })
}

pub fn set_pump_frame(frame: Vec<[u8; 3]>) -> Result<u32, &'static str> {
    let sessions = slot()?;
    let session = sessions
        .as_ref()
        .ok_or("Start Redline cooling control to send pump lighting.")?;
    if session.stop.load(Ordering::Acquire) {
        return Err("The controller is returning to firmware.");
    }
    if !session.pump_rgb_enabled {
        return Err("AIO RGB was unavailable when this cooling session started.");
    }
    let mut pump = session.pump.lock().map_err(|_| BUSY)?;
    pump.hardware
        .ok_or("The pump LED count is not ready.")?
        .check_frame(&frame)?;
    pump.frame = frame;
    pump.revision = NEXT_FRAME.fetch_add(1, Ordering::Relaxed);
    pump.result = None;
    if matches!(session.notify.try_send(()), Err(mpsc::TrySendError::Disconnected(()))) {
        return Err(BUSY);
    }
    Ok(pump.revision)
}

pub fn set_color(color: Option<[u8; 3]>) {
    if let Ok(sessions) = slot() {
        if let Some(session) = sessions.as_ref() {
            if let Ok(mut desired) = session.color.lock() {
                *desired = color;
            }
        }
    }
}

pub fn finished() -> bool {
    slot().is_ok_and(|session| session.as_ref().is_some_and(|s| s.task.is_finished()))
}

// Signal only. The host must still join through op 5 before unloading.
pub fn request_stop() -> Result<(), &'static str> {
    if let Some(session) = slot()?.as_ref() {
        session.stop.store(true, Ordering::Release);
        let _ = session.notify.try_send(());
    }
    Ok(())
}

pub fn stop() -> Result<(), &'static str> {
    // Keep the slot locked through the join so another caller cannot start
    // a new session before this worker has released the device.
    let mut sessions = SESSION.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(session) = sessions.take() else {
        return Ok(());
    };
    session.stop.store(true, Ordering::Release);
    let _ = session.notify.try_send(());
    session.task.join().unwrap_or(Err(STOP_FAILED))
}

pub fn start(
    controller: Controller,
    plan: Plan,
    pump_enabled: bool,
    initial_frame: Vec<[u8; 3]>,
    initial_color: Option<[u8; 3]>,
) -> Result<(), &'static str> {
    let mut sessions = slot()?;
    if sessions.is_some() || !controller.pump {
        return Err("Select one supported liquid cooler.");
    }
    validate_plan(plan)?;
    if wire::icue_running() {
        return Err(OCCUPIED);
    }
    let (notify, commands) = mpsc::sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    let cancellation = stop.clone();
    let latest = Arc::new(Mutex::new(None));
    let sink = latest.clone();
    let color = Arc::new(Mutex::new(initial_color.filter(|_| pump_enabled)));
    let desired_color = color.clone();
    let plan = Arc::new(Mutex::new(plan));
    let desired_plan = plan.clone();
    let pump = Arc::new(Mutex::new(PumpOutput {
        frame: if pump_enabled { initial_frame } else { Vec::new() },
        ..Default::default()
    }));
    let desired_pump = pump.clone();
    let target = controller.clone();
    let task = std::thread::Builder::new().name("redline-commander".into())
        .spawn(move || {
            run(target, desired_plan, commands, &cancellation, sink, desired_color, desired_pump, pump_enabled)
        }).map_err(|_| "Could not start the Commander worker.")?;
    *sessions = Some(Session {
        controller,
        notify,
        stop,
        pump_rgb_enabled: pump_enabled,
        task,
        latest,
        color,
        plan,
        pump,
    });
    Ok(())
}

pub fn update_plan(path: &CString, plan: Plan) -> Result<(), &'static str> {
    validate_plan(plan)?;
    let sessions = slot()?;
    let session = sessions
        .as_ref()
        .filter(|session| session.controller.path == *path)
        .ok_or(BUSY)?;
    if session.stop.load(Ordering::Acquire) || session.task.is_finished() {
        return Err("Cooling control is stopping.");
    }
    *session.plan.lock().map_err(|_| BUSY)? = plan;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn run(
    controller: Controller,
    plan: Arc<Mutex<Plan>>,
    commands: mpsc::Receiver<()>,
    stop: &AtomicBool,
    sink: Arc<Mutex<Option<Reading>>>,
    color: Arc<Mutex<Option<[u8; 3]>>>,
    pump: Arc<Mutex<PumpOutput>>,
    pump_enabled: bool,
) -> Result<(), &'static str> {
    let api = HidApi::new().map_err(|_| BUSY)?;
    let _guard = ACCESS.lock().map_err(|_| BUSY)?;
    let device = controller.open(&api)?;
    if wire::icue_running() || wire::mode(&device)? != 1 {

        return Err(OCCUPIED);
    }
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut duty = [60; 6];
    let mut stalled = [0; 6];
    let mut connected = [false; 6];
    let mut last_color = None;
    // Run cleanup even if the worker unwinds after requesting software control.
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wire::query(&device, &[1, 3, 0, 2], None)?;
        let pump_hardware = PumpLighting::read(&device).ok();

        pump.lock().map_err(|_| BUSY)?.hardware = pump_hardware;
        let mut sent_revision = None;
        loop {
            if wire::icue_running() || wire::mode(&device)? != 2 {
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
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            if wire::icue_running() {
                return Err(OCCUPIED);
            }
            wire::send_fans(&device, next)?;
            *sink.lock().map_err(|_| BUSY)? = Some(Ok(sample));
            let (wanted, has_pump_frame) = (color.lock().ok().and_then(|value| *value),
                pump.lock().is_ok_and(|state| !state.frame.is_empty()));
            if wanted != last_color && !has_pump_frame {
                last_color = wanted;
                if let Some(color) = wanted.filter(|_| pump_enabled && !stop.load(Ordering::Acquire)) {
                    // The host owns user-facing logging; a failed ambient
                    // write must not end the fan session.
                    let _ = wire::set_lighting(&device, color);
                }
            }
            let next_sample = Instant::now() + Duration::from_secs(2);
            loop {
                if stop.load(Ordering::Acquire) {
                    return Ok(());
                }
                let (revision, frame) = {
                    let desired = pump.lock().map_err(|_| BUSY)?;
                    (desired.revision, (sent_revision != Some(desired.revision)).then(|| desired.frame.clone()))
                };
                if let Some(frame) = frame.filter(|frame| !frame.is_empty()) {
                    let outcome = pump_hardware.ok_or("The pump LED count is unavailable.").and_then(|hardware| {
                        hardware.check_frame(&frame)?;
                        if wire::icue_running() || wire::mode(&device)? != 2 {
                            return Err(OCCUPIED);
                        }
                        wire::send_lighting(&device, &wire::rgb_payload(frame.into_iter()))
                    });
                    let mut state = pump.lock().map_err(|_| BUSY)?;
                    if state.revision == revision {
                        state.result = Some(outcome);
                    }
                    sent_revision = Some(revision);
                }
                let remaining = next_sample.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match commands.recv_timeout(remaining) {
                    Ok(()) => {},
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    _ => return Ok(()),
                }
            }
        }
    }));
    // Never change the operating mode after another owner has taken over.
    if wire::icue_running() {
        return Err(OCCUPIED);
    }
    wire::query(&device, &[1, 3, 0, 1], None).map_err(|_| STOP_FAILED)?;
    if wire::mode(&device) != Ok(1) {
        return Err(STOP_FAILED);
    }
    result.unwrap_or(Err("Commander control ended unexpectedly."))
}