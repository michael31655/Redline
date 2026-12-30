mod sensors;
mod startup;
#[path = "../../hardware/cooling_plan.rs"]
mod plan_format;
use plan_format::{plan_values, validate_plan, Plan};
use super::{appearance, text, HWND};
use sensors::Source;
pub use sensors::Controller;
pub use sensors::PumpLighting;
pub use sensors::{pump_hardware, pump_result, set_pump_frame};
pub(super) use startup::{complete as complete_startup, request as request_startup, READY as STARTUP_READY};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    sync::mpsc::{self, TryRecvError},
    time::Instant,
};
use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const TIMER: usize = 944;
pub const SESSION_TIMER: usize = 949;
pub const DESIGN_WIDTH: i32 = 800;
pub const DESIGN_HEIGHT: i32 = 737;
pub(crate) const SAVE: usize = 512;
const PLAN_FILE: &str = "cooling-plans.txt";

thread_local! {
    static WAITING: RefCell<Option<(Controller, Plan)>> = const { RefCell::new(None) };
    static RETURNING: Cell<bool> = const { Cell::new(false) };
    static FIRST_UPDATE: RefCell<FirstUpdate> = const { RefCell::new(FirstUpdate::Idle) };
}

enum FirstUpdate {
    Idle,
    Waiting,
    Displayed,
    Confirmed(Instant, sensors::Sample),
}

impl FirstUpdate {
    fn confirm(&mut self, read: impl FnOnce() -> Option<sensors::Reading>) -> bool {
        match self {
            Self::Displayed => *self = Self::Idle,
            Self::Waiting => {
                let Some(Ok(sample)) = read() else { return false };
                *self = Self::Confirmed(Instant::now(), sample);
            }
            _ => return false,
        }
        true
    }

    fn display(&mut self, latest: Option<sensors::Reading>) -> Option<sensors::Reading> {
        if let Self::Confirmed(time, sample) = *self {
            *self = Self::Idle;
            return latest.or_else(|| (time.elapsed().as_secs() < 2).then_some(Ok(sample)));
        }
        if matches!(self, Self::Waiting) && matches!(latest, Some(Ok(_))) {
            *self = Self::Displayed;
        }
        latest
    }
}

pub fn waiting() -> bool {
    WAITING.with_borrow(Option::is_some)
}

pub fn snapshot_pending() -> bool {
    sensors::snapshot_pending()
}

pub fn reap_snapshot(wait: bool) {
    if waiting() { return; }
    if let Some(Err(error)) = sensors::collect_snapshot(wait) {
        crate::settings::log("cooling-snapshot", &error);
    }
}

pub fn stop_control() {
    startup::cancel();
    WAITING.take();
    RETURNING.set(false);
    FIRST_UPDATE.replace(FirstUpdate::Idle);
    reap_snapshot(true);
    if let Err(error) = sensors::stop() {
        crate::settings::log("cooling-stop", &error.to_string());
    }
}

fn after_snapshot(snapshot: sensors::AttachmentReading, start: impl FnOnce() -> crate::Result<()>) -> crate::Result<()> {
    if snapshot?.owner != sensors::Owner::Restored {
        return Err("Firmware return was not confirmed after the sensor read.".into());
    }
    start()
}

pub fn plan_message() -> &'static str {
    if waiting() {
        "Plan saved. Finishing sensor read…"
    } else if FIRST_UPDATE.with_borrow(|first| matches!(first, FirstUpdate::Waiting)) {
        "Plan saved. Waiting for controller…"
    } else {
        "Plan saved. Update sent to the cooling worker."
    }
}

pub fn poll_session(window: HWND) -> Option<String> {
    if waiting() {
        let snapshot = sensors::collect_snapshot(false)?;
        let (controller, plan) = WAITING.take()?;
        let result = after_snapshot(snapshot, || begin_session(window, &controller, plan));
        return Some(match result {
            Ok(()) => "Starting saved cooling plan…".into(),
            Err(error) => {
                startup::session_stopped();
                crate::settings::log("cooling-start", &error.to_string());
                format!("Cooling plan did not start. {error}")
            }
        });
    }
    if !sensors::finished() {
        if !RETURNING.get() && FIRST_UPDATE.with_borrow_mut(|first| first.confirm(sensors::latest)) {
            startup::observe();
            return Some("Controller confirmed the first fan update.".into());
        }
        return None;
    }
    FIRST_UPDATE.replace(FirstUpdate::Idle);
    let requested = RETURNING.replace(false);
    let message = match sensors::stop() {
        Ok(()) if requested => "Firmware control restored.".into(),
        Ok(()) => "Fan control stopped.".into(),
        Err(error) => error.to_string(),
    };
    startup::session_stopped();
    crate::settings::log("cooling-stop", &message);
    Some(message)
}

