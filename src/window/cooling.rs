mod sensors;
mod startup;
use super::{
    appearance, control,
    panels::{scale, SIDEBAR_WIDTH},
    set_text, text, wide, HWND,
};
use sensors::Source;
pub use sensors::Controller;
pub use sensors::PumpLighting;
pub use sensors::{pump_hardware, pump_result, set_pump_frame};
pub(super) use startup::{complete as complete_startup, request as request_startup, READY as STARTUP_READY};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Instant,
};
use windows_sys::Win32::{Foundation::{POINT, RECT}, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const TIMER: usize = 944;
pub const SESSION_TIMER: usize = 949;
pub const SCAN_DONE: u32 = WM_APP + 11;
pub const DESIGN_WIDTH: i32 = 800;
pub const DESIGN_HEIGHT: i32 = CHART_TOP + 316;
const CARD_TOP: i32 = 233;
const CARD_HEIGHT: i32 = 82;
const CARD_GAP: i32 = 10;
const CHART_TOP: i32 = CARD_TOP + 2 * CARD_HEIGHT + CARD_GAP + 14;
const CHART_HEIGHT: i32 = 252;
const FIELD_X: i32 = 425;
const RIGHT: i32 = SIDEBAR_WIDTH + DESIGN_WIDTH - 25;
const VIEW: usize = 513;
const RUN: usize = 514;
const OPTIONS: usize = 550;
pub(crate) const SAVE: usize = 512;
const PRESETS: usize = 520;
const FAN_CARDS: usize = 530;
const POINT_FIELD: usize = 540;
const PLAN_FILE: &str = "cooling-plans.txt";
const PRESET_NAMES: [&str; 8] = [
    "Quiet",
    "Balanced",
    "Extreme",
    "Custom Curve",
    "Fixed %",
    "Fixed RPM",
    "Zero RPM",
    "Variable Speed",
];
const CUSTOM: u8 = 3;
const FIXED_PERCENT: u8 = 4;
const FIXED_RPM: u8 = 5;
type Curve = [(u8, u8); 3];

// These survive closing the editor to the tray. The DLL stays pinned until
// the worker has verified firmware return and op 5 has joined it.
thread_local! {
    static WAITING: RefCell<Option<(Controller, Plan)>> = const { RefCell::new(None) };
    static RETURNING: Cell<bool> = const { Cell::new(false) };
    static STARTING: Cell<bool> = const { Cell::new(false) };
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
    STARTING.set(false);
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
    } else if STARTING.get() {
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
    startup::observe();

    if !sensors::finished() {
        if STARTING.get() && !RETURNING.get() && sensors::latest().is_some_and(|sample| sample.is_ok()) {
            STARTING.set(false);
            return Some("Controller confirmed the first fan update.".into());
        }
        return None;
    }
    STARTING.set(false);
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
    STARTING.set(true);
    Ok(())
}

pub fn saved_color() -> Option<crate::Color> {
    if !crate::hardware::Device::Pump.enabled() {
        return None;
    }
    crate::profile_path().ok()
        .and_then(|path| std::fs::read_to_string(path.with_file_name(LIGHTING_FILE)).ok())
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

#[derive(Clone, Copy)]
struct Plan {
    presets: [u8; 6],
    custom: Curve,
    fixed_percent: u8,
    fixed_rpm: u16,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            presets: [1; 6],
            custom: [(25, 40), (35, 65), (45, 100)],
            fixed_percent: 40,
            fixed_rpm: 1000,
        }
    }
}

impl Plan {
    fn preview(self, fan: usize) -> ([(u8, u16); 3], u16) {
        let curve = match self.presets[fan] {
            0 => [(25, 35), (35, 55), (45, 100)],
            1 => [(25, 40), (35, 70), (45, 100)],
            2 => [(25, 60), (35, 85), (45, 100)],
            FIXED_PERCENT => [
                (15, self.fixed_percent),
                (40, self.fixed_percent),
                (65, self.fixed_percent),
            ],
            FIXED_RPM => {
                return (
                    [
                        (15, self.fixed_rpm),
                        (40, self.fixed_rpm),
                        (65, self.fixed_rpm),
                    ],
                    self.fixed_rpm.max(2000),
                )
            }
            6 => [(15, 0), (30, 0), (45, 100)],
            7 => [(25, 35), (40, 65), (55, 100)],
            _ => self.custom,
        };
        (curve.map(|(temp, speed)| (temp, u16::from(speed))), 100)
    }
}

fn valid_curve(points: Curve) -> bool {
    points.iter().all(|&(temperature, speed)| {
        (15..=65).contains(&temperature) && (30..=100).contains(&speed)
    }) && points
        .windows(2)
        .all(|pair| pair[0].0 < pair[1].0 && pair[0].1 <= pair[1].1)
}

fn plan_values(plan: Plan) -> [u16; 14] {
    let mut values = [0u16; 14];
    for index in 0..6 {
        values[index] = u16::from(plan.presets[index]);
    }
    for index in 0..3 {
        values[6 + 2 * index] = u16::from(plan.custom[index].0);
        values[7 + 2 * index] = u16::from(plan.custom[index].1);
    }
    values[12] = u16::from(plan.fixed_percent);
    values[13] = plan.fixed_rpm;
    values
}

fn plan_from_values(values: [u16; 14]) -> Plan {
    Plan {
        presets: std::array::from_fn(|index| values[index] as u8),
        custom: std::array::from_fn(|index| {
            (values[6 + 2 * index] as u8, values[7 + 2 * index] as u8)
        }),
        fixed_percent: values[12] as u8,
        fixed_rpm: values[13],
    }
}

fn load_plans() -> BTreeMap<String, Plan> {
    let Ok(path) = crate::profile_path() else {
        return BTreeMap::new();
    };
    let Ok(file) = std::fs::read_to_string(path.with_file_name(PLAN_FILE)) else {
        return BTreeMap::new();
    };
    parse_plans(&file)
}

