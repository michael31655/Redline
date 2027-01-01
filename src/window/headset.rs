mod audio;
mod device;
mod mic_plan;
mod earcups;
mod eq_check;
use mic_plan::MicPlan;
use std::time::Instant;
pub(super) mod eq;
pub(crate) use eq::{
    apply_private_audio, attach_installed_audio, prepare_installed_audio, check_headset_audio, check_headset_eq, detach_installed_audio, detach_private_audio,
    export_component as export_audio_component,
};

use super::{appearance, control, set_text, text, wide, HWND};
use crate::{hardware::headset::model, Result};
use device::PairingEndpoint;
pub(super) use device::mic_light;
pub const LOGO: usize = 597;
pub const LOGO_FIELD: usize = 598;
pub const LIGHTING_LOGO: usize = 599;
pub const MIC_LIGHT: usize = 595;
const DEFAULT_LOGO: crate::Color = [225, 36, 49];
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
};
use windows_sys::Win32::{
    Foundation::{LPARAM, POINT, RECT},
    Graphics::Gdi::{CreatePen, DeleteObject, InvalidateRect, Polyline, SelectObject, DT_CENTER,
        DT_LEFT, DT_RIGHT, DT_SINGLELINE, HDC, PS_SOLID},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{
            InitCommonControlsEx, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, TBM_SETPOS,
            TBM_SETLINESIZE, TBM_SETPAGESIZE, TBM_SETRANGEMAX, TBS_NOTICKS, TBS_VERT,
        },
        Shell::{
            Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
            NIM_MODIFY, NIM_SETVERSION, NINF_KEY, NIN_SELECT, NOTIFYICONDATAW,
            NOTIFYICON_VERSION_4,
        },
        WindowsAndMessaging::*,
    },
};

pub const DEVICE: usize = 107;
pub const AUDIO: usize = 580;
pub const LIGHTING: usize = 581;
pub const EQ: usize = 640;
const EQ_ON: usize = 641;
const APPLY_EQ: usize = 642;
const BOOST_SLIDER: usize = 649;
const EQ_PRESET: usize = 644;
const EQ_BAND: usize = 650;
pub const EQ_AUTOEQ: usize = 660;
pub const EQ_IMPORT: usize = 661;
pub const EQ_PREAMP: usize = 662;
const EQ_RESPONSE: [i32; 4] = [269, 505, 666, 63];
const BRIGHTNESS: usize = 582;
const SLEEP: usize = 583;
const LOGO_CONTROL: usize = 584;
const GAUGE: usize = 585;
const SAVE_DEVICE: usize = 586;
const SAVE_LIGHTING: usize = 587;
const PLAYBACK: usize = 588;
const MICROPHONE: usize = 589;
const MUTE_PLAYBACK: usize = 590;
const MUTE_MICROPHONE: usize = 591;
const SAVE_AUDIO: usize = 592;
const VOICE_PROMPTS: usize = 593;
const WINDOWS_SONIC: usize = 594;
pub const READY: u32 = WM_APP + 19;
pub const TRAY: u32 = WM_APP + 20;
pub const TIMER: usize = 0x4853;
const GAUGE_ID: u32 = 2;
const TBM_GETPOS: u32 = WM_USER;
pub const PREFS: &str = "headset-preferences.txt";

fn require_headset() -> Result<()> {
    if crate::hardware::Device::Headset.enabled() { Ok(()) }
    else { Err("The headset module was omitted during setup.".into()) }
}

pub(crate) fn install_headset_eq(expected: Option<&str>) -> Result<()> {
    require_headset()?;
    match expected {
        Some(token) => eq::install_playback(Some(token)),
        None => eq::install_dialog(crate::eq_shared::Effect::Playback),
    }
}

pub(crate) fn install_headset_boost() -> Result<()> {
    require_headset()?;
    eq::install_dialog(crate::eq_shared::Effect::Capture)
}

pub(crate) fn check_receiver() -> Result<()> {
    require_headset()?;
    let status = device::receiver_status(true)?;
    let model = model()?;
    println!("{} wireless receiver: {}", model.short, status.receiver.label());
    println!("{} USB headset: {}", model.short, status.wired_headset.label());
    println!(
        "Wireless link: {}",
        if status.wireless_link {
            "Headset responded through the receiver"
        } else {
            "No headset response verified"
        }
    );
    Ok(())
}

pub fn is_page(page: usize) -> bool {
    device_page(page) || page == EQ
}

fn device_page(page: usize) -> bool {
    matches!(page, DEVICE | AUDIO | LIGHTING)
}

pub fn save_command(page: usize) -> Option<usize> {
    Some(match page {
        DEVICE => SAVE_DEVICE,
        LIGHTING => SAVE_LIGHTING,
        AUDIO => SAVE_AUDIO,
        EQ => APPLY_EQ,
        _ => return None,
    })
}

pub(super) fn edit_notification(message: u32, w: usize, l: LPARAM) -> bool {
    match message {
        WM_HSCROLL | WM_VSCROLL => l != 0,
        WM_COMMAND => {
            let id = w & 0xffff;
            let event = w >> 16;
            match id {
                EQ_PREAMP | LOGO_FIELD => event == EN_CHANGE as usize,
                EQ_AUTOEQ => event == CBN_SELCHANGE as usize,
                MIC_LIGHT | LOGO_CONTROL | SLEEP | GAUGE | VOICE_PROMPTS | MUTE_PLAYBACK | MUTE_MICROPHONE
                    | EQ_IMPORT | EQ_ON => event == BN_CLICKED as usize,
                _ => event == BN_CLICKED as usize && (EQ_PRESET..EQ_PRESET + eq::PRESETS.len()).contains(&id),
            }
        }
        _ => false,
    }
}

pub fn owns_command(id: usize) -> bool {
    matches!(
        id,
        MIC_LIGHT | LOGO_CONTROL | LOGO | LIGHTING_LOGO | SLEEP | SAVE_DEVICE | SAVE_LIGHTING | SAVE_AUDIO | WINDOWS_SONIC | APPLY_EQ | EQ_ON
    ) || (EQ_PRESET..EQ_PRESET + eq::PRESETS.len()).contains(&id)
}

pub fn button_on_card(id: usize) -> bool {
    matches!(id, EQ_IMPORT | GAUGE | VOICE_PROMPTS | MIC_LIGHT | LOGO_CONTROL | MUTE_PLAYBACK | MUTE_MICROPHONE
        | SLEEP | EQ_ON | WINDOWS_SONIC | LOGO | LIGHTING_LOGO) || (EQ_PRESET..EQ_PRESET + eq::PRESETS.len()).contains(&id)
}

pub fn eq_preset_selected(id: usize) -> bool {
    (EQ_PRESET..EQ_PRESET + eq::PRESETS.len()).contains(&id)
        && CONTROLS_EQ_PRESET.get() == Some(id - EQ_PRESET)
}

pub fn tray_activated(message: LPARAM) -> bool {
    const KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
    matches!(
        message as u32 & 0xffff,
        NIN_SELECT | KEY_SELECT | WM_LBUTTONUP | WM_LBUTTONDBLCLK
    )
}

#[derive(Clone, Copy)]
enum Request {
    Read,
    Startup,
    Battery { audio_page: bool },
    Device {
        brightness: Option<u32>,
        sleep: Option<(bool, u32)>,
    },
    Audio([Option<audio::Changes>; 2], u8),
    Spatial(Option<bool>),
    Eq(eq::Profile),
}

#[derive(Default)]
struct Submitted {
    brightness: Option<u32>,
    sleep: Option<bool>,
    levels: [Option<audio::Changes>; 2],
}

fn displayed<T: Copy + Eq>(
    prior: Option<T>, submitted: Option<T>, draft: T, reported: Option<T>,
) -> Option<T> {
    match (prior, reported) {
        (Some(old), Some(_)) if draft != submitted.unwrap_or(old) => Some(draft),
        _ => reported,
    }
}

#[derive(Default)]
struct Report {
    submitted: Submitted,
    device: device::Status,
    receiver: device::ReceiverStatus,
    receiver_missing: bool,
    levels: [Option<audio::Level>; 2],
    spatial: Option<audio::spatial::State>,
    note: String,
}