pub(crate) fn check_firmware(read_curves: bool) -> crate::Result<()> {
    let mut controllers = sensors::detect(crate::hardware::Device::Cooling)?
        .into_iter().filter_map(|source| source.controller.filter(|controller| controller.pump));
    let controller = controllers.next().ok_or("No supported liquid cooler detected.")?;
    if controllers.next().is_some() {
        return Err("Multiple cooling controllers detected. This probe needs one supported cooler.".into());
    }
    let table = controller.firmware_fan_table()?;
    println!("Commander firmware {}.{}.{}", table[0], table[1], table[2]);
    println!("Firmware mode by output (pump, then fans 1–6): {:?}", &table[3..10]);
    let duty: [u16; 7] = std::array::from_fn(|index| {
        u16::from_le_bytes([table[10 + 2 * index], table[11 + 2 * index]])
    });
    println!("Fixed duty table by output (stored values): {duty:?}");
    if read_curves {
        let curves = controller.firmware_curve_reports()?;
        for packet in curves.as_chunks::<216>().0 {
            let address = packet[0];
            let kind = [packet[1], packet[2]];
            if kind == [u8::MAX; 2] {
                println!("Firmware curve selector {address:#04x}: read rejected or incomplete.");
                continue;
            }
            let count = usize::from(u16::from_le_bytes([packet[3], packet[4]]));
            let data = packet.get(5..5 + count).ok_or("Invalid firmware curve report length.")?;
            println!("Firmware curve selector {address:#04x}: type {kind:02x?}, {count} bytes.");
            if let Some((ports, records)) = data.split_first() {
                println!("  Port count {ports}; first record header {:02x?}; bytes with data {}.",
                    &records[..records.len().min(10)], records.iter().filter(|&&value| value != 0).count());
                if *ports == 7 && records.len() == 7 * 30 {
                    let headings: Vec<_> = records.as_chunks::<30>().0.iter().map(|record| [record[0], record[1]]).collect();
                    println!("  Fixed-stride record headers (sensor and point count): {headings:?}");
                }
            }
        }
    }
    println!("Firmware control restored. No settings were written.");
    Ok(())
}

pub fn controls_fans() -> bool {
    sensors::active()
}

pub const LIGHTING_FILE: &str = "cooler-lighting.txt";

fn begin_session(window: HWND, controller: &Controller, plan: Plan) -> crate::Result<()> {
    if RETURNING.get() {
        return Err("Wait for firmware control to return before applying a plan.".into());
    }
    if snapshot_pending() {
        if unsafe { SetTimer(window, SESSION_TIMER, 100, None) } == 0 {
            return Err("Could not schedule cooling after the sensor read.".into());
        }
        WAITING.replace(Some((controller.clone(), plan)));
        return Ok(());
    }
    let aio = crate::hardware::aio::manifest().ok();
    let pump_enabled = aio.is_some();
    let frame = aio.as_ref()
        .and_then(|manifest| super::led_pages::load_pump(&manifest.model).ok())
        .unwrap_or_default();
    let color = aio.filter(|manifest| manifest.model.accepts_legacy)
        .and_then(|_| saved_color())
        .map(|color| crate::dim_color(color, crate::lighting_brightness()));
    if unsafe { SetTimer(window, SESSION_TIMER, 1_000, None) } == 0 {
        return Err("Could not schedule cooling supervision.".into());
    }
    sensors::start(controller, plan_values(plan), pump_enabled, &frame, color)?;
    FIRST_UPDATE.replace(FirstUpdate::Waiting);
    Ok(())
}

pub fn saved_color() -> Option<crate::Color> {
    if !crate::hardware::Device::Pump.enabled() {
        return None;
    }
    crate::profile_path().ok()
        .and_then(|path| crate::settings::read_setting(path.with_file_name(LIGHTING_FILE)).ok())
        .and_then(|hex| crate::parse_color(hex.trim()).ok())
}