// Startup may use a valid entry from a partially readable file. A save
// must never turn that partial view into the new file for every controller.
fn plans_for_save(file: std::io::Result<String>) -> crate::Result<BTreeMap<String, Plan>> {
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
    // Audit 10 nit: malformed lines are dropped, and duplicate keys collapse
    // last-wins via the BTreeMap insert. Both are intentional leniency.
    file.lines()
        .filter_map(|line| {
            let (key, fields) = line.split_once('\t')?;
            let values = fields
                .split(',')
                .map(str::parse)
                .collect::<Result<Vec<u16>, _>>()
                .ok()?;
            if !matches!(values.len(), 12 | 14)
                || values.get(..12)?.iter().any(|&n| n > u8::MAX as u16)
            {
                return None;
            }
            let mut plan = Plan::default();
            for (preset, &value) in plan.presets.iter_mut().zip(&values[..6]) {
                *preset = value as u8;
            }
            let curve = &values[6..12];
            let custom = [
                (curve[0] as u8, curve[1] as u8),
                (curve[2] as u8, curve[3] as u8),
                (curve[4] as u8, curve[5] as u8),
            ];
            if values.len() == 14 {
                plan.fixed_percent = u8::try_from(values[12])
                    .ok()
                    .filter(|&value| value <= 100)?;
                plan.fixed_rpm = values[13];
            }
            plan.custom = custom;
            (plan
                .presets
                .iter()
                .all(|&preset| usize::from(preset) < PRESET_NAMES.len())
                && !key.is_empty()
                && (!plan.presets.contains(&FIXED_PERCENT) || plan.fixed_percent >= 30)
                && (1..=6000).contains(&plan.fixed_rpm)
                && valid_curve(custom))
            .then(|| (key.to_owned(), plan))
        })
        .collect()
}
static DETECT_BUSY: AtomicBool = AtomicBool::new(false);
static DETECT_RESULT: Mutex<Option<std::result::Result<Vec<Source>, String>>> = Mutex::new(None);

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
    widgets: Vec<HWND>,
    monitor: RefCell<Option<sensors::Monitor>>,
    sensor_status: RefCell<String>,
    history: RefCell<VecDeque<(Instant, sensors::Sample)>>,
    pump: Cell<bool>,
    preview: Cell<bool>,
    options: [HWND; 8],
    view: HWND,
    detail: HWND,
    loaded: Cell<bool>,
    sources: RefCell<Vec<Source>>,
    planner: Vec<HWND>,
    channels: [HWND; 8],
    presets: [HWND; 6],
    points: [HWND; 6],
    fixed: [HWND; 2],
    edit_title: HWND,
    units: HWND,
    run: HWND,
    chart_title: HWND,
    message: HWND,
    selected: Cell<usize>,
    plans: RefCell<BTreeMap<String, Plan>>,
    key: RefCell<Option<String>>,
    has_hub: Cell<bool>,
    scan_error: RefCell<Option<String>>,
    visible: Cell<bool>,
    present: Cell<u8>,
}

impl Controls {
    #[cfg(test)]
    pub(super) fn resize_fixture(&self) -> HWND {
        self.has_hub.set(true);
        self.pump.set(true);
        self.preview.set(true);
        self.history.borrow_mut().push_back((Instant::now(), [
            Some(875), Some(860), Some(865), Some(870), Some(880), Some(875), Some(2240), Some(306),
        ]));
        unsafe {
            for preset in self.presets {
                SendMessageW(preset, CB_SETCURSEL, CUSTOM as usize, 0);
            }
        }
        let plan = Plan::default();
        for (index, (temperature, speed)) in plan.custom.into_iter().enumerate() {
            set_text(self.points[2 * index], &temperature.to_string());
            set_text(self.points[2 * index + 1], &speed.to_string());
        }
        set_text(self.fixed[0], &plan.fixed_percent.to_string());
        set_text(self.fixed[1], &plan.fixed_rpm.to_string());
        self.show_planner(true);
        self.update_title();
        self.points[0]
    }

    pub fn new(window: HWND) -> Self {
        let options = std::array::from_fn(|index| {
            control(
                window,
                "BUTTON",
                PRESET_NAMES[index],
                WS_TABSTOP,
                [0; 4],
                OPTIONS + index,
            )
        });
        let view = control(window, "BUTTON", "Plan preview", WS_TABSTOP, [0; 4], VIEW);
        let detail = control(
            window,
            "STATIC",
            "",
            0,
            [270, 411, 650, 42],
            appearance::LABEL_MUTED,
        );
        let channels = std::array::from_fn(|index| {
            control(
                window,
                "BUTTON",
                &channel_name(index),
                WS_TABSTOP,
                [0; 4],
                FAN_CARDS + index,
            )
        });
        let presets = std::array::from_fn(|index| {
            let picker = control(
                window,
                "COMBOBOX",
                "",
                WS_TABSTOP | CBS_DROPDOWNLIST as u32,
                [0; 4],
                PRESETS + index,
            );
            unsafe {
                for label in PRESET_NAMES {
                    SendMessageW(picker, CB_ADDSTRING, 0, wide(label).as_ptr() as isize);
                }
            }
            picker
        });
        let chart_title = control(
            window,
            "STATIC",
            "",
            0,
            [270, 473, 648, 28],
            appearance::LABEL_CARD_HEADING,
        );
        let edit_title = control(
            window,
            "STATIC",
            "Custom curve",
            0,
            [280, 516, 166, 27],
            appearance::LABEL_CARD_HEADING,
        );
        let units = control(
            window,
            "STATIC",
            "Coolant °C / fan %",
            0,
            [280, 544, 169, 25],
            appearance::LABEL_CARD_MUTED,
        );
        let points = std::array::from_fn(|index| {
            control(
                window,
                "EDIT",
                "",
                WS_TABSTOP | ES_NUMBER as u32,
                [
                    280 + 75 * (index % 2) as i32,
                    573 + 30 * (index / 2) as i32,
                    58,
                    23,
                ],
                POINT_FIELD + index,
            )
        });
        let fixed = std::array::from_fn(|index| {
            control(
                window,
                "EDIT",
                "",
                WS_TABSTOP | ES_NUMBER as u32,
                [280, 573, 94, 23],
                POINT_FIELD + 6 + index,
            )
        });
        for field in points.into_iter().chain(fixed) {
            super::fields::install_native_edit(field);
        }
        let run = control(window, "BUTTON", "Use firmware", WS_TABSTOP, [0; 4], RUN);
        let message = control(
            window,
            "STATIC",
            "",
            0,
            [267, 668, 474, 38],
            appearance::LABEL_MUTED,
        );
        let mut planner = vec![chart_title, edit_title, units, run, message];
        planner.push(view);
        planner.extend(options);
        planner.extend(channels);
        planner.extend(presets);
        planner.extend(points);
        planner.extend(fixed);
        let controls = Self {
            window,
            widgets: vec![detail],
            monitor: RefCell::new(None),
            sensor_status: RefCell::new(String::new()),
            history: RefCell::new(VecDeque::new()),
            pump: Cell::new(false),
            preview: Cell::new(false),
            options,
            view,
            detail,
            loaded: Cell::new(false),
            sources: RefCell::new(Vec::new()),
            planner,
            channels,
            presets,
            points,
            fixed,
            edit_title,
            units,
            run,
            chart_title,
            message,
            selected: Cell::new(0),
            plans: RefCell::new(BTreeMap::new()),
            key: RefCell::new(None),
            has_hub: Cell::new(false),
            scan_error: RefCell::new(None),
            visible: Cell::new(false),
            present: Cell::new(0xFF),
        };
        controls.layout();
        controls
    }