enum Reply {
    State(Report),
    Battery(Option<device::Battery>, bool, Option<audio::spatial::State>),
    Spatial(Option<audio::spatial::State>, &'static str),
    Eq(&'static str),
    Error(String),
}

impl Reply {
    fn link(&self) -> Option<device::Status> {
        match self {
            Self::State(state) if state.device.connected || state.receiver_missing => Some(state.device),
            Self::Battery(Some(battery), ..) => Some(device::Status {
                connected: true,
                wireless: battery.wireless,
                ..Default::default()
            }),
            _ => None,
        }
    }
}

struct HeadsetTask {
    receive: Receiver<(Reply, Option<(usize, u64)>)>,
    interrupted: bool,
    rescan: bool,
    saved: Option<SavedNote>,
}

impl HeadsetTask {
    fn new(receive: Receiver<(Reply, Option<(usize, u64)>)>) -> Self {
        Self { receive, interrupted: false, rescan: false, saved: None }
    }
}

struct SavedNote {
    text: String,
    page: usize,
    revision: u64,
}

impl SavedNote {
    fn keep(earlier: Option<Self>, reply: &Reply, save: Option<(usize, u64)>, stale: bool) -> Option<Self> {
        match (reply, save) {
            (Reply::State(state), Some((page, revision))) if !stale && !state.note.is_empty() =>
                Some(Self { text: state.note.clone(), page, revision }),
            (_, Some(_)) => None,
            _ => earlier,
        }
    }

    fn current(&self, page: usize, revision: u64) -> bool {
        (self.page, self.revision) == (page, revision)
    }
}

thread_local! {
    static TASK: RefCell<Option<HeadsetTask>> = const { RefCell::new(None) };
    static BATTERY: Cell<Option<device::Battery>> = const { Cell::new(None) };
    static MIC_PLAN: Cell<MicPlan> = const { Cell::new(MicPlan::new(false, DEFAULT_LOGO)) };
    static GAUGE_ENABLED: Cell<bool> = const { Cell::new(false) };
    static PROMPTS_ENABLED: Cell<bool> = const { Cell::new(false) };
    static ICON: Cell<Option<(device::Battery, usize)>> = const { Cell::new(None) };
    static FILLED_WINDOW: Cell<HWND> = const { Cell::new(null_mut()) };
    static CONTROLS_EQ_PRESET: Cell<Option<usize>> = const { Cell::new(None) };
    static EQ_PREVIEW: Cell<Option<eq::Profile>> = const { Cell::new(None) };
    static EQ_CURVE: RefCell<Option<Box<[f64; 81]>>> = const { RefCell::new(None) };
}

fn collect() -> Report {
    let mut report = Report::default();
    if !crate::hardware::Device::Headset.enabled() {
        report.note = "The headset module was omitted during setup.".into();
        return report;
    }
    if let Some(status) = mic_light::snapshot() {
        report.device = status;
        if status.wireless {
            report.receiver.receiver = PairingEndpoint::Verified;
            report.receiver.wireless_link = true;
        } else {
            report.receiver.wired_headset = PairingEndpoint::Verified;
        }
    } else {
        match device::status() {
            Ok((device, receiver)) => {
                report.device = device;
                report.receiver = receiver;
            }
            Err(error) => {
                report.note = error.to_string();
                match device::receiver_status(false) {
                    Ok(receiver) => {
                        report.receiver_missing = receiver.receiver == PairingEndpoint::Missing;
                        report.receiver = receiver;
                    }
                    Err(_) => report.receiver.receiver = PairingEndpoint::Unverified,
                }
            }
        }
    }
    for (index, level) in report.levels.iter_mut().enumerate() {
        match audio::access(index == 1, None) {
            Ok(value) => *level = value,
            Err(error) if report.note.is_empty() => report.note = error.to_string(),
            Err(_) => {}
        }
    }
    report.spatial = audio::spatial::state().ok();
    report
}

fn run(request: Request, owner: HWND) -> Result<Reply> {
    match request {
        Request::Startup => {
            if let Err(error) = mic_light::recover() {
                crate::settings::log("mic-light", &format!("Recovery deferred. {error}"));
            }
            run(Request::Battery { audio_page: false }, owner)
        }
        Request::Read => Ok(Reply::State(collect())),
        Request::Battery { audio_page } => Ok(Reply::Battery(
            match mic_light::snapshot() {
                Some(status) => status.battery,
                None => device::battery().ok(),
            },
            audio_page,
            if audio_page { audio::spatial::state().ok() } else { None },
        )),
        Request::Device { brightness, sleep } => {
            if mic_light::snapshot().is_some() {
                mic_light::configure(brightness, sleep)?;
            } else {
                device::apply(brightness, sleep)?;
            }
            let mut report = collect();
            report.submitted.brightness = brightness;
            report.submitted.sleep = sleep.map(|value| value.0);
            if report.device.connected {
                report.note = "Headset settings saved and applied.".into();
            }
            Ok(Reply::State(report))
        }
        Request::Audio(levels, boost) => {
            for (index, level) in levels.into_iter().enumerate() {
                if let Some(level) = level {
                    audio::access(index == 1, Some(level))?;
                }
            }
            let note = eq::apply_boost(boost, owner)?;
            let mut report = collect();
            report.submitted.levels = levels;
            report.note = note.into();
            Ok(Reply::State(report))
        }
        Request::Spatial(Some(on)) => {
            use audio::spatial::State;
            let state = audio::spatial::set(on)?;
            let note = match state {
                State::Sonic => "Windows Sonic is on.",
                State::Off => "Windows Sonic is off.",
                State::Other => "Another spatial sound format is active.",
                State::WindowsSettings => "Use Windows sound settings to change the spatial format.",
            };
            Ok(Reply::Spatial(Some(state), note))
        }
        Request::Spatial(None) => {
            audio::spatial::open_settings(owner)?;
            Ok(Reply::Spatial(None, "Choose a spatial sound format in Windows Settings."))
        }
        Request::Eq(profile) => Ok(Reply::Eq(eq::apply(profile, owner)?)),
    }
}

fn request(root: HWND, action: Request) -> Result<()> {
    if MIC_PLAN.get().suspended {
        return Err("Headset access is suspended.".into());
    }
    TASK.with(|task| {
        let mut pending = task.borrow_mut();
        if pending.is_some() {
            return Err("Redline is still reading the headset. Try again in a moment.".into());
        }
        let (send, receive) = mpsc::channel();
        let owner = root as usize;
        let save_page = match action {
            Request::Device { .. } | Request::Audio(..) | Request::Eq(_) => Some((super::active_page(), super::save_revision())),
            _ => None,
        };
        std::thread::Builder::new()
            .name("redline-headset".into())
            .spawn(move || {
                let reply = std::panic::catch_unwind(|| run(action, owner as HWND))
                    .unwrap_or_else(|_| Err("Headset operation interrupted. Try again.".into()))
                    .unwrap_or_else(|error| Reply::Error(error.to_string()));
                if send.send((reply, save_page)).is_ok() {
                    unsafe { PostMessageW(owner as HWND, READY, 0, 0) };
                }
            })?;
        *pending = Some(HeadsetTask::new(receive));
        Ok(())
    })
}

fn stale_feedback(saved: Option<usize>, active: usize) -> &'static str {
    if saved == Some(active) { "Check your latest edits before saving again." } else { "" }
}

fn reconcile_mic(level: &mut Option<audio::Level>, live: Option<bool>) {
    if let (Some(level), Some(muted)) = (level, live) {
        level.muted = muted;
    }
}

pub fn complete(root: HWND, controls: Option<&Controls>) {
    eq_check::complete(root, controls);
    let Some(task) = TASK.take() else { return };
    let (reply, save_page) = match task.receive.try_recv() {
        Ok(reply) => reply,
        Err(mpsc::TryRecvError::Empty) => {
            TASK.replace(Some(task));
            return;
        }
        Err(mpsc::TryRecvError::Disconnected) => (Reply::Error("Headset worker ended unexpectedly.".into()), None),
    };
    if task.interrupted {
        if !MIC_PLAN.get().suspended { refresh_if_active(root); }
        return;
    }
    if super::active_page() == EQ && save_page.is_some_and(|(page, _)| page == EQ) {
        eq_check::refresh(root, controls.map(|view| view.eq_status));
    }
    let stale = save_page.is_some_and(|(page, revision)| {
        page != super::active_page() || revision != super::save_revision()
    });
    if let Some((page, _)) = save_page.filter(|_| !stale && !matches!(reply, Reply::Error(_))) {
        super::confirm_saved(root, page);
    }
    let saved = SavedNote::keep(task.saved, &reply, save_page, stale)
        .filter(|note| note.current(super::active_page(), super::save_revision()));
    if task.rescan {
        if let Reply::Error(error) = &reply {
            if save_page.is_some() {
                crate::settings::log("headset-save", error);
                if let Some(view) = controls.filter(|_| !stale) { view.feedback(error); }
            }
        }
        if matches!(reply, Reply::State(_) | Reply::Battery(..) | Reply::Error(_)) {
            if let (Some(note), Some(view)) = (&saved, controls) { view.feedback(&note.text); }
            refresh_link(root);
            TASK.with_borrow_mut(|next| {
                if let Some(next) = next { next.saved = saved; }
            });
            return;
        }
    }
    let link = reply.link();
    let battery_only = matches!(reply, Reply::Battery(..));
    match reply {
        Reply::State(mut state) => {
            if stale {
                state.note = stale_feedback(save_page.map(|(page, _)| page), super::active_page()).into();
            }
            if let Some(note) = saved.filter(|_| state.note.is_empty()) { state.note = note.text; }
            reconcile_mic(&mut state.levels[1], mic_light::muted());
            update_battery(state.device.battery);
            if let Some(controls) = controls {
                FILLED_WINDOW.set(controls.window);
                controls.update(&state);
            }
        }
        Reply::Battery(battery, audio_page, spatial) => {
            update_battery(battery);
            if let Some(controls) = controls {
                controls.battery(battery);
                if audio_page {
                    controls.update_spatial(spatial);
                }
                if device_page(super::active_page())
                    && (FILLED_WINDOW.get() != controls.window
                        || controls.present.get().connected != battery.is_some()
                        || battery.is_some_and(|reading| {
                            reading.wireless != controls.present.get().wireless
                        }))
                {
                    let _ = request(root, Request::Read);
                }
            }
        }
        Reply::Spatial(state, note) => {
            if let Some(controls) = controls {
                if state.is_some() {
                    controls.update_spatial(state);
                }
                if super::active_page() == AUDIO { controls.feedback(note); }
            }
        }
        Reply::Eq(note) => {
            if let Some(controls) = controls {
                if !stale {
                    controls.feedback(note);
                } else if text(controls.status) == "Working…" {
                    controls.feedback(stale_feedback(Some(EQ), super::active_page()));
                }
            }
        }
        Reply::Error(error) => {
            if let Some(controls) = controls {
                if save_page.is_some_and(|(page, _)| page != super::active_page()) {
                    crate::settings::log("headset-save", &error);
                } else {
                    controls.feedback(&error);
                }
            }
        }
    }
    if let Some(status) = link {
        reconcile_link(root, controls, status, battery_only);
    }
    update_gauge(root);
    if task.rescan { refresh_link(root); }
}

#[test]
fn unreadable_link_cannot_rearm_paused_mic_control() {
    use mic_plan::LinkAction;
    let now = Instant::now();
    let mut plan = MicPlan::new(true, DEFAULT_LOGO);
    for _ in 0..4 { plan.failed(now); }
    let later = now + std::time::Duration::from_secs(60);
    let wireless = device::Status { connected: true, wireless: true, ..Default::default() };
    for reply in [
        Reply::Battery(None, false, None),
        Reply::State(Report::default()),
        Reply::Error("Timeout".into()),
    ] {
        assert!(reply.link().is_none());
        assert_eq!(plan.on_read(wireless, false, false, later), LinkAction::Wait);
        assert!(plan.blocked());
    }
    let removed = Reply::State(Report { receiver_missing: true, ..Default::default() });
    assert_eq!(plan.on_read(removed.link().unwrap(), false, false, later), LinkAction::Wait);
    assert_eq!(plan.on_read(wireless, false, false, later), LinkAction::Start);
}

#[test]
fn suspend_drains_old_headset_read_without_reusing_it_on_resume() {
    let (send, receive) = mpsc::channel();
    TASK.replace(Some(HeadsetTask::new(receive)));
    suspend();
    complete(null_mut(), None);
    assert!(TASK.with_borrow(|t| t.as_ref().unwrap().interrupted));
    assert!(request(null_mut(), Request::Read).is_err());
    change_plan(|p| p.suspended = false);
    let stale = device::Battery { percent: 88, charging: false, wireless: true };
    assert!(send.send((Reply::Battery(Some(stale), false, None), None)).is_ok());
    complete(null_mut(), None);
    assert!(TASK.with_borrow(Option::is_none));
    assert!(BATTERY.get().is_none());
}

#[test]
fn reconnect_bursts_coalesce_and_pre_switch_battery_is_discarded() {
    let (send, receive) = mpsc::channel();
    TASK.replace(Some(HeadsetTask::new(receive)));
    for _ in 0..128 { refresh_link(null_mut()); }
    complete(null_mut(), None);
    assert!(TASK.with_borrow(|t| t.as_ref().unwrap().rescan));
    let old = device::Battery { wireless: true, charging: true, percent: 40 };
    assert!(send.send((Reply::Battery(Some(old), false, None), None)).is_ok());
    complete(null_mut(), None);
    assert!(TASK.with_borrow(Option::is_none));
    assert!(BATTERY.get().is_none());
}

#[test]
fn saved_message_survives_a_device_change_until_the_page_or_draft_changes() {
    let state = |note: &str| Reply::State(Report { note: note.into(), ..Default::default() });
    let save = Some((DEVICE, 7));
    let kept = SavedNote::keep(None, &state("Saved."), save, false);
    let kept = SavedNote::keep(kept, &state(""), None, false);
    let kept = SavedNote::keep(kept, &Reply::Error("Timeout".into()), None, false).unwrap();
    assert_eq!(kept.text, "Saved.");
    assert!(kept.current(DEVICE, 7));
    assert!(!kept.current(AUDIO, 7) && !kept.current(DEVICE, 8));
    assert!(SavedNote::keep(None, &state("Saved."), save, true).is_none());
    assert!(SavedNote::keep(Some(kept), &Reply::Error("Busy".into()), save, false).is_none());
}

#[test]
fn stale_headset_notification_preserves_the_next_pending_read() {
    let (send, receive) = mpsc::channel();
    TASK.replace(Some(HeadsetTask::new(receive)));
    complete(std::ptr::null_mut(), None);
    assert!(TASK.with_borrow(Option::is_some));
    assert!(send.send((Reply::Error(String::new()), None)).is_ok());
    TASK.take();
}

fn battery_prompt(previous: Option<device::Battery>, reading: device::Battery) -> Option<&'static str> {
    if !reading.wireless {
        return None;
    }
    let was_low = previous.is_some_and(|value| value.wireless && value.percent <= 15 && !value.charging);
    if reading.percent <= 15 && !reading.charging && !was_low {
        Some("Headset battery is low.")
    } else if !previous.is_some_and(|value| value.wireless) {
        Some("Headset connected.")
    } else {
        None
    }
}

