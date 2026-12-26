//! Optional, session-only Virtuoso SE wireless mic light. See Audit 15.
//! The worker is the only reader of its HID handle, including during replies.
use super::super::audio::WirelessMic;
use super::{
    valid_battery, Battery, Device, Status, BATTERY, CHARGE, CORSAIR, DEVICE_PRODUCT,
    DEVICE_VENDOR, HEADSET, MODE, RECEIVER, VIRTUOSO,
};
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

#[derive(Default, Clone, Copy)]
pub(super) struct Button {
    held: bool,
    pending: u8,
}

impl Button {
    fn report(&mut self, bytes: &[u8]) {
        match bytes {
            [3, 1, 2, 1, ..] if !self.held => {
                self.held = true;
                self.pending = self.pending.saturating_add(1);
            }
            [3, 1, 2, 0, ..] => self.held = false,
            _ => {}
        }
    }
}

impl Device {
    pub(super) fn record_button(&self, bytes: &[u8]) {
        let mut state = self.button.get();
        state.report(bytes);
        self.button.set(state);
    }

    fn presses(&self) -> u8 {
        let mut state = self.button.get();
        let count = std::mem::take(&mut state.pending);
        self.button.set(state);
        count
    }

    fn send_led(&self, frame: &[u8; 64]) -> Result<()> {
        if self.hid.write(frame)? != frame.len() {
            return Err("Incomplete headset LED report.".into());
        }
        // Do not discard physical presses while a buffer command is pending.
        let deadline = Instant::now() + Duration::from_millis(150);
        let mut reply = [0; 128];
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            let count = self
                .hid
                .read_timeout(&mut reply, left.as_millis().max(1) as i32)?;
            self.record_button(&reply[..count]);
            if count >= 4 && reply[..3] == [1, 1, frame[2]] {
                if reply[3] != 0 {
                    return Err(
                        format!("Headset rejected the LED command ({:#04x}).", reply[3]).into(),
                    );
                }
                return Ok(());
            }
        }
        Err("No confirmation from the headset LED endpoint.".into())
    }
}

fn command(bytes: &[u8]) -> [u8; 64] {
    let mut report = [0; 64];
    report[..2].copy_from_slice(&[2, HEADSET]);
    report[2..2 + bytes.len()].copy_from_slice(bytes);
    report
}

fn lighting(muted: bool, battery: Battery, logo: [u8; 3]) -> [u8; 64] {
    let mut frame = command(&[6, 0, 9, 0, 0, 0]);
    let indicator = if battery.charging {
        [0, 90, 0]
    } else if battery.percent <= 15 {
        [120, 0, 0]
    } else {
        [0; 3]
    };
    for i in 0..3 {
        frame[8 + i * 3] = logo[i];
        frame[9 + i * 3] = indicator[i];
    }
    frame[10] = if muted { 255 } else { 0 };
    frame
}

struct Firmware<'a>(&'a Device, bool);

impl Firmware<'_> {
    fn restore(&mut self) -> Result<()> {
        self.0.write_verified(MODE, 1)?;
        self.1 = false;
        Ok(())
    }
}

impl Drop for Firmware<'_> {
    fn drop(&mut self) {
        if self.1 {
            if let Err(error) = self.restore() {
                crate::settings::log(
                    "mic-light",
                    &format!("Firmware return unconfirmed. {error}"),
                );
            }
        }
    }
}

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
    let device = Device::open()?;
    if !device.wireless()
        || device.get(RECEIVER, DEVICE_VENDOR)? != u32::from(CORSAIR)
        || device.get(RECEIVER, DEVICE_PRODUCT)? != u32::from(VIRTUOSO[1])
        || device.get_headset(DEVICE_VENDOR)? != u32::from(CORSAIR)
        || device.get_headset(MODE)? != 1
    {
        return Err("A single wireless headset in firmware mode is required.".into());
    }
    if stop.load(Ordering::Acquire) {
        return Ok(());
    }
    // Never expose a mic which firmware had muted before handover.
    mic.set(true)?;
    device.button.set(Button::default());
    let mut guard = Firmware(&device, true);
    let result = (|| -> Result<()> {
        device.write_verified(MODE, 2)?;
        mic.set(true)?;
        device.send_led(&command(&[5, 0]))?;
        device.send_led(&command(&[0x0d, 0, 1]))?;
        let mut battery = device.battery();
        // Ignore stale packets from before we have taken ownership.
        device.presses();
        let mut previous = None;
        let mut check = Instant::now();
        let mut refresh = check;
        let mut input = [0; 128];
        while !stop.load(Ordering::Acquire) {
            if let Ok(update) = updates.try_recv() {
                let applied = device.apply_in_mode(update.brightness, update.sleep, 2);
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
            if refresh.elapsed() >= Duration::from_secs(5) {
                if device.get_headset(MODE)? != 2 {
                    return Err("Headset changed modes.".into());
                }
                battery.percent = valid_battery(device.get_headset(BATTERY)?)
                    .ok_or("Invalid wireless battery reading.")?;
                battery.charging = device.get_headset(CHARGE)? == 1;
                refresh = Instant::now();
            }
            let presses = device.presses();
            if presses != 0 || previous.is_none() || check.elapsed() >= Duration::from_millis(250) {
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
                let frame = lighting(muted, battery, color);
                if previous != Some(frame) {
                    device.send_led(&frame)?;
                    previous = Some(frame);
                    if let Some(live) = LIVE.lock().map_err(|_| "Session unavailable.")?.as_mut() {
                        live.status.battery = Some(battery);
                        if live.muted.replace(muted) != Some(muted) {
                            notify(owner);
                        }
                    }
                } else if let Some(live) = LIVE.lock().map_err(|_| "Session unavailable.")?.as_mut()
                {
                    live.status.battery = Some(battery);
                }
                check = Instant::now();
            }
            let count = device.hid.read_timeout(&mut input, 100)?;
            device.record_button(&input[..count]);
        }
        Ok(())
    })();
    let muted = mic.muted().unwrap_or(true);
    let restored = guard.restore();
    if (muted || result.is_err() || restored.is_err()) && mic.set(true).is_err() {
        return Err("Microphone mute unconfirmed. Check Windows input and power-cycle the headset.".into());
    }
    restored.map_err(|_| "Firmware return unconfirmed. Power-cycle the headset and check mute.")?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn green_is_off_and_red_is_exclusive_to_mute() {
        for charging in [false, true] {
            let battery = Battery {
                percent: 10,
                charging,
                wireless: true,
            };
            let active = lighting(false, battery, [1, 2, 3]);
            let muted = lighting(true, battery, [1, 2, 3]);
            assert_eq!(active[..8], [2, 9, 6, 0, 9, 0, 0, 0]);
            assert_eq!([active[8], active[11], active[14]], [1, 2, 3]);
            assert_eq!([active[10], active[13], active[16]], [0; 3]);
            assert_eq!([muted[10], muted[13], muted[16]], [255, 0, 0]);
        }
    }

    #[test]
    fn down_and_release_are_one_press_even_around_other_reports() {
        let mut b = Button::default();
        for packet in [
            &[3, 1, 2, 0][..],
            &[3, 1, 2],
            &[3, 1, 2, 1],
            &[1, 1, 1, 0],
            &[3, 1, 2, 1],
            &[3, 1, 2, 0],
        ] {
            b.report(packet);
        }
        assert_eq!(b.pending, 1);
        b.report(&[3, 1, 2, 1]);
        assert_eq!(b.pending, 2);
    }
}