    pub fn load_saved_plans(&self) {
        if !self.loaded.replace(true) {
            self.plans.replace(load_plans());
        }
    }

    pub fn show(&self, visible: bool) {
        self.visible.set(visible);
        for &widget in &self.widgets {
            unsafe { ShowWindow(widget, if visible { SW_SHOWNA } else { SW_HIDE }) };
        }
        if visible {
            self.load_saved_plans();
            if self.monitor.borrow().is_some() {
                // Re-opened: the sensor worker and history stayed alive, so only
                // the chart timer needs restarting.
                unsafe { SetTimer(self.window, TIMER, 400, None) };
            } else if !self.sources.borrow().is_empty() {
                self.show_source();
            } else {
                self.detect_async();
            }
        } else {
            // Leaving the page pauses chart refresh only; polling and history
            // survive so re-opening shows data immediately.
            unsafe { KillTimer(self.window, TIMER) };
        }
        self.show_planner(visible);
    }

    fn stop_monitor(&self) {
        unsafe { KillTimer(self.window, TIMER) };
        self.monitor.replace(None);
        self.history.borrow_mut().clear();
    }

    fn source_index(&self) -> usize {
        self.sources
            .borrow()
            .iter()
            .position(|source| Some(&source.key) == self.key.borrow().as_ref())
            .unwrap_or(0)
    }

    fn start_monitor(&self) {
        self.stop_monitor();
        let index = self.source_index();
        let sources = self.sources.borrow();
        let Some(source) = sources.get(index) else {
            return;
        };
        self.pump
            .set(source.controller.as_ref().is_some_and(|device| device.pump));
        if let Some(controller) = &source.controller {
            let active = sensors::matches(controller);
            unsafe { ShowWindow(self.run, if active && self.visible.get() { SW_SHOWNA } else { SW_HIDE }) };
            set_text(
                self.detail,
                if active {
                    "Redline fan control"
                } else {
                    "Reading sensors…"
                },
            );
            if !active && !waiting() {
                self.monitor.replace(Some(controller.monitor()));
            }
            unsafe { SetTimer(self.window, TIMER, 400, None) };
        } else {
            set_text(self.detail, "Live sensors unavailable on Commander Pro.");
        }
    }

    fn set_sensor_status(&self, message: &str) {
        self.sensor_status.replace(message.to_owned());
        set_text(self.detail, message);
    }

    pub fn pause_monitor(&self) {
        self.monitor.replace(None);
    }

    pub fn sensor_status(&self) -> String {
        self.sensor_status.borrow().clone()
    }

    fn record_sample(&self, sample: sensors::Sample) {
        self.present.set(presence(&sample));
        if self.visible.get() {
            self.apply_presence();
        }
        let mut history = self.history.borrow_mut();
        let now = Instant::now();
        history.retain(|(time, _)| now.duration_since(*time).as_secs() < 60);
        history.push_back((now, sample));
        drop(history);
        for &card in &self.channels {
            unsafe { InvalidateRect(card, std::ptr::null(), 0) };
        }
        if !self.preview.get() {
            let area = scale::rect(self.window, SIDEBAR_WIDTH, appearance::rect(self.graph_bounds()));
            unsafe { InvalidateRect(self.window, &area, 1) };
        }
    }