#[test]
fn voice_notifications_only_signal_wireless_transitions() {
    let low = device::Battery { percent: 15, charging: false, wireless: true };
    let ok = device::Battery { percent: 16, ..low };
    let usb = device::Battery { wireless: false, ..low };
    assert_eq!(battery_prompt(None, usb), None);
    assert_eq!(battery_prompt(Some(usb), ok), Some("Headset connected."));
    assert_eq!(battery_prompt(Some(ok), low), Some("Headset battery is low."));
    assert_eq!(battery_prompt(Some(low), low), None);
    assert_eq!(battery_prompt(Some(ok), device::Battery { charging: true, ..low }), None);
}

fn update_battery(battery: Option<device::Battery>) {
    let previous = BATTERY.replace(battery);
    if let Some(reading) = battery.filter(|_| PROMPTS_ENABLED.get()) {
        if let Some(message) = battery_prompt(previous, reading) {
            let _ = std::thread::Builder::new()
                .name("redline-headset-voice".into())
                .spawn(move || {
                    if let Err(error) = audio::speak(message) {
                        crate::settings::log("headset-voice", &error.to_string());
                    }
                });
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Preferences {
    gauge: bool,
    prompts: bool,
    logo: crate::Color,
    hide_led: bool,
    logo_control: bool,
}

impl Preferences {
    fn encode(&self) -> String {
        let controls = if self.hide_led { " 1" } else { "" };
        format!("{} {} {}{}", u8::from(self.gauge), u8::from(self.prompts),
            crate::format_color(Some(self.logo)), controls)
    }
}

fn preferences_at(path: &std::path::Path) -> Result<Preferences> {
    let mut prefs: Preferences = match crate::settings::read_setting(path) {
        Ok(data) => parse_preferences(&data)
            .map_err(|_| format!("Invalid {PREFS}. Restore a saved profile before saving.").into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => parse_preferences("1"),
        Err(e) => Err(format!("Cannot read {PREFS}. Check file access and retry. {e}").into()),
    }?;
    match crate::settings::read_setting(path.with_file_name(crate::settings::PROFILE_FILES[22])) {
        Ok(value) if value == "1" => prefs.logo_control = true,
        Ok(value) if value == "0" => prefs.logo_control = false,
        Ok(_) => return Err("Invalid headset logo control file. Restore a known good profile.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    Ok(prefs)
}

fn saved_preferences() -> Result<Preferences> {
    preferences_at(&crate::profile_path()?.with_file_name(PREFS))
}

fn preferences() -> Preferences {
    saved_preferences().unwrap_or_else(|error| {
        crate::settings::log("headset-preferences", &error.to_string());
        Preferences { gauge: true, prompts: false, logo: DEFAULT_LOGO, hide_led: false, logo_control: false }
    })
}

fn page_preferences(mut stored: Preferences, color: crate::Color, device: Option<(bool, bool, bool)>, logos: bool) -> Preferences {
    stored.logo = color;
    if let Some((gauge, prompts, hide_led)) = device {
        stored.gauge = gauge;
        stored.prompts = prompts;
        stored.hide_led = hide_led;
    } else {
        stored.logo_control = logos;
    }
    stored
}

#[test]
fn unreadable_preferences_are_never_treated_as_missing_on_save() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/validation/astra")
        .join(format!("prefs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(PREFS);
    assert!(!preferences_at(&path).unwrap().hide_led);
    for bad in [b"1 1 #FFFFFF bad".as_slice(), &[255], &vec![b' '; crate::settings::MAX_PROFILE_BYTES + 1]] {
        std::fs::write(&path, bad).unwrap();
        assert!(preferences_at(&path).err().unwrap().to_string().contains(PREFS));
        assert_eq!(std::fs::read(&path).unwrap(), bad);
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

pub fn initialize(root: HWND) {
    eq_check::restore(root);
    let prefs = preferences();
    GAUGE_ENABLED.set(prefs.gauge);
    PROMPTS_ENABLED.set(prefs.prompts);
    let mut plan = MicPlan::new(prefs.hide_led, prefs.logo);
    plan.logo_control = prefs.logo_control;
    MIC_PLAN.set(plan);
    if mic_light::active() {
        if plan.wanted() {
            mic_light::hide_active(plan.hide_led);
            mic_light::logo(prefs.logo);
        } else if let Err(error) = mic_light::stop() {
            crate::settings::log("mic-light", &error.to_string());
        }
    }
    update_timer(root);
    if device::recovery_pending() && !mic_light::active() {
        let _ = request(root, Request::Startup);
    } else if prefs.gauge || prefs.prompts || plan.wanted() {
        let _ = request(root, Request::Battery { audio_page: false });
    } else {
        update_gauge(root);
    }
}

pub fn validate(value: &str) -> Result<()> {
    parse_preferences(value).map(|_| ())
}

fn parse_preferences(value: &str) -> Result<Preferences> {
    let mut fields = value.split_whitespace();
    let flag = |value: Option<&str>| match value {
        Some("0") => Ok(false),
        Some("1") => Ok(true),
        _ => Err("Invalid headset preferences."),
    };
    let gauge = flag(fields.next())?;
    let prompts = flag(fields.next().or(Some("0")))?;
    let logo = fields.next().map(crate::parse_color).transpose()?.unwrap_or(DEFAULT_LOGO);
    let hide_led = flag(fields.next().or(Some("0")))?;
    let logo_control = flag(fields.next().or(Some("0")))?;
    if fields.next().is_some() {
        return Err("Invalid headset preferences.".into());
    }
    Ok(Preferences { gauge, prompts, logo, hide_led, logo_control })
}

pub(super) fn wants_mic_light(value: Option<&[u8]>) -> bool {
    value.and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|text| parse_preferences(text).ok()).is_some_and(|p| p.hide_led || p.logo_control)
}

pub(super) fn imported_preferences(value: &str, local: Option<&[u8]>) -> Result<String> {
    let mut prefs = parse_preferences(value)?;
    let local = local.and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|text| parse_preferences(text).ok());
    prefs.hide_led = local.as_ref().is_some_and(|p| p.hide_led);
    Ok(prefs.encode())
}

#[test]
fn saved_led_opt_in_is_explicit_and_lighting_preserves_it() {
    for stored in ["1", "0 1", "0 1 #123456", "1 0 #123456 0", "0 0 #123456 1"] {
        let mut prefs = parse_preferences(stored).unwrap();
        assert_eq!(prefs.hide_led, stored == "0 0 #123456 1");
        assert_eq!(parse_preferences(&prefs.encode()).unwrap(), prefs);
        let saved = page_preferences(parse_preferences(stored).unwrap(), [10, 30, 50], None, false).encode();
        prefs.logo = [10, 30, 50];
        assert_eq!(parse_preferences(&saved).unwrap(), prefs);
    }
    for invalid in ["corrupt", "1 0 #123456 2", "1 1 #223344 1 2"] {
        assert!(parse_preferences(invalid).is_err());
        assert!(!wants_mic_light(Some(invalid.as_bytes())));
    }
}

#[test]
fn logo_control_and_hidden_led_are_independent_local_choices() {
    for (prefs, hide, logo) in [("1 0 #FFFFFF", false, false), ("1 0 #FFFFFF 1", true, false),
        ("1 0 #FFFFFF 0 1", false, true), ("1 0 #FFFFFF 1 1", true, true)] {
        let p = parse_preferences(prefs).unwrap();
        assert_eq!(p.encode(), if hide { "1 0 #FFFFFF 1" } else { "1 0 #FFFFFF" });
        assert_eq!((p.hide_led, p.logo_control), (hide, logo));
        assert_eq!(wants_mic_light(Some(prefs.as_bytes())), hide || logo);
        assert_eq!(imported_preferences("1 0 #FFFFFF 1 1", Some(prefs.as_bytes())).unwrap(), p.encode());
        assert_eq!(imported_preferences(prefs, None).unwrap(), "1 0 #FFFFFF");
        let device = page_preferences(p, [0; 3], Some((false, true, false)), false);
        assert_eq!(device.logo_control, logo);
        assert!(!device.hide_led && device.prompts && !device.gauge);
    }
}

fn change_plan(edit: impl FnOnce(&mut MicPlan)) {
    let mut plan = MIC_PLAN.get();
    edit(&mut plan);
    MIC_PLAN.set(plan);
}

fn reconcile_link(root: HWND, controls: Option<&Controls>, status: device::Status, battery_only: bool) {
    use mic_plan::LinkAction;
    let mut plan = MIC_PLAN.get();
    if !plan.wanted() || plan.suspended || mic_light::active() { return; }
    let action = plan.on_read(status, battery_only, TASK.with_borrow(Option::is_some), Instant::now());
    MIC_PLAN.set(plan);
    match action {
        LinkAction::Wait => {
            if let Some(view) = controls { view.update_mic(); }
            return;
        }
        LinkAction::ReadStatus => {
            let _ = request(root, Request::Read);
            return;
        }
        LinkAction::Start => {}
    }
    if let Err(error) = mic_light::start(root, status, plan.logo, plan.hide_led) {
        change_plan(|p| p.failed(Instant::now()));
        crate::settings::log("mic-light", &error.to_string());
        if let Some(view) = controls { view.feedback(&error.to_string()); }
    }
    if let Some(view) = controls {
        view.update_mic();
        if mic_light::active() && super::active_page() == DEVICE && text(view.status).is_empty() {
            view.feedback("Starting mic control…");
        }
    }
    update_timer(root);
}

pub fn suspend() {
    eq_check::release();
    change_plan(|p| p.suspended = true);
    TASK.with_borrow_mut(|task| {
        if let Some(task) = task { task.interrupted = true; }
    });
    let _ = mic_light::stop();
}

pub fn resume(root: HWND) {
    change_plan(|p| {
        p.suspended = false;
        p.reset();
    });
    update_timer(root);
}

pub fn mic_update(root: HWND, controls: Option<&Controls>) {
    if mic_light::finished() {
        let result = mic_light::stop();
        if result.is_ok() {
            change_plan(MicPlan::reset);
            if MIC_PLAN.get().wanted() && !MIC_PLAN.get().suspended {
                let _ = request(root, Request::Read);
            }
        } else {
            change_plan(|p| p.failed(Instant::now()));
        }
        update_timer(root);
        if let Some(controls) = controls {
            controls.feedback(&result.err().map(|e| e.to_string()).unwrap_or_else(|| "Firmware control restored.".into()));
        }
    } else if mic_light::muted().is_some() {
        change_plan(MicPlan::reset);
    }
    if let Some(controls) = controls {
        controls.update_mic();
        if let Some(muted) = mic_light::muted() {
            let mut levels = controls.audio_levels.get();
            if let Some(level) = &mut levels[1] {
                level.muted = muted;
                set_checked(controls.mute[1], muted);
                controls.audio_levels.set(levels);
            }
        }
    }
}

pub fn mic_tick(root: HWND, controls: Option<&Controls>) {
    if mic_light::finished() {
        mic_update(root, controls);
    } else if super::active_page() == DEVICE && mic_light::active() {
        if let Some(view) = controls {
            view.refresh_mic_label(mic_light::muted());
        }
    }
}

pub fn poll(root: HWND) {
    if MIC_PLAN.get().suspended { return; }
    if device_page(super::active_page()) || GAUGE_ENABLED.get() || PROMPTS_ENABLED.get() || MIC_PLAN.get().wanted() {
        let action = if device_page(super::active_page()) && FILLED_WINDOW.get().is_null() {
            Request::Read
        } else {
            Request::Battery { audio_page: super::active_page() == AUDIO }
        };
        let _ = request(root, action);
    }
}

pub fn close_editor(root: HWND) {
    eq_check::release();
    earcups::release();
    FILLED_WINDOW.set(null_mut());
    EQ_PREVIEW.set(None);
    EQ_CURVE.replace(None);
    CONTROLS_EQ_PRESET.set(None);
    update_timer(root);
}

pub fn refresh_if_active(root: HWND) {
    if MIC_PLAN.get().suspended { return; }
    eq_check::restore(root);
    refresh_link(root);
}

fn refresh_link(root: HWND) {
    if TASK.with_borrow_mut(|pending| {
        if let Some(task) = pending {
            task.rescan = true;
            return true;
        }
        false
    }) { return; }
    let action = if device_page(super::active_page()) || MIC_PLAN.get().blocked() {
        Request::Read
    } else if GAUGE_ENABLED.get() || PROMPTS_ENABLED.get() || MIC_PLAN.get().wanted() {
        Request::Battery { audio_page: false }
    } else {
        return;
    };
    let _ = request(root, action);
}

pub fn stop(root: HWND) {
    let _ = mic_light::stop();
    unsafe { KillTimer(root, TIMER) };
    remove_gauge(root);
}

fn update_timer(root: HWND) {
    unsafe {
        if let Some(ms) = MIC_PLAN.get().timer(device_page(super::active_page()),
            GAUGE_ENABLED.get() || PROMPTS_ENABLED.get(), mic_light::active()) {
            SetTimer(root, TIMER, ms, None);
        } else {
            KillTimer(root, TIMER);
        }
    }
}

fn remove_gauge(root: HWND) {
    if ICON.take().is_some() {
        let data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: root,
            uID: GAUGE_ID,
            ..Default::default()
        };
        unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
    }
}

pub(super) fn restore_gauge(root: HWND) {
    ICON.set(None);
    update_gauge(root);
}

fn needs_icon(battery: device::Battery, size: usize) -> bool {
    ICON.get() != Some((battery, size))
}

fn update_gauge(root: HWND) {
    let Some(battery) = BATTERY
        .get()
        .filter(|sample| sample.wireless && GAUGE_ENABLED.get())
    else {
        remove_gauge(root);
        return;
    };
    let size = super::system_icon_size(SM_CXSMICON).clamp(16, 80) as usize;
    if !needs_icon(battery, size) { return; }
    let label = format!("{} \u{b7} {}", model().map_or("Headset", |m| &m.short), battery.label());
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: root,
        uID: GAUGE_ID,
        uFlags: NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_MESSAGE,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    let label = wide(&label);
    let n = label.len().min(data.szTip.len() - 1);
    data.szTip[..n].copy_from_slice(&label[..n]);
    let icon = create_battery_icon(battery, size);
    data.hIcon = icon;
    unsafe {
        if !icon.is_null() {
            if ICON.get().is_some() && Shell_NotifyIconW(NIM_MODIFY, &data) != 0 {
                ICON.set(Some((battery, size)));
            } else {
                let added = Shell_NotifyIconW(NIM_ADD, &data) != 0;
                ICON.set(added.then_some((battery, size)));
                if added {
                    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                    Shell_NotifyIconW(NIM_SETVERSION, &data);
                }
            }
            DestroyIcon(icon);
        }
    }
}

#[test]
fn stable_tray_samples_skip_rendering_until_charge_size_or_shell_changes() {
    let mut sample = device::Battery { wireless: true, percent: 76, charging: false };
    assert!(needs_icon(sample, 16));
    ICON.set(Some((sample, 16)));
    assert_eq!((0..10_000).filter(|_| needs_icon(sample, 16)).count(), 0);
    assert!(needs_icon(sample, 24));
    sample.charging = true;
    assert!(needs_icon(sample, 16));
    sample.charging = false;
    sample.percent -= 1;
    assert!(needs_icon(sample, 16));
    ICON.set(None);
    sample.percent += 1;
    assert!(needs_icon(sample, 16));
}

fn create_battery_icon(level: device::Battery, size: usize) -> HICON {
    let stride = size.div_ceil(16) * 2;
    let mut mask = vec![0xff; stride * size];
    let mut pixels = vec![0; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let [r, g, b, alpha] = super::battery_art::pixel(level.percent.min(100) as u8, level.charging, size, x, y);
            if alpha != 0 {
                let [red, green, blue] = [r, g, b].map(|v| ((u16::from(v) * u16::from(alpha) + 127) / 255) as u8);
                mask[y * stride + x / 8] &= !(0x80 >> (x % 8));
                let offset = (y * size + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[blue, green, red, alpha]);
            }
        }
    }
    unsafe {
        CreateIcon(
            GetModuleHandleW(null()),
            size as i32,
            size as i32,
            1,
            32,
            mask.as_ptr(),
            pixels.as_ptr(),
        )
    }
}

#[cfg(test)]
#[test]
fn battery_icon_uses_charge_colors_and_redline_corners() {
    let sample = |percent| device::Battery {
        percent,
        charging: false,
        wireless: true,
    };
    use super::battery_art::pixel;
    for n in [16, 20, 24, 32, 40, 48, 64] {
        let at = |level, x: usize, y: usize| pixel(level, false, n, (x * n).div_ceil(16), y * n / 16);
        assert_eq!(at(10, 2, 7), [255, 54, 65, 255]);
        assert_eq!(at(29, 3, 7), [255, 170, 40, 255]);
        assert_eq!(at(85, 3, 7), [72, 231, 151, 255]);
        assert_eq!(at(85, 0, 3)[3], 0);
        assert_eq!(at(85, 15, 7), [255, 48, 65, 255]);
        assert_ne!(at(85, 6, 8), pixel(85, true, n, (6 * n).div_ceil(16), n / 2));
    }
    assert_eq!(sample(29).label(), "29%");

    use windows_sys::Win32::Graphics::Gdi::*;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 16,
            biHeight: -16,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let icon = create_battery_icon(sample(29), 16);
        assert!(!icon.is_null());
        let dc = CreateCompatibleDC(null_mut());
        assert!(!dc.is_null());
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bitmap.is_null());
        assert!(!bits.is_null());
        let old = SelectObject(dc, bitmap);
        assert_ne!(
            DrawIconEx(dc, 0, 0, icon, 16, 16, 0, null_mut(), DI_NORMAL),
            0
        );
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits.cast::<[u8; 4]>(), 16 * 16);
        let rendered = |x: usize, y: usize| {
            let [blue, green, red, _] = pixels[y * 16 + x];
            [red, green, blue]
        };
        assert_eq!(rendered(3, 7), [255, 170, 40]);
        assert_eq!(rendered(0, 3), [0, 0, 0]);
        assert_eq!(rendered(1, 12), [255, 48, 65]);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyIcon(icon);
    }
}

pub struct Controls {
    window: HWND,
    shown_page: Cell<Option<usize>>,
    children: Vec<(HWND, usize)>,
    status: HWND,
    connection: HWND,
    receiver: HWND,
    battery: HWND,
    rate: HWND,
    brightness: [HWND; 2],
    brightness_value: [HWND; 2],
    sleep: HWND,
    mic: HWND,
    mic_status: HWND,
    logo_field: HWND,
    logo: [HWND; 2],
    logo_mode: HWND,
    logo_control: HWND,
    gauge: HWND,
    prompts: HWND,
    sliders: [HWND; 2],
    volumes: [HWND; 2],
    mute: [HWND; 2],
    spatial_action: HWND,
    spatial_status: HWND,
    spatial: Cell<Option<audio::spatial::State>>,
    boost: HWND,
    boost_value: HWND,
    audio_levels: Cell<[Option<audio::Level>; 2]>,
    eq_check: HWND,
    eq_status: HWND,
    eq_sliders: [HWND; 10],
    eq_values: [HWND; 10],
    eq_frequency: [HWND; 10],
    eq_filter: [HWND; 10],
    eq_preamp: HWND,
    eq_parametric: Cell<Option<crate::eq_parametric::Parametric>>,
    present: Cell<device::Status>,
}

impl Controls {
    pub fn new(window: HWND) -> Self {
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            });
        }
        let mut children = Vec::new();
        let mut add = |page, class, label, style, bounds, id| {
            let handle = control(window, class, label, style, bounds, id);
            children.push((handle, page));
            handle
        };
        let label =
            |add: &mut dyn FnMut(
                usize,
                &'static str,
                &'static str,
                u32,
                [i32; 4],
                usize,
            ) -> HWND,
             page,
             title,
             bounds| add(page, "STATIC", title, 0, bounds, appearance::LABEL_CARD);
        let heading = |add: &mut dyn FnMut(
            usize,
            &'static str,
            &'static str,
            u32,
            [i32; 4],
            usize,
        ) -> HWND,
                       page,
                       title,
                       bounds| {
            add(
                page,
                "STATIC",
                title,
                0,
                bounds,
                appearance::LABEL_CARD_HEADING,
            )
        };
        for (tab, name, x) in [
            (DEVICE, "Device", 247),
            (AUDIO, "Audio", 395),
            (LIGHTING, "Lighting", 543),
            (EQ, "EQ", 691),
        ] {
            let id = if tab == DEVICE { DEVICE_TAB } else { tab };
            add(0, "BUTTON", name, WS_TABSTOP, [x, 117, 140, 46], id);
        }
        let status = add(
            0,
            "STATIC",
            "",
            0,
            [247, 592, 533, 39],
            appearance::LABEL_MUTED,
        );

        heading(&mut add, DEVICE, "Connection", [269, 201, 298, 26]);
        label(&mut add, DEVICE, "Connection mode", [269, 242, 162, 24]);
        let connection = label(&mut add, DEVICE, "Detecting…", [435, 242, 141, 24]);
        label(&mut add, DEVICE, "Status / battery", [269, 280, 162, 24]);
        let battery = label(&mut add, DEVICE, "Reading…", [435, 280, 141, 24]);
        label(&mut add, DEVICE, "Polling rate", [269, 318, 165, 24]);
        let rate = label(&mut add, DEVICE, "—", [435, 318, 141, 24]);
        heading(&mut add, DEVICE, "Receiver pairing", [269, 480, 280, 26]);
        let receiver = label(&mut add, DEVICE, "Checking receiver…", [269, 513, 304, 23]);
        let check = WS_TABSTOP | BS_AUTOCHECKBOX as u32;
        let gauge = add(
            DEVICE,
            "BUTTON",
            "Show battery gauge in tray",
            check,
            [269, 358, 308, 27],
            GAUGE,
        );
        let prompts = add(
            DEVICE,
            "BUTTON",
            "Voice prompts",
            check,
            [269, 405, 308, 27],
            VOICE_PROMPTS,
        );
        label(
            &mut add,
            DEVICE,
            "Connection and low battery alerts",
            [269, 435, 289, 24],
        );
        heading(&mut add, DEVICE, "On-device settings", [640, 201, 284, 26]);
        label(&mut add, DEVICE, "Logo brightness", [640, 241, 194, 24]);
        let primary_brightness = add(
            DEVICE,
            "msctls_trackbar32",
            "",
            WS_TABSTOP | TBS_NOTICKS,
            [635, 271, 240, 28],
            BRIGHTNESS,
        );
        let primary_percent = label(&mut add, DEVICE, "—", [886, 272, 49, 24]);
        let sleep = add(
            DEVICE,
            "BUTTON",
            "Sleep mode",
            check,
            [640, 318, 176, 27],
            SLEEP,
        );
        let mic = add(DEVICE, "BUTTON", "Hide active mic LED", check, [640, 358, 293, 27], MIC_LIGHT);
        let mic_status = label(&mut add, DEVICE, "Redline mic control off", [640, 393, 295, 24]);
        label(&mut add, DEVICE, "Redline takes mute control", [640, 417, 295, 22]);
        label(&mut add, DEVICE, "Physical mute on USB + radio", [640, 439, 295, 22]);
        let logo = add(DEVICE, "BUTTON", "Choose color", WS_TABSTOP, appearance::color_rect(640, 472), LOGO);
        label(&mut add, DEVICE, "Logo color", [793, 470, 145, 24]);
        label(&mut add, DEVICE, "Software mode", [793, 495, 145, 24]);
        let mut sliders = [null_mut(); 2];
        let mut volumes = [null_mut(); 2];
        let mut mute = [null_mut(); 2];
        for (index, (x, title, subtitle, slider, mute_id)) in [
            (
                269,
                "Playback",
                "Headset earphones",
                PLAYBACK,
                MUTE_PLAYBACK,
            ),
            (
                640,
                "Microphone",
                "Headset microphone",
                MICROPHONE,
                MUTE_MICROPHONE,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            heading(&mut add, AUDIO, title, [x, 201, 280, 26]);
            label(&mut add, AUDIO, subtitle, [x, 241, 260, 24]);
            sliders[index] = add(
                AUDIO,
                "msctls_trackbar32",
                "",
                WS_TABSTOP | TBS_NOTICKS,
                [x - 5, 279, 238, 28],
                slider,
            );
            volumes[index] = label(&mut add, AUDIO, "—", [x + 244, 280, 50, 24]);
            mute[index] = add(AUDIO, "BUTTON", "Mute", check, [x, 327, 179, 27], mute_id);
        }
        heading(&mut add, AUDIO, "Windows Sonic", [269, 371, 280, 26]);
        let spatial_action = add(
            AUDIO,
            "BUTTON",
            "Enable Sonic",
            WS_TABSTOP,
            [269, 406, 224, 32],
            WINDOWS_SONIC,
        );
        let spatial_status = label(
            &mut add,
            AUDIO,
            "Connect headset audio",
            [269, 447, 310, 25],
        );
        enabled(spatial_action, false);
        label(&mut add, AUDIO, "Mic boost", [640, 371, 170, 24]);
        let boost = add(
            AUDIO,
            "msctls_trackbar32",
            "",
            WS_TABSTOP | TBS_NOTICKS,
            [635, 406, 224, 27],
            BOOST_SLIDER,
        );
        let boost_value = label(&mut add, AUDIO, "0 dB", [872, 407, 64, 24]);
        unsafe {
            SendMessageW(boost, TBM_SETRANGEMAX, 0, 6);
            SendMessageW(
                boost,
                TBM_SETPOS,
                1,
                eq::read_boost().unwrap_or(0) as LPARAM,
            );
        }
        set_text(boost_value, &boost_label(slider_value(boost)));
        heading(&mut add, LIGHTING, "Both earcups", [269, 201, 298, 26]);
        label(&mut add, LIGHTING, "Brightness", [269, 241, 209, 24]);
        let secondary_brightness = add(
            LIGHTING,
            "msctls_trackbar32",
            "",
            WS_TABSTOP | TBS_NOTICKS,
            [264, 275, 240, 28],
            BRIGHTNESS,
        );
        let secondary_percent = label(&mut add, LIGHTING, "—", [513, 276, 50, 24]);
        heading(&mut add, LIGHTING, "Logo color", [640, 201, 298, 26]);
        let lighting_logo = add(LIGHTING, "BUTTON", "Choose color", WS_TABSTOP,
            appearance::color_rect(640, 243), LIGHTING_LOGO);
        let logo_mode = add(LIGHTING, "STATIC", "Preset only • software mode is off", 0,
            [640, 304, 302, 24], appearance::LABEL_CARD_MUTED);
        let logo_control = add(LIGHTING, "BUTTON", "Control logos and mute button",
            check, [269, 314, 306, 27], LOGO_CONTROL);
        let logo = [logo, lighting_logo];
        heading(&mut add, EQ, "Playback equalizer", [269, 201, 326, 26]);
        label(&mut add, EQ, "Preamp (dB)", [606, 203, 108, 23]);
        let eq_preamp = add(EQ, "EDIT", "", WS_TABSTOP | (ES_CENTER | ES_AUTOHSCROLL) as u32,
            [718, 199, 70, 27], EQ_PREAMP);
        let eq_check = add(EQ, "BUTTON", "Enable EQ", check, [801, 202, 137, 27], EQ_ON);
        for (index, (name, _)) in eq::PRESETS.into_iter().enumerate() {
            let widths = [76, 104, 112, 104];
            let x = 269 + widths[..index].iter().sum::<i32>() + index as i32 * 5;
            add(
                EQ,
                "BUTTON",
                name,
                WS_TABSTOP,
                [x, 247, widths[index], 32],
                EQ_PRESET + index,
            );
        }
        let autoeq = add(EQ, "COMBOBOX", "", WS_TABSTOP | CBS_DROPDOWNLIST as u32,
            [685, 247, 163, 145], EQ_AUTOEQ);
        let presets = model().map_or(&[][..], |m| m.presets.as_slice());
        enabled(autoeq, !presets.is_empty());
        for label in std::iter::once("AutoEq presets").chain(presets.iter().map(String::as_str)) {
            unsafe { SendMessageW(autoeq, CB_ADDSTRING, 0, wide(label).as_ptr() as isize) };
        }
        unsafe { SendMessageW(autoeq, CB_SETCURSEL, 0, 0) };
        add(EQ, "BUTTON", "Import EQ", WS_TABSTOP, [856, 247, 79, 32], EQ_IMPORT);
        let mut eq_sliders = [null_mut(); 10];
        let mut eq_values = [null_mut(); 10];
        let mut eq_frequency = [null_mut(); 10];
        let mut eq_filter = [null_mut(); 10];
        let centered = windows_sys::Win32::System::SystemServices::SS_CENTER
            | windows_sys::Win32::System::SystemServices::SS_CENTERIMAGE;
        for (index, title) in eq::FREQUENCIES.into_iter().enumerate() {
            let x = 269 + index as i32 * 67;
            eq_values[index] = add(
                EQ,
                "STATIC",
                "",
                centered,
                [x, 294, 55, 24],
                appearance::LABEL_CARD,
            );
            let slider = add(
                EQ,
                "msctls_trackbar32",
                "",
                WS_TABSTOP | TBS_NOTICKS | TBS_VERT,
                [x + 8, 320, 39, 121],
                EQ_BAND + index,
            );
            unsafe { SendMessageW(slider, TBM_SETRANGEMAX, 0, 24) };
            eq_sliders[index] = slider;
            eq_frequency[index] = add(
                EQ,
                "STATIC",
                title,
                centered,
                [x, 442, 55, 22],
                appearance::LABEL_CARD_MUTED,
            );
            eq_filter[index] = add(
                EQ, "STATIC", "", centered,
                [x, 465, 55, 22],
                appearance::LABEL_CARD_MUTED,
            );
        }
        label(&mut add, EQ, "Response at 48 kHz", [269, 487, 183, 17]);
        let eq_status = add(EQ, "STATIC", "", windows_sys::Win32::System::SystemServices::SS_RIGHT
            | windows_sys::Win32::System::SystemServices::SS_CENTERIMAGE,
            [456, 487, 479, 17], appearance::LABEL_CARD_MUTED);

        let brightness = [primary_brightness, secondary_brightness];
        for handle in brightness.into_iter().chain(sliders) {
            unsafe { SendMessageW(handle, TBM_SETRANGEMAX, 0, 100) };
        }

        let Preferences { gauge: show_gauge, prompts: voice_prompts, logo: color, .. } = preferences();
        set_checked(gauge, show_gauge);
        set_checked(prompts, voice_prompts);
        let logo_field = control(window, "EDIT", &crate::format_color(Some(color)), 0, [0;4], LOGO_FIELD);
        unsafe { ShowWindow(logo_field, SW_HIDE) };
        earcups::set(window, color, 100);
        let controls = Self {
            mic, mic_status, logo, logo_field, logo_mode, logo_control,
            window,
            shown_page: Cell::new(None),
            children,
            status,
            connection,
            receiver,
            battery,
            rate,
            brightness,
            brightness_value: [primary_percent, secondary_percent],
            sleep,
            gauge,
            prompts,
            sliders,
            volumes,
            mute,
            spatial_action,
            spatial_status,
            spatial: Cell::new(None),
            boost,
            boost_value,
            audio_levels: Cell::new([None; 2]),
            eq_check,
            eq_status,
            eq_sliders,
            eq_values,
            eq_frequency,
            eq_filter,
            eq_preamp,
            eq_parametric: Cell::new(None),
            present: Cell::new(device::Status::default()),
        };
        controls.update(&Report::default());
        controls.load_eq(eq::Profile::read().unwrap_or_default());
        for &(widget, _) in &controls.children {
            unsafe { ShowWindow(widget, SW_HIDE) };
        }
        controls
    }

    pub fn show(&self, root: HWND, page: usize) {
        let shown = is_page(page);
        let current = shown.then_some(page);
        let prior = self.shown_page.replace(current);
        if prior != current {
            for &(widget, tab) in &self.children {
                let on = |p| tab == 0 || tab == p;
                let visible = current.is_some_and(on);
                if prior.is_some_and(on) != visible {
                    unsafe { ShowWindow(widget, if visible { SW_SHOWNA } else { SW_HIDE }) };
                }
            }
        }
        if page == EQ && !MIC_PLAN.get().suspended {
            self.feedback("");
            eq_check::refresh(root, Some(self.eq_status));
        }
        if matches!(page, DEVICE | LIGHTING) {
            self.update_mic();
        }
        if shown && device_page(page) && FILLED_WINDOW.get() != self.window {
            self.feedback("Reading headset…");
            let _ = request(root, Request::Read);
        }
        update_timer(root);
    }

    fn feedback(&self, note: &str) {
        set_text(self.status, note);
    }

    fn battery(&self, reading: Option<device::Battery>) {
        set_text(
            self.battery,
            &reading.map_or_else(|| "Unavailable".into(), device::Battery::label),
        );
    }

    fn update(&self, state: &Report) {
        let previous = self.present.replace(state.device);
        let same_link = (previous.connected, previous.wireless)
            == (state.device.connected, state.device.wireless);
        if super::active_page() != EQ { self.feedback(&state.note); }
        self.battery(state.device.battery);
        let receiver = &state.receiver;
        set_text(
            self.receiver,
            if receiver.receiver == PairingEndpoint::Ambiguous
                || receiver.wired_headset == PairingEndpoint::Ambiguous
            {
                "Multiple matching devices."
            } else if receiver.receiver == PairingEndpoint::Verified
                && receiver.wired_headset == PairingEndpoint::Verified
            {
                "Both pairing devices verified."
            } else if state.device.wireless {
                "Paired over wireless."
            } else if state.device.connected && receiver.wired_headset == PairingEndpoint::Verified {
                "USB headset verified."
            } else if receiver.receiver == PairingEndpoint::Verified {
                "Receiver verified."
            } else if receiver.receiver == PairingEndpoint::Unverified {
                "Receiver identity unavailable."
            } else {
                "Connect the wireless receiver."
            },
        );
        set_text(
            self.connection,
            match (state.device.connected, state.device.wireless) {
                (true, true) => model().map_or("Wireless", |m| m.radio.as_str()),
                (true, false) => "USB cable",
                (false, _) => "Unavailable",
            },
        );
        set_text(
            self.rate,
            &state
                .device
                .polling_hz
                .map_or_else(|| "Unavailable".to_owned(), |rate| format!("{rate} Hz")),
        );
        let brightness = displayed(
            previous.brightness.filter(|_| same_link), state.submitted.brightness,
            slider_value(self.brightness[0]), state.device.brightness,
        );
        for (index, handle) in self.brightness.iter().copied().enumerate() {
            set_slider(handle, self.brightness_value[index], brightness);
        }
        earcups::brightness(self.window, brightness.unwrap_or(100));
        let sleep = displayed(
            previous.sleep.filter(|_| same_link).map(|value| value.0), state.submitted.sleep,
            checked(self.sleep), state.device.sleep.map(|value| value.0),
        );
        set_checked(self.sleep, sleep.unwrap_or(false));

        let old_levels = self.audio_levels.replace(state.levels);
        for (index, reported) in state.levels.iter().copied().enumerate() {
            let prior = old_levels[index].filter(|_| same_link);
            let sent = state.submitted.levels[index];
            let percent = displayed(
                prior.map(|v| v.percent), sent.and_then(|v| v.percent),
                slider_value(self.sliders[index]) as u8, reported.map(|v| v.percent),
            );
            let muted = displayed(
                prior.map(|v| v.muted), sent.and_then(|v| v.muted),
                checked(self.mute[index]), reported.map(|v| v.muted),
            );
            set_slider(self.sliders[index], self.volumes[index], percent.map(u32::from));
            set_checked(self.mute[index], muted.unwrap_or(false));
            enabled(self.mute[index], reported.is_some());
        }
        self.update_spatial(state.spatial);
        self.update_mic();
    }

    pub(super) fn update_mic(&self) {
        let active = mic_light::active();
        let state = self.present.get();
        let plan = MIC_PLAN.get();
        set_checked(self.mic, plan.hide_led);
        set_checked(self.logo_control, plan.logo_control);
        enabled(self.logo_control, !plan.suspended);
        set_text(self.logo_mode, match (mic_light::muted(), state.wireless) {
            (Some(_), true) => "Live • wireless software mode",
            (Some(_), false) => "Live • USB software mode",
            (None, _) if active => "Starting mic control…",
            _ if plan.blocked() => "Control paused • retry",
            _ if plan.wanted() => "Waiting for headset…",
            _ => "Preset only • software mode is off",
        });
        enabled(self.mic, !plan.suspended);
        enabled(self.sleep, state.sleep.is_some());
        for slider in self.brightness { enabled(slider, state.brightness.is_some()); }
        if active {
            self.refresh_mic_label(mic_light::muted());
        } else {
            set_text(self.mic_status, if !plan.wanted() {
                "Redline mic control off"
            } else if plan.blocked() {
                "Paused • reconnect or retry"
            } else if !state.connected {
                "Waiting for headset…"
            } else {
                "Waiting for mic control…"
            });
        }
    }

    fn refresh_mic_label(&self, muted: Option<bool>) {
        let label = match muted {
            None => "Starting mic control…",
            Some(true) => "Redline • muted (red)",
            Some(false) if MIC_PLAN.get().logo_control && !MIC_PLAN.get().hide_led =>
                "Redline \u{2022} active (green)",
            Some(false) => "Redline \u{2022} active (LED off)",
        };
        if text(self.mic_status) != label {
            set_text(self.mic_status, label);
            unsafe { InvalidateRect(self.mic_status, null(), 1) };
        }
        if muted.is_some() && text(self.status) == "Starting mic control…" {
            self.feedback("Mic control active.");
        }
    }

    fn update_spatial(&self, state: Option<audio::spatial::State>) {
        use audio::spatial::State;
        if self.spatial.replace(state) == state {
            return;
        }
        let (action, status) = match state {
            Some(State::Off) => ("Enable Sonic", "Spatial audio is off"),
            Some(State::Sonic) => ("Disable Sonic", "Windows Sonic is on"),
            Some(State::Other) => ("Switch to Sonic", "Another spatial format is active"),
            Some(State::WindowsSettings) => ("Sound settings", "Manage spatial audio in Windows"),
            None => ("Enable Sonic", "Connect headset audio"),
        };
        enabled(self.spatial_action, state.is_some());
        set_text(self.spatial_action, action);
        set_text(self.spatial_status, status);
    }

    pub fn slide(&self, slider: HWND) {
        if slider == self.boost {
            set_text(self.boost_value, &boost_label(slider_value(slider)));
        } else if self.brightness.contains(&slider) {
            let amount = slider_value(slider);
            earcups::brightness(self.window, amount);
            for (index, handle) in self.brightness.iter().copied().enumerate() {
                set_slider(handle, self.brightness_value[index], Some(amount));
            }
        } else if let Some(index) = self.sliders.iter().position(|&handle| handle == slider) {
            set_text(self.volumes[index], &format!("{}%", slider_value(slider)));
        } else if let Some(index) = self.eq_sliders.iter().position(|&handle| handle == slider) {
            self.eq_readout(index);
            self.update_eq_selection();
        }
    }

    fn load_eq(&self, profile: eq::Profile) {
        self.eq_parametric.set(profile.parametric);
        set_checked(self.eq_check, profile.enabled);
        let preamp = profile.parametric.map_or("Auto".into(), |curve| curve.preamp.to_string());
        set_text(self.eq_preamp, &preamp);
        enabled(self.eq_preamp, profile.parametric.is_some());
        for (index, gain) in profile.bands.into_iter().enumerate() {
            let filter = profile.parametric.and_then(|curve| curve.filters[index]);
            let (position, max, step) = if profile.parametric.is_some() {
                (filter.map_or(240, |filter| 240 - (filter.db * 10.0).round() as isize), 480, 10)
            } else {
                (12 - gain as isize, 24, 1)
            };
            let slider = self.eq_sliders[index];
            enabled(slider, profile.parametric.is_none() || filter.is_some());
            unsafe {
                SendMessageW(slider, TBM_SETRANGEMAX, 0, max);
                SendMessageW(slider, TBM_SETLINESIZE, 0, step);
                SendMessageW(slider, TBM_SETPAGESIZE, 0, step * 2);
                SendMessageW(slider, TBM_SETPOS, 1, position);
            };
            let hz = profile.parametric.map_or_else(|| eq::FREQUENCIES[index].to_owned(),
                |_| filter.map_or("—".into(), |filter| if filter.hz >= 1000.0 {
                    format!("{:.2}k", filter.hz / 1000.0)
                } else {
                    format!("{:.0} Hz", filter.hz)
                }));
            set_text(self.eq_frequency[index], &hz);
            set_text(self.eq_filter[index], &filter.map_or(String::new(), |filter| format!("{} {:.2}", filter.shape.code(), filter.q)));
            self.eq_readout(index);
        }
        self.update_eq_selection();
    }

    fn draft_eq(&self) -> eq::Profile {
        let enabled = checked(self.eq_check);
        let parametric = self.eq_parametric.get().map(|mut profile| {
            profile.enabled = enabled;
            if let Some(preamp) = crate::eq_parametric::parse_preamp(&text(self.eq_preamp)) {
                profile.preamp = preamp;
            }
            for (index, filter) in profile.filters.iter_mut().enumerate() {
                if let Some(filter) = filter {
                    let position = slider_value(self.eq_sliders[index]).min(480) as i32;
                    if position != 240 - (filter.db * 10.0).round() as i32 {
                        filter.db = (240 - position) as f32 / 10.0;
                    }
                }
            }
            profile
        });
        eq::Profile {
            enabled,
            bands: self
                .eq_sliders
                .map(|slider| 12 - slider_value(slider).min(24) as i8),
            parametric,
        }
    }

    fn eq_readout(&self, index: usize) {
        if self.eq_parametric.get().is_some() {
            let gain = self.draft_eq().parametric.and_then(|profile| profile.filters[index])
                .map_or("—".into(), |filter| format!("{:+.1} dB", filter.db));
            set_text(self.eq_values[index], &gain);
            return;
        }
        let gain = 12 - slider_value(self.eq_sliders[index]).min(24) as i8;
        let value = if gain == 0 {
            "0 dB".into()
        } else {
            format!("{gain:+} dB")
        };
        set_text(self.eq_values[index], &value);
    }

    pub fn update_eq_selection(&self) {
        let draft = self.draft_eq();
        if EQ_PREVIEW.replace(Some(draft)) == Some(draft) {
            return;
        }
        EQ_CURVE.replace(None);
        let selected = draft.parametric.is_none()
            .then(|| eq::PRESETS.iter().position(|(_, preset)| *preset == draft.bands))
            .flatten();
        let previous = CONTROLS_EQ_PRESET.replace(selected);
        if previous != selected {
            for index in [previous, selected].into_iter().flatten() {
                super::invalidate_control(self.window, EQ_PRESET + index, 0);
            }
        }
        let graph = super::panels::scale::rect(self.window, super::panels::SIDEBAR_WIDTH,
            appearance::rect(EQ_RESPONSE));
        unsafe { InvalidateRect(self.window, &graph, 0) };
    }

    pub fn command(&self, root: HWND, id: usize) {
        let result = self.perform(root, id);
        if let Err(error) = result {
            self.feedback(&error.to_string());
        }
    }

    pub fn eq_imported(&self, result: Result<Option<eq::Profile>>) {
        match result {
            Ok(Some(profile)) => {
                self.load_eq(profile);
                self.feedback("EQ preset imported. Save and apply when ready.");
            }
            Ok(None) => (),
            Err(error) => self.feedback(&error.to_string()),
        }
    }

    pub fn autoeq_selected(&self, control: HWND) {
        let selected = unsafe { SendMessageW(control, CB_GETCURSEL, 0, 0) };
        if selected < 1 {
            return;
        }
        let index = (selected - 1) as usize;
        let Some(label) = model().ok().and_then(|m| m.presets.get(index)) else {
            self.feedback("Headset preset unavailable.");
            unsafe { SendMessageW(control, CB_SETCURSEL, 0, 0) };
            return;
        };
        match eq::module_autoeq(index) {
            Ok(profile) => {
                self.load_eq(profile);
                self.feedback(&format!("{label} ready to apply."));
            }
            Err(error) => self.feedback(&error.to_string()),
        }
        unsafe { SendMessageW(control, CB_SETCURSEL, 0, 0) };
    }

    fn perform(&self, root: HWND, id: usize) -> Result<()> {
        let action = match id {
            MIC_LIGHT | LOGO_CONTROL if (id == MIC_LIGHT && super::active_page() == DEVICE)
                || (id == LOGO_CONTROL && super::active_page() == LIGHTING) => {
                let mut plan = MIC_PLAN.get();
                if plan.suspended { return Ok(()); }
                plan.logo = crate::parse_color(&text(self.logo_field))?;
                if id == MIC_LIGHT { plan.hide_led = !plan.hide_led; }
                else { plan.logo_control = !plan.logo_control; }
                plan.reset();
                MIC_PLAN.set(plan);
                let result = if plan.wanted() {
                    if mic_light::active() {
                        mic_light::hide_active(plan.hide_led);
                        mic_light::logo(plan.logo);
                    } else if !TASK.with_borrow(Option::is_some) {
                        let _ = request(root, Request::Read);
                    }
                    Ok("Save and apply to remember this choice.")
                } else {
                    mic_light::stop().map(|_| "Mic control off. Save and apply to remember.")
                };
                update_timer(root);
                self.update_mic();
                self.feedback(result?);
                return Ok(());
            }
            LOGO | LIGHTING_LOGO if matches!((id, super::active_page()), (LOGO, DEVICE) | (LIGHTING_LOGO, LIGHTING)) => {
                let original = crate::parse_color(&text(self.logo_field))?;
                let buttons = self.logo;
                let window = self.window;
                super::color_picker::open(root, self.logo_field, "Headset logo", super::color_picker::Callbacks {
                    preview: Box::new(move |color| { earcups::color(window, color); mic_light::logo(color); }),
                    finish: Box::new(move |choice| {
                        let color = choice.unwrap_or(original);
                        earcups::color(window, color);
                        change_plan(|p| p.logo = color);
                        mic_light::logo(color);
                        for button in buttons {
                            if !button.is_null() { unsafe { InvalidateRect(button, null(), 0) }; }
                        }
                    }),
                });
                return Ok(());
            }
            APPLY_EQ => {
                if self.eq_parametric.get().is_some()
                    && crate::eq_parametric::parse_preamp(&text(self.eq_preamp)).is_none()
                {
                    return Err("Enter a preamp from −24 to +24 dB.".into());
                }
                Request::Eq(self.draft_eq())
            }
            EQ_ON => {
                self.update_eq_selection();
                return Ok(());
            }
            id if (EQ_PRESET..EQ_PRESET + eq::PRESETS.len()).contains(&id) => {
                self.load_eq(eq::Profile {
                    enabled: true,
                    bands: eq::PRESETS[id - EQ_PRESET].1,
                    parametric: None,
                });
                return Ok(());
            }
            SAVE_DEVICE | SAVE_LIGHTING => {
                let present = self.present.get();
                let amount = slider_value(self.brightness[usize::from(id == SAVE_LIGHTING)]);
                let brightness = present
                    .brightness
                    .filter(|&value| value != amount)
                    .map(|_| amount);
                let sleep = if id == SAVE_DEVICE {
                    present.sleep.map(|(_, current)| (checked(self.sleep), current))
                } else {
                    None
                };
                let sleep = sleep.filter(|draft| Some(*draft) != present.sleep);
                if (brightness.is_some() || sleep.is_some()) && TASK.with_borrow(Option::is_some) {
                    return Err("Redline is still reading the headset. Try again in a moment.".into());
                }
                let stored = saved_preferences()?;
                let color = crate::parse_color(&text(self.logo_field))?;
                let plan = MIC_PLAN.get();
                let device = (id == SAVE_DEVICE).then(|| (checked(self.gauge), checked(self.prompts), plan.hide_led));
                let prefs = page_preferences(stored, color, device, plan.logo_control);
                super::profile_backup::save_headset(&prefs.encode(), prefs.logo_control)?;
                if id == SAVE_DEVICE {
                    GAUGE_ENABLED.set(prefs.gauge);
                    PROMPTS_ENABLED.set(prefs.prompts);
                    update_timer(root);
                    update_gauge(root);
                }
                if brightness.is_none() && sleep.is_none() {
                    self.feedback("Headset settings saved.");
                    super::confirm_saved(root, super::active_page());
                    return Ok(());
                }
                Request::Device { brightness, sleep }
            }
            SAVE_AUDIO => Request::Audio(
                std::array::from_fn(|index| {
                    self.audio_levels.get()[index].and_then(|previous| {
                        audio::Changes::between(
                            previous,
                            audio::Level {
                                percent: slider_value(self.sliders[index]) as u8,
                                muted: checked(self.mute[index]),
                            },
                        )
                    })
                }),
                slider_value(self.boost) as u8,
            ),
            WINDOWS_SONIC => {
                use audio::spatial::State;
                match self.spatial.get() {
                    Some(State::Sonic) => Request::Spatial(Some(false)),
                    Some(State::Off | State::Other) => Request::Spatial(Some(true)),
                    Some(State::WindowsSettings) => Request::Spatial(None),
                    None => return Ok(()),
                }
            }
            _ => return Ok(()),
        };
        request(root, action)?;
        self.feedback("Working…");
        Ok(())
    }
}