pub fn refresh_color(game_color: Option<crate::Color>) {
    if !sensors::active() {
        return;
    }
    let color = crate::hardware::aio::manifest().ok()
        .filter(|manifest| manifest.model.accepts_legacy)
        .and_then(|_| saved_color())
        .map(|base| crate::dim_color(game_color.unwrap_or(base), crate::lighting_brightness()));
    sensors::set_color(color);
}

fn plan_from_values(values: &[u16]) -> crate::Result<Plan> {
    let plan = Plan::from_values(values)?;
    validate_plan(plan)?;
    Ok(plan)
}

pub(super) fn exported_plan(bytes: &[u8]) -> crate::Result<[u16; 14]> {
    let plan = Plan::from_bytes(bytes)?;
    validate_plan(plan)?;
    Ok(plan_values(plan))
}

fn load_plans() -> BTreeMap<String, Plan> {
    let Ok(path) = crate::profile_path() else {
        return BTreeMap::new();
    };
    checked_plans(crate::settings::read_setting(path.with_file_name(PLAN_FILE))).unwrap_or_default()
}

fn checked_plans(file: std::io::Result<String>) -> crate::Result<BTreeMap<String, Plan>> {
    let text = match file {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        Err(e) => return Err(e.into()),
    };
    let plans = parse_plans(&text);
    if plans.len() != text.lines().count() {
        return Err("The saved cooling plans contain an invalid or duplicate entry. Load a valid cooling preset before saving.".into());
    }
    Ok(plans)
}

fn encode_plans(plans: &BTreeMap<String, Plan>) -> String {
    plans.iter().map(|(key, plan)| {
        let values = plan_values(*plan).into_iter().map(|value| value.to_string()).collect::<Vec<_>>();
        format!("{key}\t{}", values.join(","))
    }).collect::<Vec<_>>().join("\n")
}

pub(super) fn valid_plans(file: &str) -> bool {
    parse_plans(file).len() == file.lines().count()
}

fn parse_plans(file: &str) -> BTreeMap<String, Plan> {
    file.lines()
        .filter_map(|line| {
            let (key, fields) = line.split_once('\t')?;
            let values = fields
                .split(',')
                .map(str::parse)
                .collect::<Result<Vec<u16>, _>>()
                .ok()?;
            let plan = plan_from_values(&values).ok()?;
            (!key.is_empty()).then(|| (key.to_owned(), plan))
        })
        .collect()
}

type Discovery = Result<Vec<Source>, String>;

pub fn detect_pump_lighting() -> std::result::Result<PumpLighting, String> {
    use crate::hardware::{aio, Device};
    aio::manifest().map_err(|error| error.to_string())?;
    let mut controllers = sensors::detect(Device::Pump)
        .map_err(|error| error.to_string())?
        .into_iter()
        .filter_map(|source| source.controller)
        .filter(|controller| controller.pump);
    let controller = controllers.next().ok_or("No supported cooler detected.")?;
    if controllers.next().is_some() {
        return Err("Multiple coolers are connected. Pump lighting needs a controller selection.".into());
    }
    controller.pump_lighting().map_err(|error| error.to_string())
}

#[cfg(test)]
#[test]
#[ignore = "queries the local cooler without switching modes or writing lighting"]
fn read_connected_pump_lighting() -> crate::Result<()> {
    println!("Pump topology: {:?}", detect_pump_lighting()?);
    Ok(())
}

pub struct Controls {
    window: HWND,
    monitor: RefCell<Option<sensors::Monitor>>,
    sensor_status: RefCell<String>,
    latest: Cell<Option<(Instant, sensors::Sample)>>,
    loaded: Cell<bool>,
    plans: RefCell<BTreeMap<String, Plan>>,
    key: RefCell<Option<String>>,
    source: RefCell<Option<Source>>,
    scan: RefCell<Option<mpsc::Receiver<Discovery>>>,
    scan_error: RefCell<Option<String>>,
}

impl Controls {
    pub fn new(window: HWND) -> Self {
        Self {
            window,
            monitor: RefCell::default(),
            sensor_status: RefCell::default(),
            latest: Cell::default(),
            loaded: Cell::default(),
            plans: RefCell::default(),
            key: RefCell::default(),
            source: RefCell::default(),
            scan: RefCell::default(),
            scan_error: RefCell::default(),
        }
    }

    pub fn load_saved_plans(&self) {
        if !self.loaded.replace(true) {
            self.plans.replace(load_plans());
        }
    }