    pub fn tick(&self) {
        use std::sync::mpsc::TryRecvError;
        let root = unsafe { GetAncestor(self.window, GA_ROOT) };
        if super::active_page() != super::COOLING || unsafe { IsIconic(root) != 0 || IsWindowVisible(root) == 0 } {
            self.pause_monitor();
            reap_snapshot(false);
            return;
        }
        if !self.has_hub.get() {
            self.detect_async();
            return;
        }
        if waiting() || RETURNING.get() || sensors::finished() {
            // The root timer owns all transitions, including when hidden.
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
        // Discovery may complete after the passive monitor was created.
        // Never let that stale reader hide the controller worker's live RPM.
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
                                if self.history.borrow().is_empty() {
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
        } else if let Some(reading) = sensors::latest() {
            match reading {
                Ok(sample) => {
                    self.record_sample(sample);
                    self.set_sensor_status("Redline fan control · live readings");
                }
                Err(error) => self.set_sensor_status(&error),
            }
        }
    }

    fn layout(&self) {
        for (item, bounds) in [
            (self.detail, [247, 201, RIGHT - 425, 30]),
            (self.chart_title, [FIELD_X, CHART_TOP + 10, RIGHT - 575, 26]),
            (self.view, [RIGHT - 139, CHART_TOP + 7, 125, 32]),
            (self.run, [RIGHT - 298, CHART_TOP + 266, 136, 36]),
            (self.message, [247, CHART_TOP + 264, RIGHT - 558, 42]),
        ] {
            position(item, bounds);
        }
        for index in 0..8 {
            let [x, y, width, height] = fan_bounds(index);
            let sensor_height = if index < 6 {
                position(self.presets[index], [x + 8, y + 48, width - 16, 265]);
                44
            } else {
                height - 6
            };
            position(
                self.channels[index],
                [x + 3, y + 3, width - 6, sensor_height],
            );
            position(
                self.options[index],
                [257, CHART_TOP + 40 + index as i32 * 25, 136, 24],
            );
        }
        position(self.edit_title, [FIELD_X, CHART_TOP + 55, 166, 22]);
        position(self.units, [FIELD_X, CHART_TOP + 78, 176, 22]);
        for (index, &point) in self.points.iter().enumerate() {
            position(point, input_bounds(index));
        }
        for (index, &field) in self.fixed.iter().enumerate() {
            position(field, input_bounds(self.points.len() + index));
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
            // An older module may not implement the request-only operation.
            // In that case retain the original blocking, verified stop.
            if sensors::request_stop().is_err() {
                STARTING.set(false);
                sensors::stop()?;
                self.start_monitor();
                return Ok("Firmware control restored.");
            }
            RETURNING.set(true);
        }
        Ok("Returning control to firmware…")
    }

    pub fn transition(&self, message: &str) {
        set_text(self.message, message);
        if super::active_page() == super::COOLING && self.has_hub.get() && !sensors::active() {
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

    pub fn handle(&self, command: usize) {
        let id = command & 0xffff;
        match id {
            RUN => {
                match self.use_firmware() {
                    Ok(message) => set_text(self.message, message),
                    Err(error) => set_text(self.message, &error.to_string()),
                }
            }
            SAVE => {
                if !self.has_hub.get() {
                    return;
                }
                use super::profile_backup::{save_section, Section};
                let plan = match self.current_plan().and_then(|plan| {
                    self.persist_plan(plan)?;
                    save_section(Section::Cooling)?;
                    Ok(plan)
                }) {
                    Ok(plan) => plan,
                    Err(error) => {
                        set_text(self.message, &error.to_string());
                        return;
                    }
                };
                match self.apply_plan(plan) {
                    Ok(true) => set_text(self.message, plan_message()),
                    Ok(false) => set_text(self.message, "Cooling plan saved. Firmware is controlling the fans."),
                    Err(error) => set_text(self.message, &format!("Plan saved. Apply failed: {error}")),
                }
                super::confirm_saved(unsafe { GetAncestor(self.window, GA_ROOT) }, super::COOLING);
            }
            VIEW => {
                self.preview.set(self.selected.get() < 6 && !self.preview.get());
                self.update_title();
            }
            id if (FAN_CARDS..FAN_CARDS + 8).contains(&id) => {
                self.selected.set(id - FAN_CARDS);
                self.preview.set(false);
                self.update_title();
            }
            id if (OPTIONS..OPTIONS + 8).contains(&id) && self.selected.get() < 6 => {
                let picker = self.presets[self.selected.get()];
                unsafe { SendMessageW(picker, CB_SETCURSEL, id - OPTIONS, 0) };
                self.preview.set(true);
                self.update_title();
            }
            id if (PRESETS..PRESETS + 6).contains(&id) => {
                self.selected.set(id - PRESETS);
                self.preview.set(true);
                self.update_title();
            }
            _ => unsafe {
                InvalidateRect(self.window, std::ptr::null(), 1);
            },
        }
    }

    /// HID enumeration takes ~0.5 s on a busy system, so it runs on a worker
    /// thread and posts the result back (same pattern as the dashboard scan).
    /// Public: the commander bridge keeps the hidden native page's detection
    /// running so the module page gets its hub-presence hint (flag 2).
    pub fn detect_async(&self) {
        if DETECT_BUSY.swap(true, Ordering::AcqRel) {
            return;
        }
        let window = unsafe { GetAncestor(self.window, GA_ROOT) } as isize;
        std::thread::spawn(move || {
            // Audit 09: DETECT_BUSY only clears via the posted SCAN_DONE, so a
            // panic here would strand it. Contain the panic, release the guard.
            let sources = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                sensors::detect(crate::hardware::Device::Cooling).map_err(|error| error.to_string())
            })) {
                Ok(sources) => sources,
                Err(_) => {
                    DETECT_BUSY.store(false, Ordering::Release);
                    return;
                }
            };
            if let Ok(mut slot) = DETECT_RESULT.lock() {
                *slot = Some(sources);
            }
            if unsafe { PostMessageW(window as HWND, SCAN_DONE, 0, 0) } == 0 {
                DETECT_BUSY.store(false, Ordering::Release);
            }
        });
    }

    pub fn apply_scan(&self) {
        DETECT_BUSY.store(false, Ordering::Release);
        let sources = DETECT_RESULT.lock().ok().and_then(|mut slot| slot.take());
        if let Some(sources) = sources {
            if super::active_page() == super::COOLING {
                match sources {
                    Ok(sources) => {
                        self.scan_error.replace(None);
                        self.sources.replace(sources);
                    }
                    Err(error) => {
                        self.scan_error.replace(Some(error));
                        self.sources.borrow_mut().clear();
                    }
                }
                self.show_source();
            }
        }
    }