pub const DEVICE_TAB: usize = 596;

fn boost_label(step: u32) -> String {
    format!("{} dB", step * 3)
}

pub fn paint(dc: HDC, page: usize) {
    match page {
        DEVICE => {
            appearance::card(dc, [247, 187, 343, 359]);
            appearance::card(dc, [618, 187, 343, 359]);
            appearance::block(dc, [269, 397, 292, 1], appearance::OUTLINE);
            appearance::block(dc, [640, 452, 294, 1], appearance::OUTLINE);
        }
        AUDIO => {
            appearance::card(dc, [247, 187, 343, 301]);
            appearance::card(dc, [618, 187, 343, 325]);
        }
        LIGHTING => {
            appearance::card(dc, [247, 187, 343, 175]);
            appearance::card(dc, [618, 187, 343, 175]);
            earcups::paint(dc);
        }
        EQ => {
            appearance::card(dc, [247, 187, 714, 394]);
            paint_eq_response(dc);
        }
        _ => {}
    }
}

fn paint_eq_response(dc: HDC) {
    let [x, y, width, height] = EQ_RESPONSE;
    appearance::beveled(dc, EQ_RESPONSE, appearance::FIELD, appearance::OUTLINE, 6);
    let plot_height = height - 18;
    let axis_y = y + plot_height / 2;
    appearance::block(dc, [x + 9, axis_y, width - 18, 1], appearance::OUTLINE);
    for (index, value) in [(0, "20 Hz"), (1, "200 Hz"), (2, "2 kHz"), (3, "20 kHz")] {
        let marker = x + 9 + (width - 18) * index / 3;
        appearance::block(dc, [marker, y + 5, 1, plot_height - 6], appearance::OUTLINE);
        let align = match index { 0 => DT_LEFT, 3 => DT_RIGHT, _ => DT_CENTER };
        super::panels::scale::paint_text(
            dc, [(marker - 40).clamp(x + 6, x + width - 86), y + plot_height, 80, 16],
            appearance::font_for("STATIC", appearance::LABEL_MUTED),
            |bounds, font| appearance::draw_text(dc, bounds, value, appearance::MUTED, font, align | DT_SINGLELINE),
        );
    }
    let Some(profile) = EQ_PREVIEW.get() else { return };
    let points: [POINT; 81] = EQ_CURVE.with_borrow_mut(|cache| {
        let response = cache.get_or_insert_with(|| {
            let frequencies = std::array::from_fn(|i| 20.0 * 1000.0_f64.powf(i as f64 / 80.0));
            Box::new(crate::eq_dsp::response(profile.playback(), 48_000.0, frequencies))
        });
        std::array::from_fn(|i| POINT {
            x: x + 9 + (width - 18) * i as i32 / 80,
            y: axis_y - (response[i].clamp(-24.0, 24.0) * f64::from(plot_height - 10) / 48.0).round() as i32,
        })
    });
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, appearance::ACCENT);
        let previous = SelectObject(dc, pen);
        Polyline(dc, points.as_ptr(), points.len() as i32);
        SelectObject(dc, previous);
        DeleteObject(pen);
    }
}