    pub fn hide(&self) {
        unsafe { KillTimer(self.window, TIMER) };
        self.pause_monitor();
        self.scan.take();
        self.latest.take();
    }

    fn start_monitor(&self) {
        self.hide();
        let Some(controller) = self.controller() else {
            self.set_sensor_status("Live sensors unavailable on this controller.");
            return;
        };
        let active = sensors::matches(&controller);
        self.set_sensor_status(if active { "Redline fan control" } else { "Reading sensors…" });
        if !active && !waiting() {
            self.monitor.replace(Some(controller.monitor()));
        }
        unsafe { SetTimer(self.window, TIMER, 400, None) };
    }

    fn set_sensor_status(&self, message: &str) {
        let mut status = self.sensor_status.borrow_mut();
        if status.as_str() != message {
            status.clear();
            status.push_str(message);
        }
    }

    fn pause_monitor(&self) {
        self.monitor.replace(None);
    }

    pub fn changed_status(&self, previous: &str) -> Option<String> {
        let status = self.sensor_status.borrow();
        (!status.is_empty() && status.as_str() != previous).then(|| status.clone())
    }

    fn record_sample(&self, sample: sensors::Sample) {
        self.latest.set(Some((Instant::now(), sample)));
    }

    pub fn tick(&self) {
        let root = unsafe { GetAncestor(self.window, GA_ROOT) };
        if super::active_page() != super::COOLING || unsafe { IsIconic(root) != 0 || IsWindowVisible(root) == 0 } {
            self.pause_monitor();
            reap_snapshot(false);
            return;
        }
        if !self.hub_present() {
            self.detect_async();
            return;
        }
        if waiting() || RETURNING.get() || sensors::finished() {
            return;
        }
        if let Some(snapshot) = sensors::collect_snapshot(false) {
            match snapshot {
                Err(error) => self.set_sensor_status(&error),
                Ok(snapshot) => {
                    if let Some(sample) = snapshot.sample {
                        self.record_sample(sample);
                    }
                    self.set_sensor_status(if snapshot.owner == sensors::Owner::Restored {
                        "Firmware control · automatic readings"
                    } else {
                        "Software control · live readings"
                    });
                }
            }
            return;
        }
        if snapshot_pending() {
            return;
        }
        if sensors::active() && self.monitor.borrow().is_some() {
            self.pause_monitor();
        }
        if self.monitor.borrow().is_none() && !sensors::active() && self.controller().is_some() {
            self.start_monitor();
        }
        let monitor = self.monitor.borrow();
        if let Some(source) = monitor.as_ref() {
            match source.readings.try_recv() {
                Ok(Ok(snapshot)) => {
                    if let Some(sample) = snapshot.sample {
                        self.record_sample(sample);
                        self.set_sensor_status("Software control · live readings");
                    } else if let Some(controller) = self.controller().filter(|device| device.pump) {
                        match sensors::start_snapshot(controller) {
                            Ok(()) => {
                                unsafe { SetTimer(root, SESSION_TIMER, 1000, None) };
                                if self.latest.get().is_none() {
                                    self.set_sensor_status("Reading sensors…");
                                }
                            }
                            Err(error) => self.set_sensor_status(&error.to_string()),
                        }
                    } else {
                        self.set_sensor_status("Live readings are unavailable in firmware mode on this controller.");
                    }
                }
                Ok(Err(error)) => self.set_sensor_status(&error),
                Err(TryRecvError::Disconnected) => {
                    drop(monitor);
                    self.detect_async();
                }
                Err(TryRecvError::Empty) => {}
            }
        } else if self.controller().as_ref().is_some_and(sensors::matches) {
            let Some(reading) = FIRST_UPDATE.with_borrow_mut(|first| first.display(sensors::latest())) else {
                return;
            };
            match reading {
                Ok(sample) => {
                    self.record_sample(sample);
                    self.set_sensor_status("Redline fan control · live readings");
                }
                Err(error) => self.set_sensor_status(&error),
            }
        }
    }