    fn show_source(&self) {
        self.present.set(0xFF);
        if let Some(source) = self.sources.borrow().get(self.source_index()) {
            self.start_monitor();
            self.has_hub.set(true);
            self.key.replace(Some(source.key.clone()));
            let plan = self
                .plans
                .borrow()
                .get(&source.key)
                .copied()
                .unwrap_or_default();
            for (control, preset) in self.presets.into_iter().zip(plan.presets) {
                unsafe { SendMessageW(control, CB_SETCURSEL, preset as usize, 0) };
            }
            for (index, (temperature, speed)) in plan.custom.into_iter().enumerate() {
                set_text(self.points[2 * index], &temperature.to_string());
                set_text(self.points[2 * index + 1], &speed.to_string());
            }
            set_text(self.fixed[0], &plan.fixed_percent.to_string());
            set_text(self.fixed[1], &plan.fixed_rpm.to_string());
            self.selected.set(0);
            self.preview.set(false);
            set_text(self.message, "");
            self.show_planner(true);
            self.update_title();
        } else {
            self.stop_monitor();
            self.has_hub.set(false);
            self.key.replace(None);
            self.show_planner(true);
            set_text(
                self.detail,
                self.scan_error.borrow().as_deref().unwrap_or("No supported USB fan controller detected."),
            );
            unsafe { SetTimer(self.window, TIMER, 2_000, None) };
            unsafe { InvalidateRect(self.window, std::ptr::null(), 1) };
        }
    }

    fn show_planner(&self, visible: bool) {
        let visible = visible && self.visible.get();
        let hub = self.has_hub.get();
        for &item in &self.planner {
            unsafe {
                ShowWindow(item, if visible && hub { SW_SHOWNA } else { SW_HIDE });
            }
        }
        if visible && hub {
            let active = self.sources.borrow().iter().any(|source| {
                self.key.borrow().as_ref() == Some(&source.key)
                    && source.controller.as_ref().is_some_and(sensors::matches)
            });
            unsafe { ShowWindow(self.run, if active && self.visible.get() { SW_SHOWNA } else { SW_HIDE }) };
            self.apply_presence();
            self.show_editor();
        }
    }

    fn apply_presence(&self) {
        let mask = self.present.get();
        for index in 0..8 {
            let visible = if index < 6 {
                mask & (1 << index) != 0
            } else {
                self.pump.get()
            };
            unsafe { ShowWindow(self.channels[index], if visible { SW_SHOWNA } else { SW_HIDE }) };
        }
        if self.selected.get() < 6 && mask & (1 << self.selected.get()) == 0 {
            self.selected
                .set((0..6).find(|index| mask & (1 << index) != 0).unwrap_or(0));
        }
    }

    fn selected_preset(&self) -> u8 {
        self.presets
            .get(self.selected.get())
            .map_or(u8::MAX, |&preset| unsafe {
                SendMessageW(preset, CB_GETCURSEL, 0, 0) as u8
            })
    }

    fn show_editor(&self) {
        let fan = self.selected.get() < 6;
        for &item in self.options.iter().chain([&self.view]) {
            unsafe { ShowWindow(item, if fan { SW_SHOWNA } else { SW_HIDE }) };
        }
        let kind = if self.preview.get() && fan {
            self.selected_preset()
        } else {
            u8::MAX
        };
        let shows = matches!(kind, CUSTOM | FIXED_PERCENT | FIXED_RPM);
        let (heading, label) = match kind {
            FIXED_PERCENT => ("Fixed %", "Fan duty (30–100%)"),
            FIXED_RPM => ("Fixed RPM", "Target RPM (1–6,000)"),
            _ => ("Custom Curve", "Coolant °C / fan %"),
        };
        set_text(self.edit_title, heading);
        set_text(self.units, label);
        for &field in &self.points {
            unsafe { ShowWindow(field, if kind == CUSTOM { SW_SHOWNA } else { SW_HIDE }) };
        }
        for (index, &field) in self.fixed.iter().enumerate() {
            unsafe {
                ShowWindow(
                    field,
                    if kind == FIXED_PERCENT + index as u8 {
                        SW_SHOWNA
                    } else {
                        SW_HIDE
                    },
                )
            };
        }
        for item in [self.edit_title, self.units] {
            unsafe { ShowWindow(item, if shows { SW_SHOWNA } else { SW_HIDE }) };
        }
    }

    fn update_title(&self) {
        set_text(self.chart_title, &channel_name(self.selected.get()));
        set_text(
            self.view,
            if self.preview.get() {
                "Live history"
            } else {
                "Plan preview"
            },
        );
        for &channel in self.channels.iter().chain(&self.options) {
            unsafe { InvalidateRect(channel, std::ptr::null(), 0) };
        }
        self.show_editor();
        unsafe { InvalidateRect(self.window, std::ptr::null(), 1) };
    }

    fn current_plan(&self) -> crate::Result<Plan> {
        let mut plan = Plan::default();
        for (control, preset) in self.presets.into_iter().zip(&mut plan.presets) {
            let value = unsafe { SendMessageW(control, CB_GETCURSEL, 0, 0) };
            *preset = u8::try_from(value)
                .ok()
                .filter(|value| usize::from(*value) < PRESET_NAMES.len())
                .unwrap_or(1);
        }
        for (index, (temperature, speed)) in plan.custom.iter_mut().enumerate() {
            *temperature = text(self.points[2 * index])
                .parse()
                .map_err(|_| "Enter a whole-number temperature")?;
            *speed = text(self.points[2 * index + 1])
                .parse()
                .map_err(|_| "Enter a whole-number fan percentage")?;
        }
        if !valid_curve(plan.custom) {
            return Err("Use temperatures from 15 to 65 °C, increasing from top to bottom, and fan speeds from 30 to 100% that do not decrease.".into());
        }
        let minimum = if plan.presets.contains(&FIXED_PERCENT) { 30 } else { 0 };
        plan.fixed_percent = text(self.fixed[0])
            .parse::<u8>()
            .ok()
            .filter(|value| (minimum..=100).contains(value))
            .ok_or_else(|| format!("Fixed percent must be a whole number from {minimum} to 100."))?;
        plan.fixed_rpm = text(self.fixed[1])
            .parse::<u16>()
            .ok()
            .filter(|value| (1..=6000).contains(value))
            .ok_or("Fixed RPM must be a whole number from 1 to 6,000.")?;
        Ok(plan)
    }

