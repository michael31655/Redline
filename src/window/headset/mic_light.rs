use super::super::audio::PinnedMic;
#[path = "mic_hold.rs"]
mod mic_hold;
use super::{op, Status, MicSession};
use crate::Result;
use std::sync::mpsc;
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const UPDATE: u32 = WM_APP + 52;

#[derive(Clone, Copy)]
struct Live {
    status: Status,
    muted: Option<bool>,
    logo: [u8; 3],
    hide_led: bool,
}
static LIVE: Mutex<Option<Live>> = Mutex::new(None);

struct Update {
    brightness: Option<u32>,
    sleep: Option<(bool, u32)>,
    reply: mpsc::Sender<std::result::Result<(), String>>,
}
static SETTINGS: Mutex<Option<mpsc::SyncSender<Update>>> = Mutex::new(None);

pub fn configure(brightness: Option<u32>, sleep: Option<(bool, u32)>) -> Result<()> {
    let (reply, result) = mpsc::channel();
    SETTINGS
        .lock()
        .map_err(|_| "Headset session unavailable.")?
        .as_ref()
        .ok_or("The session has ended.")?
        .try_send(Update {
            brightness,
            sleep,
            reply,
        })
        .map_err(|_| "Headset is busy.")?;
    result
        .recv_timeout(Duration::from_secs(8))
        .map_err(|_| "Headset settings unconfirmed.")??;
    Ok(())
}

struct Session {
    stop: Arc<AtomicBool>,
    worker: JoinHandle<std::result::Result<(), String>>,
}
thread_local! {
    static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
}

pub(in crate::window::headset) fn snapshot() -> Option<Status> {
    LIVE.lock().ok()?.map(|live| live.status)
}

pub fn active() -> bool {
    SESSION.with_borrow(Option::is_some)
}

pub fn logo(color: [u8; 3]) {
    if let Some(live) = LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        live.logo = color;
    }
}

pub fn hide_active(hide: bool) {
    if let Some(live) = LIVE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        live.hide_led = hide;
    }
}

pub fn muted() -> Option<bool> {
    LIVE.lock().ok()?.and_then(|s| s.muted)
}

fn notify(owner: usize) {
    unsafe {
        PostMessageW(owner as HWND, UPDATE, 0, 0);
    }
}

pub(in crate::window::headset) fn start(root: HWND, status: Status, logo: [u8; 3], hide_led: bool) -> Result<()> {
    if active() || !status.connected {
        return Err("Connect the headset first.".into());
    }
    let owner = root as usize;
    let stop = Arc::new(AtomicBool::new(false));
    let done = stop.clone();
    LIVE.lock()
        .map_err(|_| "Microphone session unavailable.")?
        .replace(Live {
            status,
            muted: None,
            logo,
            hide_led,
        });
    let (send, updates) = mpsc::sync_channel(1);
    SETTINGS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(send);
    let worker = std::thread::Builder::new()
        .name("redline-mic-led".into())
        .spawn(move || {
            let result = std::panic::catch_unwind(|| run(owner, &done, updates, status.wireless))
                .unwrap_or_else(|_| Err("Microphone worker stopped unexpectedly.".into()))
                .map_err(|e| e.to_string());
            if let Err(error) = &result {
                crate::settings::log("mic-light", error);
            }
            done.store(true, Ordering::Release);
            notify(owner);
            result
        });
    match worker {
        Ok(worker) => {
            SESSION.replace(Some(Session { stop, worker }));
            Ok(())
        }
        Err(error) => {
            SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).take();
            LIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
            Err(error.into())
        }
    }
}

pub fn stop() -> Result<()> {
    let Some(session) = SESSION.take() else {
        return Ok(());
    };
    SETTINGS.lock().unwrap_or_else(|e| e.into_inner()).take();
    session.stop.store(true, Ordering::Release);
    let result = session.worker.join();
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
    result.map_err(|_| "Check the microphone and power-cycle your headset.")??;
    Ok(())
}

pub fn finished() -> bool {
    SESSION.with_borrow(|session| {
        session
            .as_ref()
            .is_some_and(|s| s.stop.load(Ordering::Acquire) || s.worker.is_finished())
    })
}

fn button_target(previous: bool, observed: bool, presses: u8) -> Option<bool> {
    match presses {
        0 => None,
        1 if previous == observed => Some(!observed),
        1 => None,
        _ => (!observed).then_some(true),
    }
}

fn competing_controller(name: &str, model: &crate::hardware::headset::Model) -> bool {
    model.controllers.iter().any(|other| name.eq_ignore_ascii_case(other))
}

pub(in crate::window::headset) fn recover() -> Result<()> {
    if !super::recovery_pending() || snapshot().is_some() {
        return Ok(());
    }
    let wireless = super::wireless()?;
    if !super::recovery_for(wireless) {
        return Ok(());
    }
    let mic = PinnedMic::open(wireless)?;
    recover_with(&mic, wireless)
}