pub fn nav_icon(dc: HDC, ink: u32, x: i32) {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let pen = CreatePen(PS_SOLID, 2, ink);
        let old = SelectObject(dc, pen);
        Arc(dc, x + 12, 10, x + 32, 31, x + 31, 21, x + 12, 21);
        SelectObject(dc, old);
        DeleteObject(pen);
    }
    appearance::rounded(
        dc,
        RECT {
            left: x + 11,
            top: 20,
            right: x + 16,
            bottom: 29,
        },
        ink,
        None,
        3,
    );
    appearance::rounded(
        dc,
        RECT {
            left: x + 28,
            top: 20,
            right: x + 33,
            bottom: 29,
        },
        ink,
        None,
        3,
    );
    appearance::block(dc, [x + 23, 29, 8, 2], ink);
}

fn checked(handle: HWND) -> bool {
    unsafe { SendMessageW(handle, BM_GETCHECK, 0, 0) == 1 }
}

fn set_checked(handle: HWND, value: bool) {
    unsafe {
        SendMessageW(handle, BM_SETCHECK, usize::from(value), 0);
    }
}

fn enabled(handle: HWND, value: bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    unsafe {
        EnableWindow(handle, i32::from(value));
    }
}

fn slider_value(slider: HWND) -> u32 {
    unsafe { SendMessageW(slider, TBM_GETPOS, 0, 0) as u32 }
}