    pub fn save_plan(&self) -> crate::Result<()> {
        if !self.has_hub.get() {
            return Ok(());
        }
        self.persist_plan(self.current_plan()?)
    }

    /// Hub-presence hint for the module bridge (`flag == 2` on `ui_show`).
    pub fn hub_present(&self) -> bool {
        self.has_hub.get()
    }

    /// The currently selected unit's controller, for the module `RUN` op 4.
    pub fn scan_error(&self) -> Option<String> {
        self.scan_error.borrow().clone()
    }

    pub fn controller(&self) -> Option<Controller> {
        self.sources
            .borrow()
            .get(self.source_index())
            .and_then(|source| source.controller.clone())
    }

    /// Saved plan for the selected unit in plan-file value order, so the
    /// bridge can seed the module page's draft (op 24) on first show.
    pub fn saved_plan_values(&self) -> Option<[u16; 14]> {
        let key = self.key.borrow().clone()?;
        let plan = *self.plans.borrow().get(&key)?;
        Some(plan_values(plan))
    }

    /// Saves a plan exported by the module page (op 23): merges it into the
    /// plan file under the selected unit's key, mirroring `save_plan`.
    pub fn module_reading(&self) -> (bool, bool, Option<(Instant, sensors::Sample)>) {
        let controller = self.controller();
        let active = controller.as_ref().is_some_and(sensors::matches);
        let pump = controller.is_some_and(|controller| controller.pump);
        (pump, active, self.history.borrow().back().copied())
    }

    pub fn stop_module_plan(&self) -> crate::Result<&'static str> {
        self.use_firmware()
    }

    pub fn apply_module_plan(&self, values: [u16; 14]) -> crate::Result<bool> {
        self.apply_plan(plan_from_values(values))
    }

    pub fn save_module_plan(&self, values: [u16; 14]) -> crate::Result<()> {
        if !self.has_hub.get() {
            return Ok(());
        }
        self.persist_plan(plan_from_values(values))
    }

    fn persist_plan(&self, plan: Plan) -> crate::Result<()> {
        let key = self.key.borrow().clone().ok_or("Select a Corsair cooling unit")?;
        let path = crate::profile_path()?.with_file_name(PLAN_FILE);
        let mut plans = plans_for_save(std::fs::read_to_string(path))?;
        plans.insert(key, plan);
        crate::devices::put_file(PLAN_FILE, &encode_plans(&plans))?;
        self.plans.replace(plans);
        Ok(())
    }

    fn graph_bounds(&self) -> [i32; 4] {
        let inputs = self.preview.get()
            && matches!(self.selected_preset(), CUSTOM | FIXED_PERCENT | FIXED_RPM);
        let x = if inputs { 615 } else { FIELD_X };
        [x, CHART_TOP + 48, RIGHT - x - 17, 186]
    }

    pub fn draw_button(&self, item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
        scale::paint(self.window, item.hDC, 0, || self.paint_button(item));
    }

    pub(super) fn paint_resize_inputs(&self, dc: HDC) {
        for &field in self.points.iter().chain(&self.fixed) {
            paint_resize_field(self.window, dc, field);
        }
    }

    fn paint_button(&self, item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
        let dc = item.hDC;
        let id = item.CtlID as usize;
        let size = scale::logical_point(
            self.window,
            POINT {
                x: item.rcItem.right,
                y: item.rcItem.bottom,
            },
        );
        let (width, height) = (size.x, size.y);
        let focused = item.itemState & 0x11 != 0;
        if id >= OPTIONS {
            let index = id - OPTIONS;
            let selected = self.selected.get() < 6 && self.selected_preset() as usize == index;
            let fill = if selected {
                appearance::rgb(61, 18, 23)
            } else {
                appearance::SURFACE
            };
            appearance::block(dc, [0, 0, width, height], fill);
            if focused || selected {
                appearance::block(dc, [0, 3, 3, height - 6], appearance::ACCENT);
            }
            label(
                dc,
                [11, 0, width - 15, height],
                PRESET_NAMES[index],
                appearance::TEXT,
                false,
            );
            return;
        }
        let channel = id - FAN_CARDS;
        let ink = sensor_color(channel);
        let history = self.history.borrow();
        let current = history.back().and_then(|(_, sample)| sample[channel]);
        let fill = if focused || channel == self.selected.get() {
            appearance::rgb(39, 15, 17)
        } else {
            appearance::FIELD
        };
        appearance::block(dc, [0, 0, width, height], fill);
        label(
            dc,
            [9, 1, width - 16, 20],
            &channel_name(channel),
            appearance::TEXT,
            false,
        );
        label(
            dc,
            [9, 19, width - 16, 24],
            &measurement(channel, current),
            ink,
            true,
        );
        if channel >= 6 {
            draw_history(
                dc,
                [9, 48, width - 18, height - 54],
                &history,
                channel,
                false,
            );
        }
    }

    pub fn paint(&self, dc: HDC) {
        if !self.has_hub.get() {
            return;
        }
        for index in 0..if self.pump.get() { 8 } else { 6 } {
            if index < 6 && self.present.get() & (1 << index) == 0 {
                continue;
            }
            let edge = if self.selected.get() == index {
                appearance::ACCENT
            } else {
                appearance::OUTLINE
            };
            appearance::beveled(dc, fan_bounds(index), appearance::FIELD, edge, 5);
        }
        let chart = CHART_TOP;
        appearance::card(dc, [247, chart, 156, CHART_HEIGHT]);
        appearance::card(dc, [411, chart, RIGHT - 411, CHART_HEIGHT]);
        let channel = self.selected.get();
        if channel < 6 {
            label(
                dc,
                [263, chart + 10, 134, 25],
                "Cooling presets",
                appearance::TEXT,
                false,
            );
        } else {
            label(
                dc,
                [263, chart + 10, 134, 25],
                "Live sensor",
                appearance::TEXT,
                false,
            );
            let history = self.history.borrow();
            let values = history.iter().filter_map(|(_, sample)| sample[channel]);
            for (row, (title, value)) in [
                (
                    "Current",
                    history.back().and_then(|(_, sample)| sample[channel]),
                ),
                ("Minimum", values.clone().min()),
                ("Maximum", values.max()),
            ]
            .into_iter()
            .enumerate()
            {
                let top = chart + 48 + row as i32 * 58;
                label(dc, [263, top, 130, 20], title, appearance::MUTED, false);
                label(
                    dc,
                    [263, top + 20, 130, 28],
                    &measurement(channel, value),
                    sensor_color(channel),
                    true,
                );
            }
        }
        let [x, y, w, h] = self.graph_bounds();
        let bounds = [x + 4, y + 23, w - 8, h - 47];
        let [left, top, span, high] = bounds;
        for col in 0..=6 {
            appearance::block(
                dc,
                [left + span * col / 6, top, 1, high],
                appearance::OUTLINE,
            );
        }
        for row in 0..=4 {
            appearance::block(
                dc,
                [left, top + high * row / 4, span, 1],
                appearance::OUTLINE,
            );
        }
        if channel >= 6 || !self.preview.get() {
            let history = self.history.borrow();
            let values = history.iter().filter_map(|(_, sample)| sample[channel]);
            let summary = match (values.clone().min(), values.max()) {
                (Some(low), Some(high)) => format!(
                    "{} – {}",
                    measurement(channel, Some(low)),
                    measurement(channel, Some(high))
                ),
                _ => "Waiting for sensor data".to_string(),
            };
            label(dc, [x, y, w, 21], &summary, sensor_color(channel), false);
            draw_history(dc, bounds, &history, channel, true);
            label(
                dc,
                [x + w - 38, y + h - 21, 38, 21],
                "Now",
                appearance::MUTED,
                false,
            );
            return;
        }
        for (index, &field) in self.points.iter().chain(&self.fixed).enumerate() {
            if unsafe { GetWindowLongW(field, GWL_STYLE) as u32 & WS_VISIBLE } != 0 {
                let [x, y, w, h] = input_bounds(index);
                let outline = appearance::rect([x - 3, y - 2, w + 6, h + 4]);
                appearance::rounded(dc, outline, appearance::FIELD, Some(appearance::OUTLINE), 6);
            }
        }
        let Ok(plan) = self.current_plan() else {
            label(
                dc,
                [x, y, w, 21],
                "Check plan values",
                appearance::ACCENT,
                false,
            );
            return;
        };
        let (curve, max) = plan.preview(channel);
        let unit = if self.selected_preset() == FIXED_RPM {
            "RPM"
        } else {
            "%"
        };
        label(
            dc,
            [x, y, w, 21],
            &format!("Planned speed  ·  0–{max} {unit}"),
            appearance::MUTED,
            false,
        );
        label(
            dc,
            [x, y + h - 21, w - 60, 21],
            "15 °C",
            appearance::MUTED,
            false,
        );
        label(
            dc,
            [x + w - 46, y + h - 21, 46, 21],
            "65 °C",
            appearance::MUTED,
            false,
        );
        let points = curve.map(|(temp, speed)| POINT {
            x: left + span * i32::from(temp - 15) / 50,
            y: top + high - high * i32::from(speed) / i32::from(max),
        });
        shade(dc, &points, top + high, appearance::rgb(54, 23, 27));
        trace(dc, &points, appearance::ACCENT);
        for point in points {
            appearance::rounded(
                dc,
                appearance::rect([point.x - 4, point.y - 4, 8, 8]),
                appearance::ACCENT,
                None,
                8,
            );
        }
    }
}

