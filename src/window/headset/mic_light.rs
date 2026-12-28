//! Opt-in Virtuoso SE wireless mic light. One session per connection. See Audit 15.
//! The worker holds a single module session. The DLL owns both HID collections.
use super::super::audio::WirelessMic;
use super::{Status, WirelessSession};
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
}
static LIVE: Mutex<Option<Live>> = Mutex::new(None);

struct Update {
    brightness: Option<u32>,
    sleep: Option<(bool, u32)>,
    reply: mpsc::Sender<std::result::Result<(), String>>,
}
static SETTINGS: Mutex<Option<mpsc::SyncSender<Update>>> = Mutex::new(None);

// Called from the settings worker only. Never borrow another HID handle
// that could consume a physical button event during a property exchange.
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

pub fn muted() -> Option<bool> {
    LIVE.lock().ok()?.and_then(|s| s.muted)
}

fn notify(owner: usize) {
    unsafe {
        PostMessageW(owner as HWND, UPDATE, 0, 0);
    }
}

pub(in crate::window::headset) fn start(root: HWND, status: Status, logo: [u8; 3]) -> Result<()> {
    if active() || !status.wireless || !status.connected {
        return Err("Connect the wireless Virtuoso SE first.".into());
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
        });
    let (send, updates) = mpsc::sync_channel(1);
    SETTINGS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(send);
    let worker = std::thread::Builder::new()
        .name("redline-mic-led".into())
        .spawn(move || {
            let result = std::panic::catch_unwind(|| run(owner, &done, updates))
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

// Apply each physical press once. An endpoint may already reflect
// the press by the time the receiver report arrives. A simultaneous mute
// always wins. Only a single, fresh button press can request an unmute.
fn button_target(previous: bool, observed: bool, presses: u8) -> Option<bool> {
    match presses {
        0 => None,
        1 if previous == observed => Some(!observed),
        1 => None,
        _ => (!observed).then_some(true),
    }
}

fn competing_controller(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(),
        "icue.exe" | "corsair.service.exe" | "corsairdevicecontrolservice.exe"
        | "openlinkhub.exe" | "openrgb.exe" | "signalrgb.exe" | "virtuosocontrol.exe"
        | "headsetcontrol.exe")
}

// Recovery only hands control back. Starting a new session separately requires opt-in.
// Keep capture pinned to the same wireless endpoint and never request unmute.
pub(in crate::window::headset) fn recover() -> Result<()> {
    if !super::recovery_pending() || snapshot().is_some() {
        return Ok(());
    }
    let mic = WirelessMic::open()?;
    recover_with(&mic)
}

fn require_exclusive_controller() -> Result<()> {
    let mut busy = false;
    crate::window::background::visit_processes(|pid, name| {
        busy |= competing_controller(name)
            || (pid != std::process::id() && name.eq_ignore_ascii_case("Redline.exe"));
    })?;
    if busy {
        return Err("Another controller is running. Wireless mic control paused.".into());
    }
    Ok(())
}

fn recover_with(mic: &WirelessMic) -> Result<()> {
    require_exclusive_controller()?;
    let muted = mic.muted()?;
    let result = super::recover_interrupted();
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
    for name in ["iCUE.exe", "Corsair.Service.exe", "OpenLinkHub.exe", "OpenRGB.exe", "SignalRGB.exe"] {
        assert!(competing_controller(name));
    }
    assert!(!competing_controller("explorer.exe"));
}

fn run(owner: usize, stop: &AtomicBool, updates: mpsc::Receiver<Update>) -> Result<()> {
    let mic = WirelessMic::open()?;
    if super::recovery_pending() {
        recover_with(&mic)?;
    } else {
        require_exclusive_controller()?;
    }
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut session = WirelessSession::prepare()?;
    if stop.load(Ordering::Acquire) {
        return session.restore();
    }
    // Taking LED ownership is not a request to change Windows capture.
    // Preserve a pre-existing mute without ever issuing an automatic unmute.
    let before = mic.muted()?;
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
            let (presses, battery) = session.poll(!first)?;
            if stop.load(Ordering::Acquire) {
                break;
            }
            if presses != 0 || first || check.elapsed() >= Duration::from_millis(250) {
                let mut muted = mic.muted()?;
                if let Some(target) = button_target(last, muted, presses) {
                    mic.set(target)?;
                    muted = target;
                }
                last = muted;
                let color = LIVE
                    .lock()
                    .map_err(|_| "Session unavailable.")?
                    .ok_or("Session ended.")?
                    .logo;
                session.show(muted, color)?;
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
    if result.is_err() {
        // Firmware recovery can take several USB timeouts. Request mute first
        // and confirm it again after handback even if this first attempt fails.
        let _ = mic.set(true);
    }
    let restored = session.restore();
    if (muted || result.is_err() || restored.is_err()) && mic.set(true).is_err() {
        return Err(
            "Microphone mute unconfirmed. Check Windows input and power-cycle the headset.".into(),
        );
    }
    restored.map_err(|_| "Firmware return unconfirmed. Power-cycle the headset and check mute.")?;
    result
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

// Explicit live acceptance only. Run the isolated test copy beside a single
// matching beta headset DLL with its own empty LOCALAPPDATA. The child exits
// after confirmed takeover, skipping normal Drop to reproduce a killed app.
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
    let mut busy = false;
    crate::window::background::visit_processes(|_, name| {
        busy |= competing_controller(name) || name.eq_ignore_ascii_case("Redline.exe")
    })?;
    if busy { return Err("Close Redline and other controllers before the live test.".into()); }
    let mic = WirelessMic::open()?;
    let before = mic.muted()?;
    if env::var_os(CHILD).is_some() {
        let session = WirelessSession::prepare()?;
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
    // PREPARE requires mode 1. Dropping here does no mode writes.
    WirelessSession::prepare()?.restore()?;
    assert_eq!(mic.muted()?, before);
    println!("Verified initial firmware mode, takeover, abrupt child exit, recovery, firmware readback and unchanged Windows mute.");
    Ok(())
}