fn set_slider(slider: HWND, label: HWND, value: Option<u32>) {
    let available = unsafe { GetWindowLongW(slider, GWL_STYLE) } as u32 & WS_DISABLED == 0;
    if available != value.is_some() {
        enabled(slider, value.is_some());
    }
    if slider_value(slider) != value.unwrap_or(0) {
        unsafe { SendMessageW(slider, TBM_SETPOS, 1, value.unwrap_or(0) as LPARAM) };
    }
    let display = value.map_or_else(|| "\u{2014}".into(), |amount| format!("{amount}%"));
    if text(label) != display {
        set_text(label, &display);
    }
}

#[test]
fn pending_save_only_survives_non_edit_notifications() {
    for id in [GAUGE, VOICE_PROMPTS, MUTE_MICROPHONE, EQ_ON, EQ_PRESET, SLEEP] {
        assert!(edit_notification(WM_COMMAND, id, 1));
        assert!(!edit_notification(WM_COMMAND, id | ((BN_SETFOCUS as usize) << 16), 1));
    }
    assert!(edit_notification(WM_HSCROLL, 0, 1));
    assert!(edit_notification(WM_VSCROLL, 0, 1));
    assert!(!edit_notification(WM_COMMAND, SAVE_DEVICE, 0));
    assert!(!edit_notification(WM_COMMAND, SAVE_AUDIO, 0));
    assert!(!edit_notification(WM_COMMAND, APPLY_EQ, 0));
}