fn label(dc: HDC, bounds: [i32; 4], text: &str, ink: u32, large: bool) {
    let font = if large {
        appearance::font_for("STATIC", appearance::LABEL_SIDEBAR)
    } else {
        appearance::font()
    };
    scale::paint_text(dc, bounds, font, |bounds, font| {
        appearance::draw_text(dc, bounds, text, ink, font, DT_SINGLELINE | DT_VCENTER);
    });
}

fn sensor_color(channel: usize) -> u32 {
    if channel == 7 {
        appearance::rgb(255, 181, 90)
    } else {
        appearance::rgb(103, 205, 255)
    }
}

fn presence(sample: &sensors::Sample) -> u8 {
    sample
        .iter()
        .enumerate()
        .fold(0, |mask, (index, value)| mask | ((value.is_some() as u8) << index))
}

fn channel_name(channel: usize) -> String {
    match channel {
        6 => "Pump".into(),
        7 => "Coolant".into(),
        _ => format!("Fan #{}", channel + 1),
    }
}

fn measurement(channel: usize, value: Option<u16>) -> String {
    match (channel, value) {
        (7, Some(t)) => format!("{:.1} °C", f32::from(t) / 10.0),
        (7, None) => "— °C".into(),
        (_, Some(rpm)) => format!("{rpm} RPM"),
        (_, None) => "— RPM".into(),
    }
}

fn trace(dc: HDC, points: &[POINT], color: u32) {
    if let [point] = points {
        appearance::block(dc, [point.x - 1, point.y - 1, 3, 3], color);
    } else if !points.is_empty() {
        unsafe {
            let pen = CreatePen(PS_SOLID, 2, color);
            let old = SelectObject(dc, pen);
            Polyline(dc, points.as_ptr(), points.len() as i32);
            SelectObject(dc, old);
            DeleteObject(pen);
        }
    }
}