fn require_exclusive_controller() -> Result<()> {
    let model = crate::hardware::headset::model()?;
    let mut busy = false;
    crate::window::background::visit_processes(|pid, name| {
        busy |= competing_controller(name, model)
            || (pid != std::process::id() && name.eq_ignore_ascii_case("Redline.exe"));
    })?;
    if busy {
        return Err("Another controller is running. Mic control paused.".into());
    }
    Ok(())
}

fn recover_with(mic: &PinnedMic, wireless: bool) -> Result<()> {
    require_exclusive_controller()?;
    let muted = mic.muted()?;
    let result = super::recover_interrupted(wireless);
    if muted && !mic.muted().unwrap_or(false) {
        mic.set(true)?;
    }
    if result? {
        crate::settings::log("mic-light", "Recovered firmware control after interrupted session.");
    }
    Ok(())
}

#[test]
fn another_headset_controller_blocks_recovery() {
    let model = crate::hardware::headset::model().unwrap();
    for name in ["iCUE.exe", "Corsair.Service.exe", "OpenLinkHub.exe", "OpenRGB.exe", "SignalRGB.exe"] {
        assert!(competing_controller(name, model));
    }
    assert!(!competing_controller("explorer.exe", model));
}

fn run(owner: usize, stop: &AtomicBool, updates: mpsc::Receiver<Update>, wireless: bool) -> Result<()> {
    let mic = PinnedMic::open(wireless)?;
    if super::recovery_for(wireless) {
        recover_with(&mic, wireless)?;
    } else {
        require_exclusive_controller()?;
    }
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut session = MicSession::prepare(wireless)?;
    if stop.load(Ordering::Acquire) {
        return session.restore();
    }
    let before = mic.muted()?;
    let settled = std::cell::Cell::new(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
        session.take()?;
        if before && !mic.muted()? {
            mic.set(true)?;
        }
        session.initialize()?;
        let mut last = mic.muted()?;
        if before && !last {
            mic.set(true)?;
            last = true;
        }
        let mut first = true;
        let mut check = Instant::now();
        while !stop.load(Ordering::Acquire) {
            if let Ok(update) = updates.try_recv() {
                let applied = session.configure(update.brightness, update.sleep);
                if applied.is_ok() {
                    if let Some(live) = LIVE.lock().map_err(|_| "Session unavailable.")?.as_mut() {
                        if let Some(value) = update.brightness {
                            live.status.brightness = Some(value);
                        }
                        if let Some(value) = update.sleep {
                            live.status.sleep = Some(value);
                        }
                    }
                }
                let _ = update
                    .reply
                    .send(applied.map_err(|error| error.to_string()));
            }
            let Some((presses, battery)) = session.poll(!first)? else {
                break;
            };
            if stop.load(Ordering::Acquire) {
                break;
            }
            if presses != 0 || first || check.elapsed() >= Duration::from_millis(250) {
                settled.set(presses == 0);
                let mut muted = mic.muted()?;
                let target = first_target(first && mic_hold::claim(wireless), last, muted, presses);
                if let Some(target) = target {
                    mic.set(target)?;
                    muted = target;
                    if first && !target && presses == 0 {
                        crate::settings::log("mic-light", "Headset control returned. Cleared Redline's protective mute.");
                    }
                }
                settled.set(true);
                last = muted;
                let display = LIVE
                    .lock()
                    .map_err(|_| "Session unavailable.")?
                    .ok_or("Session ended.")?;
                session.show(muted, display.hide_led, display.logo)?;
                if let Some(live) = LIVE.lock().map_err(|_| "Session unavailable.")?.as_mut() {
                    live.status.battery = Some(battery);
                    if live.muted.replace(muted) != Some(muted) {
                        notify(owner);
                    }
                }
                first = false;
                check = Instant::now();
            }
        }
        Ok(())
    }))
    .unwrap_or_else(|_| Err("Microphone worker stopped unexpectedly.".into()));
    let muted = mic.muted().unwrap_or(true);
    let known = settled.get() && !result.as_ref().is_err_and(|e| e.to_string().contains(op::MUTE_UNCERTAIN));
    let (result, held) = finish_session(muted, known, result, |mute| mic.set(mute), || session.restore(), |cause| {
        crate::settings::log("mic-light", cause);
    });
    if held && mic_hold::begin(wireless) {
        return Err("Headset control lost. Mic muted until the headset reconnects.".into());
    }
    result
}

fn first_target(held: bool, previous: bool, observed: bool, presses: u8) -> Option<bool> {
    match (held, presses) {
        (true, 0) => (previous && observed).then_some(false),
        (true, _) => (!observed).then_some(true),
        _ => button_target(previous, observed, presses),
    }
}

#[test]
fn only_an_untouched_protective_mute_clears_on_reconnect() {
    assert_eq!(first_target(true, true, true, 0), Some(false));
    assert_eq!(first_target(false, true, true, 0), None);
    for observed in [false, true] {
        for presses in 1..=2 {
            assert_ne!(first_target(true, true, observed, presses), Some(false));
        }
        assert_eq!(first_target(true, false, observed, 0), None);
        assert_eq!(first_target(false, true, observed, 1), button_target(true, observed, 1));
    }
}