#[test]
fn a_late_audio_report_cannot_undo_a_live_mute() {
    let mut report = Some(audio::Level { percent: 40, muted: false });
    reconcile_mic(&mut report, Some(true));
    let baseline = report.unwrap();
    assert!(baseline.muted);
    let volume = audio::Level { percent: 55, ..baseline };
    assert!(audio::Changes::between(baseline, volume).unwrap().muted.is_none());
    reconcile_mic(&mut report, None);
    assert_eq!(report, Some(baseline));
}

#[test]
fn refresh_preserves_only_unsaved_headset_fields() {
    assert_eq!(displayed(Some(60), None, 40, Some(65)), Some(40));
    assert_eq!(displayed(Some(false), None, false, Some(true)), Some(true));
    assert_eq!(displayed(Some(true), None, false, Some(true)), Some(false));
    assert_eq!(displayed(Some(60), None, 40, None), None);
    assert_eq!(displayed(None, None, 40, Some(85)), Some(85));
}

#[test]
fn save_reply_accepts_rounding_but_preserves_newer_headset_edits() {
    assert_eq!(displayed(Some(60), Some(40), 40, Some(41)), Some(41));
    assert_eq!(displayed(Some(60), Some(40), 55, Some(41)), Some(55));
    assert_eq!(displayed(Some(60), Some(40), 60, Some(41)), Some(60));
    assert_eq!(displayed(Some(true), Some(false), true, Some(false)), Some(true));
}