fn shade(dc: HDC, points: &[POINT], bottom: i32, color: u32) {
    if points.len() < 2 {
        return;
    }
    let mut region = points.to_vec();
    region.push(POINT {
        x: points[points.len() - 1].x,
        y: bottom,
    });
    region.push(POINT {
        x: points[0].x,
        y: bottom,
    });
    unsafe {
        let area = CreatePolygonRgn(region.as_ptr(), region.len() as i32, WINDING);
        let brush = CreateSolidBrush(color);
        FillRgn(dc, area, brush);
        DeleteObject(brush);
        DeleteObject(area);
    }
}

fn history_seconds(history: &VecDeque<(Instant, sensors::Sample)>) -> i32 {
    match (history.front(), history.back()) {
        (Some((first, _)), Some((last, _))) => last
            .duration_since(*first)
            .as_millis()
            .div_ceil(1000)
            .clamp(2, 60) as i32,
        _ => 2,
    }
}

fn draw_history(
    dc: HDC,
    [x, y, w, h]: [i32; 4],
    history: &VecDeque<(Instant, sensors::Sample)>,
    channel: usize,
    detailed: bool,
) {
    let Some((latest, _)) = history.back() else {
        return;
    };
    let values = history
        .iter()
        .filter_map(|(_, sample)| sample[channel])
        .map(i32::from);
    let (Some(min), Some(max)) = (values.clone().min(), values.max()) else {
        return;
    };
    let padding = if channel == 7 { 5 } else { (max / 20).max(10) };
    let low = (min - padding).max(0);
    let range = max + padding - low;
    let mut points = Vec::with_capacity(history.len());
    let ink = sensor_color(channel);
    let span = history_seconds(history) * 1000;
    let draw_segment = |points: &[POINT]| {
        if detailed {
            let fill = if channel == 7 {
                appearance::rgb(54, 36, 18)
            } else {
                appearance::rgb(16, 39, 52)
            };
            shade(dc, points, y + h, fill);
        }
        trace(dc, points, ink);
    };
    for (time, sample) in history {
        if let Some(value) = sample[channel] {
            points.push(POINT {
                x: x + w - (latest.duration_since(*time).as_millis() as i32 * w / span),
                y: y + h - h * (i32::from(value) - low) / range,
            });
        } else {
            draw_segment(&points);
            points.clear();
        }
    }
    draw_segment(&points);
    if detailed {
        if let Some(point) = points.last() {
            appearance::rounded(
                dc,
                appearance::rect([point.x - 3, point.y - 3, 7, 7]),
                ink,
                None,
                7,
            );
        }
    }
}

fn fan_bounds(index: usize) -> [i32; 4] {
    let width = (RIGHT - 247 - CARD_GAP * 3) / 4;
    [
        247 + index as i32 % 4 * (width + CARD_GAP),
        CARD_TOP + index as i32 / 4 * (CARD_HEIGHT + CARD_GAP),
        width,
        CARD_HEIGHT,
    ]
}

fn input_bounds(index: usize) -> [i32; 4] {
    if index < 6 {
        [
            FIELD_X + 75 * (index % 2) as i32,
            CHART_TOP + 105 + 32 * (index / 2) as i32,
            58,
            24,
        ]
    } else {
        [FIELD_X, CHART_TOP + 105, 94, 24]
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

pub fn owns_button(id: usize) -> bool {
    (FAN_CARDS..FAN_CARDS + 8).contains(&id) || (OPTIONS..OPTIONS + 8).contains(&id)
}

fn position(item: HWND, [x, y, width, height]: [i32; 4]) {
    unsafe {
        SetWindowPos(
            item,
            std::ptr::null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
}

pub fn handles(command: usize) -> bool {
    let id = command & 0xffff;
    let event = command >> 16;
    matches!(id, SAVE | VIEW | RUN)
        || owns_button(id)
        || ((PRESETS..PRESETS + 6).contains(&id) && event == CBN_SELCHANGE as usize)
        || ((POINT_FIELD..POINT_FIELD + 8).contains(&id) && event == EN_CHANGE as usize)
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
        assert!(valid_curve(Plan::default().custom));
        assert!(!valid_curve([(25, 45), (25, 65), (45, 100)]));
        assert!(!valid_curve([(25, 45), (35, 40), (45, 100)]));
    }

    #[test]
    fn fixed_targets_render_as_flat_lines_in_their_own_units() {
        let mut plan = Plan { fixed_percent: 40, fixed_rpm: 2500, ..Plan::default() };
        plan.presets[0] = FIXED_PERCENT;
        plan.presets[1] = FIXED_RPM;
        assert_eq!(plan.preview(0), ([(15, 40), (40, 40), (65, 40)], 100));
        assert_eq!(
            plan.preview(1),
            ([(15, 2500), (40, 2500), (65, 2500)], 2500)
        );
    }

    #[test]
    fn cooling_save_never_discards_an_unreadable_neighbor() {
        use std::io::ErrorKind;
        let one = "0C32-1\t0,1,2,3,4,5,22,37,33,68,48,96,53,1475";
        let other = one.replace("0C32", "0C1C");
        let valid = format!("{one}\n{other}");
        assert_eq!(plans_for_save(Ok(valid)).unwrap().len(), 2);
        assert!(plans_for_save(Ok(format!("{one}\n{one}"))).is_err());
        assert!(plans_for_save(Ok(format!("{one}\ntruncated"))).is_err());
        assert!(plans_for_save(Err(ErrorKind::PermissionDenied.into())).is_err());
        assert!(plans_for_save(Err(ErrorKind::NotFound.into())).unwrap().is_empty());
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

    #[test]
    fn presence_marks_only_ports_with_a_fan() {
        assert_eq!(presence(&[None; 8]), 0);
        assert_eq!(
            presence(&[Some(778), None, None, None, None, Some(788), None, None]),
            0b0010_0001
        );
    }

    #[test]
    fn cooling_cards_fit_above_the_chart() {
        for index in 0..8 {
            let [x, y, width, height] = fan_bounds(index);
            assert!(width >= 160);
            assert!(x + width <= RIGHT);
            assert!(y + height < CHART_TOP);
        }
    }
}