    fn use_firmware(&self) -> crate::Result<&'static str> {
        startup::prefer_firmware();
        if WAITING.take().is_some() {
            return Ok("Queued cooling plan cancelled. Finishing sensor read…");
        }
        if !self.controller().as_ref().is_some_and(sensors::matches) {
            return Err("The selected controller has no Redline fan session.".into());
        }
        if !RETURNING.get() {
            let root = unsafe { GetAncestor(self.window, GA_ROOT) };
            if unsafe { SetTimer(root, SESSION_TIMER, 100, None) } == 0 {
                return Err("Could not schedule firmware verification.".into());
            }
            if sensors::request_stop().is_err() {
                FIRST_UPDATE.replace(FirstUpdate::Idle);
                sensors::stop()?;
                self.start_monitor();
                return Ok("Firmware control restored.");
            }
            RETURNING.set(true);
        }
        Ok("Returning control to firmware…")
    }

    pub fn transition(&self) {
        if super::active_page() == super::COOLING && self.hub_present() && !sensors::active() {
            self.start_monitor();
        }
    }

    fn apply_plan(&self, plan: Plan) -> crate::Result<bool> {
        let Some(controller) = self.controller().filter(|controller| controller.pump) else {
            return Ok(false);
        };
        if RETURNING.get() {
            return Err("Wait for firmware control to return before applying a plan.".into());
        }
        if sensors::matches(&controller) {
            sensors::update_plan(&controller, plan_values(plan))?;
        } else {
            startup::prefer_firmware();
            let root = unsafe { GetAncestor(self.window, GA_ROOT) };
            begin_session(root, &controller, plan)?;
            startup::prefer_redline();
            self.start_monitor();
        }
        Ok(true)
    }

    pub fn detect_async(&self) {
        if self.scan.borrow().is_some() {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        let worker = std::thread::Builder::new().name("redline-cooling-scan".into()).spawn(move || {
            let result = sensors::detect(crate::hardware::Device::Cooling)
                .map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        if let Err(error) = worker {
            self.scan_error.replace(Some(error.to_string()));
            return;
        }
        self.scan.replace(Some(receiver));
    }

    fn take_scan(&self) -> Option<Discovery> {
        let mut scan = self.scan.borrow_mut();
        let result = match scan.as_ref()?.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Cooling detection stopped unexpectedly.".into()),
        };
        scan.take();
        Some(result)
    }

    pub fn apply_scan(&self) -> bool {
        let Some(result) = self.take_scan() else { return false };
        self.select_source(result);
        if self.hub_present() {
            self.start_monitor();
        } else {
            self.hide();
            unsafe { SetTimer(self.window, TIMER, 2_000, None) };
        }
        true
    }

    fn select_source(&self, result: Discovery) {
        let selected = match result {
            Ok(sources) => {
                let key = self.key.borrow();
                let found = sources.into_iter().find(|source| {
                    key.as_ref().is_none_or(|expected| source.key == *expected)
                });
                self.scan_error.replace(found.is_none().then(|| {
                    if key.is_some() {
                        "Controller disconnected. Reconnect it or reopen the editor to switch controllers."
                    } else {
                        "No supported USB fan controller detected."
                    }.to_owned()
                }));
                found
            }
            Err(error) => {
                self.scan_error.replace(Some(error));
                None
            }
        };
        if let Some(source) = &selected {
            self.key.replace(Some(source.key.clone()));
        }
        self.source.replace(selected);
    }

    pub fn hub_present(&self) -> bool {
        self.source.borrow().is_some()
    }

    pub fn scan_error(&self) -> Option<String> {
        self.scan_error.borrow().clone()
    }

    pub fn controller(&self) -> Option<Controller> {
        self.source.borrow().as_ref()
            .and_then(|source| source.controller.clone())
    }

    pub fn saved_plan_values(&self) -> Option<[u16; 14]> {
        let key = self.key.borrow().clone()?;
        let plan = *self.plans.borrow().get(&key)?;
        Some(plan_values(plan))
    }

    pub fn module_reading(&self) -> (bool, bool, Option<(Instant, sensors::Sample)>) {
        let source = self.source.borrow();
        let controller = source.as_ref().and_then(|source| source.controller.as_ref());
        let active = controller.is_some_and(sensors::matches);
        let pump = controller.is_some_and(|controller| controller.pump);
        (pump, active, self.latest.get())
    }

    pub fn stop_module_plan(&self) -> crate::Result<&'static str> {
        self.use_firmware()
    }

    pub fn apply_module_plan(&self, values: [u16; 14]) -> crate::Result<bool> {
        self.apply_plan(plan_from_values(&values)?)
    }

    pub fn save_module_plan(&self, values: [u16; 14]) -> crate::Result<()> {
        if !self.hub_present() {
            return Ok(());
        }
        self.persist_plan(plan_from_values(&values)?)
    }

    fn persist_plan(&self, plan: Plan) -> crate::Result<()> {
        let key = self.key.borrow().clone().ok_or("Select a cooling unit")?;
        let path = crate::profile_path()?.with_file_name(PLAN_FILE);
        let mut plans = checked_plans(crate::settings::read_setting(path))?;
        plans.insert(key, plan);
        crate::devices::put_file(PLAN_FILE, &encode_plans(&plans))?;
        self.plans.replace(plans);
        Ok(())
    }
}

