//! Optional, session-only Virtuoso SE wireless mic light. See Audit 15.
//! The worker holds a single module session. The DLL owns the HID handle.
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

fn run(owner: usize, stop: &AtomicBool, updates: mpsc::Receiver<Update>) -> Result<()> {
    let mic = WirelessMic::open()?;
    let mut session = WirelessSession::prepare()?;
    if stop.load(Ordering::Acquire) {
        return session.restore();
    }
    // Confirm Windows mute on the exact wireless endpoint on both sides of
    // the firmware handover. Permit the light only after both confirmations.
    mic.set(true)?;
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
        session.take()?;
        mic.set(true)?;
        session.initialize()?;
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
                // Ambiguous bursts must never cause an accidental unmute.
                if presses > 0 {
                    muted = presses > 1 || !muted;
                    mic.set(muted)?;
                }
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