fn finish_session(
    muted: bool,
    known: bool,
    result: Result<()>,
    mut set_mute: impl FnMut(bool) -> Result<()>,
    restore: impl FnOnce() -> Result<()>,
    mut note: impl FnMut(&str),
) -> (Result<()>, bool) {
    if result.is_err() {
        let _ = set_mute(true);
    }
    let restored = restore();
    let failed = result.is_err() || restored.is_err();
    let mute = if muted || failed { set_mute(true) } else { Ok(()) };
    let protective = failed && known && !muted && mute.is_ok();
    let held = protective && (restored.is_err() || set_mute(false).is_err());
    if mute.is_err() || restored.is_err() {
        for (step, outcome) in [("Session", &result), ("Firmware return", &restored), ("Windows mute", &mute)] {
            if let Err(error) = outcome {
                note(&format!("{step} failed. {error}"));
            }
        }
    }
    let outcome = if mute.is_err() {
        Err("Microphone mute unconfirmed. Check Windows input and power-cycle the headset.".into())
    } else if restored.is_err() {
        Err("Firmware return unconfirmed. Power-cycle the headset and check mute.".into())
    } else {
        result
    };
    (outcome, held)
}

#[test]
fn clean_switch_preserves_mute_and_failures_still_request_mute() {
    for muted in [false, true] {
        for failed in [false, true] {
            for lost in [false, true] {
              for known in [false, true] {
                let mut state = muted;
                let mut protected = false;
                let mut restores = 0;
                let mut causes = Vec::new();
                let work = if failed { Err("lost link".into()) } else { Ok(()) };
                let (result, held) = finish_session(muted, known, work, |mute| {
                    state = mute;
                    protected |= mute;
                    Ok(())
                }, || {
                    restores += 1;
                    if lost { Err("handback".into()) } else { Ok(()) }
                }, |cause| causes.push(cause.to_owned()));
                let mut expected = Vec::new();
                if lost {
                    if failed { expected.push("Session failed. lost link"); }
                    expected.push("Firmware return failed. handback");
                }
                assert_eq!(causes, expected);
                assert_eq!(restores, 1);
                assert_eq!(result.is_err(), failed || lost);
                assert_eq!(protected, muted || failed || lost);
                assert_eq!(held, !muted && known && lost);
                assert_eq!(state, muted || lost || failed && !known);
              }
            }
        }
    }
}

#[test]
fn physical_mute_tracks_an_active_or_muted_session_without_double_toggling() {
    for initial in [false, true] {
        assert_eq!(button_target(initial, initial, 0), None);
        assert_eq!(button_target(initial, initial, 1), Some(!initial));
        assert_eq!(button_target(initial, !initial, 1), None);
        assert_eq!(button_target(!initial, !initial, 1), Some(initial));
        assert_ne!(button_target(initial, initial, 2), Some(false));
    }
    assert_eq!(button_target(false, false, 2), Some(true));
}

#[cfg(test)]
#[test]
#[ignore = "live headset ownership test, requires owner consent and an isolated test executable"]
fn interrupted_wireless_session_returns_to_firmware() -> Result<()> {
    use std::{env, process::Command};
    const CHILD: &str = "REDLINE_MIC_TEST_CHILD";
    let exe = env::current_exe()?;
    let root = exe.parent().ok_or("Missing test folder")?;
    let isolated = root.join("isolated");
    if env::var("REDLINE_LIVE_MIC_TEST").as_deref() != Ok("recovery")
        || env::var_os("LOCALAPPDATA").as_deref() != Some(isolated.as_os_str())
        || !isolated.join("Redline/.local-storage").is_file()
        || !root.join("Hardware/RedlineHeadset.dll").is_file()
        || super::recovery_pending()
    {
        return Err("Run only from a fresh, explicitly armed mic recovery fixture.".into());
    }
    let model = crate::hardware::headset::model()?;
    let mut busy = false;
    crate::window::background::visit_processes(|_, name| {
        busy |= competing_controller(name, model) || name.eq_ignore_ascii_case("Redline.exe")
    })?;
    if busy { return Err("Close Redline and other controllers before the live test.".into()); }
    let mic = PinnedMic::open(true)?;
    let before = mic.muted()?;
    if env::var_os(CHILD).is_some() {
        let session = MicSession::prepare(true)?;
        session.take()?;
        session.initialize()?;
        if !super::recovery_pending() || mic.muted()? != before {
            return Err("Interrupted-session preconditions failed.".into());
        }
        std::process::exit(0);
    }
    let status = Command::new(exe)
        .args(["--ignored", "--exact",
            "window::headset::device::mic_light::interrupted_wireless_session_returns_to_firmware",
            "--nocapture"])
        .env(CHILD, "1")
        .status()?;
    let interrupted = super::recovery_pending();
    let result = recover();
    if before && !mic.muted().unwrap_or(false) { mic.set(true)?; }
    result?;
    if !status.success() || !interrupted || super::recovery_pending() {
        return Err("Missing or uncleared ownership receipt.".into());
    }
    MicSession::prepare(true)?.restore()?;
    assert_eq!(mic.muted()?, before);
    println!("Verified initial firmware mode, takeover, abrupt child exit, recovery, firmware readback and unchanged Windows mute.");
    Ok(())
}