#[cfg(test)]
#[test]
#[ignore = "uses the local headset, sends only read requests"]
fn read_connected_headset() {
    let report = collect();
    eprintln!(
        "Headset: {:?}; audio: {:?}; {}",
        report.device, report.levels, report.note
    );
    eprintln!(
        "Receiver: {}; wired headset: {}",
        report.receiver.receiver.label(),
        report.receiver.wired_headset.label()
    );
    assert!(report.device.connected);
    assert!(report.device.battery.is_some());
    assert!(report.levels.iter().all(Option::is_some));
    assert!(audio::is_guid(&audio::endpoint_guid(false).unwrap()));
    assert!(audio::is_guid(&audio::endpoint_guid(true).unwrap()));
}

#[cfg(test)]
#[test]
fn headset_controls_stay_aligned_across_resizes() {
    use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*};
    unsafe {
        let root = CreateWindowExW(
            0,
            windows_sys::core::w!("STATIC"),
            null(),
            WS_POPUP,
            -16000,
            -16000,
            704,
            510,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!root.is_null());
        let window = super::panels::create_dashboard(root).unwrap();
        let controls = Controls::new(window);
        controls.update(&Report {
            submitted: Submitted::default(),
            device: device::Status {
                connected: true,
                wireless: true,
                battery: Some(device::Battery {
                    percent: 100,
                    charging: true,
                    wireless: true,
                }),
                polling_hz: Some(1000),
                brightness: Some(100),
                sleep: Some((true, 30)),
            },
            levels: [Some(audio::Level {
                percent: 100,
                muted: false,
            }); 2],
            spatial: Some(audio::spatial::State::Sonic),
            note: "Headset settings applied.".into(),
            receiver: device::ReceiverStatus::default(),
            receiver_missing: false,
        });
        FILLED_WINDOW.set(window);
        super::panels::scale::capture_children(window);
        for tab in [DEVICE, AUDIO, LIGHTING, EQ] {
            super::ACTIVE_PAGE.set(tab);
            super::panels::show(root, tab, [225, 36, 49]).unwrap();
            super::panels::layout(root, tab);
            controls.show(root, tab);
            if tab == DEVICE {
                let (_send, receive) = mpsc::channel();
                TASK.replace(Some(HeadsetTask::new(receive)));
                controls.command(root, MIC_LIGHT);
                assert!(checked(controls.mic));
                assert!(!mic_light::active());
                controls.command(root, MIC_LIGHT);
                assert!(!checked(controls.mic));
                assert!(!MIC_PLAN.get().wanted());
                TASK.take();
                change_plan(|p| p.hide_led = true);
                controls.update(&Report::default());
                assert!(checked(controls.mic));
                assert_eq!(text(controls.mic_status), "Waiting for headset…");
                controls.update(&Report {
                    device: device::Status { connected: true, wireless: false, ..Default::default() },
                    ..Default::default()
                });
                assert_eq!(text(controls.mic_status), "Waiting for mic control…");
                controls.command(root, MIC_LIGHT);
                assert!(!checked(controls.mic));
                controls.feedback("Starting mic control…");
                controls.refresh_mic_label(None);
                assert_eq!(text(controls.mic_status), "Starting mic control…");
                controls.refresh_mic_label(Some(false));
                assert_eq!(text(controls.mic_status), "Redline • active (LED off)");
                assert_eq!(text(controls.status), "Mic control active.");
                controls.feedback("Settings saved.");
                controls.refresh_mic_label(Some(true));
                assert_eq!(text(controls.mic_status), "Redline • muted (red)");
                assert_eq!(text(controls.status), "Settings saved.");
                controls.update_mic();
                assert_eq!(text(controls.mic_status), "Redline mic control off");
                controls.feedback("");
            }
            if tab == LIGHTING {
                let (_send, receive) = mpsc::channel();
                TASK.replace(Some(HeadsetTask::new(receive)));
                controls.command(root, LOGO_CONTROL);
                assert!(checked(controls.logo_control) && !checked(controls.mic));
                assert!(MIC_PLAN.get().wanted());
                controls.command(root, LOGO_CONTROL);
                assert!(!MIC_PLAN.get().wanted());
                TASK.take();
            }
            if tab == AUDIO {
                use audio::spatial::State;
                for (state, label) in [
                    (Some(State::Off), "Enable Sonic"),
                    (Some(State::Other), "Switch to Sonic"),
                    (Some(State::WindowsSettings), "Sound settings"),
                    (None, "Enable Sonic"),
                    (Some(State::Sonic), "Disable Sonic"),
                ] {
                    controls.update_spatial(state);
                    assert_eq!(text(controls.spatial_action), label);
                    assert!(!text(controls.spatial_status).is_empty());
                    assert_eq!(GetWindowLongW(controls.spatial_action, GWL_STYLE) as u32 & WS_DISABLED == 0, state.is_some());
                }
            }
            let dc = GetDC(window);
            if tab == EQ {
                controls.feedback("EQ preset imported. Save and apply when ready.");
                controls.update(&Report { note: "Late audio read".to_string(), ..Report::default() });
                let deadline = Instant::now() + std::time::Duration::from_secs(3);
                while text(controls.eq_status) == "Checking playback…" && Instant::now() < deadline {
                    complete(root, Some(&controls));
                    std::thread::yield_now();
                }
                assert_eq!(text(controls.eq_status), "Wireless · EQ not linked    /    USB · preset linked");
                set_text(controls.eq_status, &format!("Wireless + USB · {}", eq::SETUP_REQUIRED));
                assert_eq!(text(controls.status), "EQ preset imported. Save and apply when ready.");
                controls.feedback("");
                let memory = CreateCompatibleDC(dc);
                let bitmap = CreateCompatibleBitmap(dc, 1000, 600);
                let old = SelectObject(memory, bitmap);
                paint_eq_response(memory);
                assert!(EQ_CURVE.with_borrow(Option::is_some));
                SelectObject(memory, old);
                DeleteObject(bitmap);
                DeleteDC(memory);
            }
            ReleaseDC(window, dc);
            for (width, height) in [(704, 510), (860, 540), (960, 720), (1280, 720),
                (1920, 1080), (1440, 510), (704, 940), (704, 510)] {
                SetWindowPos(root, null_mut(), 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                super::panels::layout(root, tab);
                for (index, button) in controls.logo.into_iter().enumerate() {
                    assert_eq!(GetWindowLongW(button, GWL_STYLE) as u32 & WS_VISIBLE != 0, tab == [DEVICE, LIGHTING][index]);
                    let mut rect = RECT::default();
                    GetClientRect(button, &mut rect);
                    let pct = super::panels::scale::percent(window);
                    assert_eq!([rect.right, rect.bottom], [140, 46].map(|v| (v * pct + 50) / 100));
                }
                let mut view = RECT::default();
                GetClientRect(window, &mut view);
                let dc = GetDC(window);
                let mut rectangles: Vec<(RECT, String)> = Vec::new();
                for &(widget, page) in &controls.children {
                    let visible = GetWindowLongW(widget, GWL_STYLE) as u32 & WS_VISIBLE != 0;
                    assert_eq!(visible, page == 0 || page == tab);
                    if !visible {
                        continue;
                    }
                    let mut rect = RECT::default();
                    GetWindowRect(widget, &mut rect);
                    MapWindowPoints(
                        null_mut(),
                        window,
                        (&mut rect as *mut RECT).cast::<POINT>(),
                        2,
                    );
                    let value = text(widget);
                    for (other, caption) in &rectangles {
                        let dx = rect.right.min(other.right) - rect.left.max(other.left);
                        let dy = rect.bottom.min(other.bottom) - rect.top.max(other.top);
                        assert!(dx <= 1 || dy <= 1, "{width}x{height} page {tab} overlap {caption} and {value} by {dx}x{dy}");
                    }
                    rectangles.push((rect, value.clone()));
                    assert!(
                        rect.left >= 0
                            && rect.right <= view.right
                            && rect.top >= 0
                            && rect.bottom <= view.bottom,
                        "{value} is outside its page"
                    );
                    if value.is_empty() {
                        continue;
                    }
                    let old = SelectObject(dc, SendMessageW(widget, WM_GETFONT, 0, 0) as HFONT);
                    let value = wide(&value);
                    let mut size = Default::default();
                    GetTextExtentPoint32W(dc, value.as_ptr(), (value.len() - 1) as i32, &mut size);
                    SelectObject(dc, old);
                    let is_check = [controls.mic, controls.sleep, controls.gauge, controls.prompts, controls.logo_control, controls.eq_check].contains(&widget) || controls.mute.contains(&widget);
                    let inset = if is_check { 24 } else { 4 };
                    assert!(
                        size.cx + inset <= rect.right - rect.left,
                        "{width}x{height} clips {}: needs {} px, has {} px",
                        text(widget), size.cx + inset, rect.right - rect.left
                    );
                }
                ReleaseDC(window, dc);
            }
        }
        controls.command(root, EQ_PRESET + 1);
        assert_eq!(controls.draft_eq().bands, eq::PRESETS[1].1);
        assert!(EQ_CURVE.with_borrow(Option::is_none));
        SendMessageW(controls.eq_sliders[0], TBM_SETPOS, 1, 0);
        controls.slide(controls.eq_sliders[0]);
        assert_eq!(controls.draft_eq().bands[0], 12);
        assert_eq!(text(controls.eq_values[0]), "+12 dB");
        super::ACTIVE_PAGE.set(super::LIGHTING);
        close_editor(root);
        stop(root);
        DestroyWindow(root);
    }
}