pub(super) fn paint_resize_field(dashboard: HWND, dc: HDC, field: HWND) {
    unsafe {
        if field.is_null() || GetWindowLongW(field, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
            return;
        }
        let mut area = RECT::default();
        if GetWindowRect(field, &mut area) == 0 {
            return;
        }
        MapWindowPoints(std::ptr::null_mut(), dashboard, (&mut area as *mut RECT).cast(), 2);
        let width = area.right - area.left;
        let height = area.bottom - area.top;
        let font = SendMessageW(field, WM_GETFONT, 0, 0) as usize;
        appearance::block(dc, [area.left, area.top, width, height], appearance::FIELD);
        appearance::draw_text(
            dc, [area.left + 3, area.top, width - 6, height],
            &text(field), appearance::TEXT, font, DT_SINGLELINE | DT_VCENTER,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_plan_only_starts_after_verified_firmware_return() {
        let reply = |owner| Ok(sensors::AttachmentSnapshot { owner, sample: None });
        for invalid in [Err("disconnected".into()), reply(sensors::Owner::Software), reply(sensors::Owner::Firmware)] {
            assert!(after_snapshot(invalid, || panic!("must not start control")).is_err());
        }
        let started = Cell::new(false);
        after_snapshot(reply(sensors::Owner::Restored), || {
            started.set(true);
            Ok(())
        }).unwrap();
        assert!(started.get());
    }

    #[test]
    fn stop_cancels_a_deferred_plan_without_opening_a_device() {
        let controller = Controller { pump: true, path: std::ffi::CString::new("test").unwrap() };
        WAITING.replace(Some((controller, Plan::default())));
        assert!(waiting());
        stop_control();
        assert!(!waiting());
        assert!(!controls_fans());
    }

    #[test]
    fn cooling_preview_rejects_unordered_curves() {
        assert!(plan_format::valid_curve(Plan::default().custom));
        assert!(!plan_format::valid_curve([(25, 45), (25, 65), (45, 100)]));
        assert!(!plan_format::valid_curve([(25, 45), (35, 40), (45, 100)]));
    }

    #[test]
    fn closing_editor_discards_pending_scans_and_failed_workers_can_retry() {
        let first = Controls::new(std::ptr::null_mut());
        let (late, receiver) = mpsc::channel();
        first.scan.replace(Some(receiver));
        assert!(first.take_scan().is_none());
        drop(first);
        let second = Controls::new(std::ptr::null_mut());
        assert!(late.send(Ok(vec![])).is_err());
        assert!(second.take_scan().is_none());
        let (failed, receiver) = mpsc::channel();
        second.scan.replace(Some(receiver));
        drop(failed);
        assert!(second.take_scan().unwrap().is_err());
        assert!(second.scan.borrow().is_none());
        let (retry, receiver) = mpsc::channel();
        second.scan.replace(Some(receiver));
        retry.send(Ok(vec![])).unwrap();
        assert!(second.take_scan().unwrap().unwrap().is_empty());
        assert!(second.take_scan().is_none());
    }

    #[test]
    fn cooling_acknowledgement_and_graph_share_the_first_sample_in_either_order() {
        let sample = [Some(810); 8];
        for graph_first in [true, false] {
            let mut first = FirstUpdate::Waiting;
            assert!(!first.confirm(|| None));
            assert!(first.display(Some(Err("timeout".into()))).unwrap().is_err());
            assert!(!first.confirm(|| Some(Err("offline".into()))));
            let mut reading = Some(Ok(sample));
            if graph_first {
                assert_eq!(first.display(reading.take()), Some(Ok(sample)));
            }
            assert!(first.confirm(|| reading.take()));
            if !graph_first {
                assert_eq!(first.display(reading.take()), Some(Ok(sample)));
            }
            assert!(!first.confirm(|| panic!()));
            assert!(first.display(None).is_none());
        }
    }

    #[test]
    fn cooling_never_replays_expired_or_superseded_readings() {
        let old = [Some(700); 8];
        let new = [Some(820); 8];
        let mut first = FirstUpdate::Confirmed(Instant::now(), old);
        assert_eq!(first.display(Some(Ok(new))), Some(Ok(new)));
        assert!(first.display(None).is_none());
        first = FirstUpdate::Confirmed(Instant::now() - std::time::Duration::from_secs(3), old);
        assert!(first.display(None).is_none());
        assert!(!first.confirm(|| panic!()));
    }

    #[test]
    fn changing_controllers_never_transfers_the_open_draft() {
        let controls = Controls::new(std::ptr::null_mut());
        let unit = |id: &str| Source { key: id.into(), controller: None };
        controls.select_source(Ok(vec![unit("A")]));
        controls.select_source(Err("offline".into()));
        controls.select_source(Ok(vec![unit("B")]));
        assert!(!controls.hub_present());
        assert!(controls.scan_error().is_some());
        controls.select_source(Ok(vec![unit("B"), unit("A")]));
        assert_eq!(controls.source.borrow().as_ref().unwrap().key, "A");
        assert!(controls.scan_error().is_none());
    }

    #[test]
    fn module_and_file_plans_validate_before_narrowing() {
        let mut values = plan_values(Plan::default());
        for index in 0..14 {
            let old = std::mem::replace(&mut values[index], u16::MAX);
            assert!(plan_from_values(&values).is_err());
            values[index] = old;
        }
        assert!(plan_from_values(&values[..13]).is_err());
        let bytes: Vec<_> = values.into_iter().flat_map(u16::to_le_bytes).collect();
        assert_eq!(exported_plan(&bytes[..24]).unwrap(), values);
        assert_eq!(exported_plan(&bytes).unwrap(), values);
        assert!(exported_plan(&bytes[..26]).is_err());
        values[0] = 4;
        values[12] = 29;
        assert!(plan_from_values(&values).is_err());
        values[12] = 30;
        assert!(plan_from_values(&values).is_ok());
    }

    #[test]
    fn cooling_save_never_discards_an_unreadable_neighbor() {
        use std::io::ErrorKind;
        let one = "0C32-1\t0,1,2,3,4,5,22,37,33,68,48,96,53,1475";
        let other = one.replace("0C32", "0C1C");
        let valid = format!("{one}\n{other}");
        assert_eq!(checked_plans(Ok(valid)).unwrap().len(), 2);
        assert!(checked_plans(Ok(format!("{one}\n{one}"))).is_err());
        assert!(checked_plans(Ok(format!("{one}\ntruncated"))).is_err());
        assert!(checked_plans(Err(ErrorKind::PermissionDenied.into())).is_err());
        assert!(checked_plans(Err(ErrorKind::NotFound.into())).unwrap().is_empty());
    }

    #[test]
    fn startup_and_saves_reject_ambiguous_or_partial_plan_files() {
        let row = "unit\t4,4,4,4,4,4,25,40,35,65,45,100,35,1000";
        for second in [row, "broken"] {
            assert!(checked_plans(Ok(format!("{row}\n{second}"))).is_err());
        }
        assert_eq!(checked_plans(Ok(row.into())).unwrap()["unit"].fixed_percent, 35);
    }

    #[test]
    fn cooling_round_trips_every_preset_and_its_settings() {
        let file = "0C32-1\t0,1,2,3,4,5,22,37,33,68,48,96,53,1475\n0C1C-1\t6,7,0,1,2,3,25,40,35,65,45,100,40,1000";
        let plans = parse_plans(file);
        assert_eq!(plans.len(), 2);
        let saved = encode_plans(&plans);
        assert_eq!(parse_plans(&saved)["0C32-1"].presets, [0, 1, 2, 3, 4, 5]);
        assert_eq!(parse_plans(&saved)["0C1C-1"].presets, [6, 7, 0, 1, 2, 3]);
        assert_eq!(plan_values(parse_plans(&saved)["0C32-1"]), [0, 1, 2, 3, 4, 5, 22, 37, 33, 68, 48, 96, 53, 1475]);
        assert!(!valid_plans(&file.replace(",53,1475", ",20,1475")));
        assert!(valid_plans("0C32-1\t0,1,2,3,4,5,22,37,33,68,48,96"));
    }

}
