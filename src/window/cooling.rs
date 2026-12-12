mod sensors;
use super::{appearance, control, set_text, text, wide, HWND};
use hidapi::HidApi;
use sensors::drive;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    time::Instant,
};
use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub const TIMER: usize = 944;
const VIEW: usize = 513;
const RUN: usize = 514;
const OPTIONS: usize = 550;
const SELECT: usize = 510;
const SCAN: usize = 511;
const SAVE: usize = 512;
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

pub fn stop_control() {
    if let Err(error) = drive::stop() {
        crate::settings::log("cooling-stop", error);
    }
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

fn load_plans() -> BTreeMap<String, Plan> {
    let Ok(path) = crate::profile_path() else {
        return BTreeMap::new();
    };
    let Ok(file) = std::fs::read_to_string(path.with_file_name(PLAN_FILE)) else {
        return BTreeMap::new();
    };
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
                && (1..=6000).contains(&plan.fixed_rpm)
                && valid_curve(custom))
            .then(|| (key.to_owned(), plan))
        })
        .collect()
}
struct Source {
    controller: Option<sensors::Controller>,
    name: String,
    key: String,
}

fn detect() -> Vec<Source> {
    let mut sources: Vec<Source> = Vec::new();
    if let Ok(api) = HidApi::new() {
        for device in api
            .device_list()
            .filter(|device| device.vendor_id() == 0x1b1c && device.interface_number() == 0)
        {
            let name = match device.product_id() {
                0x0c32 => "Corsair Commander ST",
                0x0c1c => "Corsair Commander Core",
                0x0c2a => "Corsair Commander Core XT",
                0x0c10 => "Corsair Commander Pro",
                _ => continue,
            };
            let suffix = sources
                .iter()
                .filter(|entry| entry.name.starts_with(name))
                .count()
                + 1;
            sources.push(Source {
                name: if suffix == 1 {
                    name.into()
                } else {
                    format!("{name} ({suffix})")
                },
                controller: (device.product_id() != 0x0c10).then(|| sensors::Controller {
                    path: device.path().to_owned(),
                    pump: matches!(device.product_id(), 0x0c32 | 0x0c1c),
                }),
                key: format!("{:04X}-{suffix}", device.product_id()),
            });
        }
    }
    sources
}

pub struct Controls {
    window: HWND,
    widgets: Vec<HWND>,
    selector: HWND,
    scan: HWND,
    monitor: RefCell<Option<sensors::Monitor>>,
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
    save: HWND,
    run: HWND,
    chart_title: HWND,
    message: HWND,
    selected: Cell<usize>,
    plans: RefCell<BTreeMap<String, Plan>>,
    key: RefCell<Option<String>>,
    has_hub: Cell<bool>,
    width: Cell<i32>,
}

impl Controls {
    pub fn new(window: HWND) -> Self {
        let selector = control(
            window,
            "COMBOBOX",
            "",
            WS_TABSTOP | CBS_DROPDOWNLIST as u32,
            [269, 203, 465, 200],
            SELECT,
        );
        let scan = control(
            window,
            "BUTTON",
            "Scan again",
            WS_TABSTOP,
            [803, 199, 132, 35],
            SCAN,
        );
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
        let save = control(
            window,
            "BUTTON",
            "Save plan",
            WS_TABSTOP,
            [759, 670, 178, 36],
            SAVE,
        );
        let run = control(window, "BUTTON", "Run fans", WS_TABSTOP, [0; 4], RUN);
        let message = control(
            window,
            "STATIC",
            "",
            0,
            [267, 668, 474, 38],
            appearance::LABEL_MUTED,
        );
        let mut planner = vec![chart_title, edit_title, units, save, run, message];
        planner.push(view);
        planner.extend(options);
        planner.extend(channels);
        planner.extend(presets);
        planner.extend(points);
        planner.extend(fixed);
        Self {
            window,
            widgets: vec![selector, scan, detail],
            selector,
            scan,
            monitor: RefCell::new(None),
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
            save,
            run,
            chart_title,
            message,
            selected: Cell::new(0),
            plans: RefCell::new(BTreeMap::new()),
            key: RefCell::new(None),
            has_hub: Cell::new(false),
            width: Cell::new(0),
        }
    }

    pub fn show(&self, visible: bool) {
        for &widget in &self.widgets {
            unsafe { ShowWindow(widget, if visible { SW_SHOWNA } else { SW_HIDE }) };
        }
        if visible {
            if !self.loaded.replace(true) {
                self.plans.replace(load_plans());
                self.refresh();
            } else {
                self.start_monitor();
            }
        } else {
            self.stop_monitor();
        }
        self.show_planner(visible);
    }

    fn stop_monitor(&self) {
        unsafe { KillTimer(self.window, TIMER) };
        self.monitor.replace(None);
        self.history.borrow_mut().clear();
    }

    fn start_monitor(&self) {
        self.stop_monitor();
        let index = unsafe { SendMessageW(self.selector, CB_GETCURSEL, 0, 0) };
        let sources = self.sources.borrow();
        let Some(source) = sources.get(index as usize) else {
            return;
        };
        self.pump
            .set(source.controller.as_ref().is_some_and(|device| device.pump));
        if let Some(controller) = &source.controller {
            let active = drive::matches(controller);
            set_text(self.run, if active { "Use firmware" } else { "Run fans" });
            set_text(
                self.detail,
                if active {
                    "Redline fan control"
                } else {
                    "Reading sensors…"
                },
            );
            if !active {
                self.monitor.replace(Some(controller.clone().monitor()));
            }
            unsafe { SetTimer(self.window, TIMER, 400, None) };
        } else {
            set_text(self.detail, "Live sensors unavailable on Commander Pro.");
        }
    }

    pub fn tick(&self) {
        if drive::finished() {
            let error = drive::stop().err().unwrap_or("Fan control stopped.");
            self.start_monitor();
            self.notice(error);
            return;
        }
        let monitor = self.monitor.borrow();
        let reading = if let Some(monitor) = monitor.as_ref() {
            match monitor.readings.try_recv() {
                Ok(reading) => reading,
                Err(std::sync::mpsc::TryRecvError::Empty) => return,
                Err(_) => {
                    unsafe { KillTimer(self.window, TIMER) };
                    Err("Sensor connection lost. Scan again.")
                }
            }
        } else {
            let Some(reading) = drive::latest() else {
                return;
            };
            reading
        };
        let mut history = self.history.borrow_mut();
        let now = Instant::now();
        history.retain(|(time, _)| now.duration_since(*time).as_secs() < 60);
        history.push_back((now, reading.unwrap_or([None; 8])));
        drop(history);
        set_text(
            self.detail,
            reading.err().unwrap_or(if monitor.is_none() {
                "Redline is controlling the fans"
            } else {
                "Live readings every 2 s  ·  Preview"
            }),
        );
        for &card in &self.channels {
            unsafe { InvalidateRect(card, std::ptr::null(), 0) };
        }
        if !self.preview.get() {
            unsafe { InvalidateRect(self.window, &appearance::rect(self.graph_bounds()), 1) };
        }
    }

    pub fn resize(&self, width: i32) {
        if self.width.replace(width) == width {
            return;
        }
        let right = right_edge(width);
        let chart = chart_top(width);
        for (item, bounds) in [
            (self.selector, [247, 172, right - 395, 190]),
            (self.scan, [right - 132, 169, 132, 35]),
            (self.detail, [247, 207, right - 247, 38]),
            (self.chart_title, [424, chart + 13, right - 575, 26]),
            (self.view, [right - 139, chart + 10, 125, 32]),
            (self.save, [right - 255, chart + 306, 112, 36]),
            (self.run, [right - 133, chart + 306, 133, 36]),
            (self.message, [247, chart + 304, right - 512, 42]),
        ] {
            position(item, bounds);
        }
        for index in 0..8 {
            let [x, y, card_width, card_height] = fan_bounds(width, index);
            let compact = width < 660;
            let selector_width = if compact {
                card_width - 18
            } else {
                (card_width / 2).max(158)
            };
            let mut sensor = [x + 3, y + 3, card_width - 6, card_height - 6];
            if index < 6 {
                if compact {
                    sensor[3] -= 35;
                } else {
                    sensor[2] -= selector_width + 10;
                }
                position(
                    self.presets[index],
                    [
                        x + card_width - selector_width - 9,
                        y + if compact { 64 } else { 20 },
                        selector_width,
                        265,
                    ],
                );
            }
            position(self.channels[index], sensor);
            position(
                self.options[index],
                [257, chart + 42 + index as i32 * 31, 136, 28],
            );
        }
        self.layout_inputs();
        unsafe { InvalidateRect(self.window, std::ptr::null(), 1) };
    }

    fn layout_inputs(&self) {
        let width = self.width.get();
        let chart = chart_top(width);
        let compact = width < 795;
        let top = chart + if compact { 166 } else { 64 };
        let x = 424;
        position(self.edit_title, [x, top, 166, 22]);
        position(self.units, [x, top + 23, 176, 22]);
        for (index, &point) in self.points.iter().enumerate() {
            let (col, row) = if compact {
                (index / 2, index % 2)
            } else {
                (index % 2, index / 2)
            };
            position(
                point,
                [x + 75 * col as i32, top + 50 + 32 * row as i32, 58, 24],
            );
        }
        for &field in &self.fixed {
            position(field, [x, top + 50, 94, 24]);
        }
    }

    fn notice(&self, message: &str) {
        unsafe {
            MessageBoxW(
                self.window,
                wide(message).as_ptr(),
                wide("Redline Cooling").as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            )
        };
    }

    fn toggle_control(&self) -> crate::Result<()> {
        let index = unsafe { SendMessageW(self.selector, CB_GETCURSEL, 0, 0) };
        let controller = self
            .sources
            .borrow()
            .get(index as usize)
            .and_then(|source| source.controller.clone())
            .ok_or("Choose a supported controller.")?;
        if drive::matches(&controller) {
            let result = drive::stop();
            self.start_monitor();
            result?;
            set_text(self.message, "Firmware control restored.");
        } else {
            let plan = self.current_plan()?;
            let message = wide("Use this plan for all connected fans while Redline runs, including in the tray?\n\nThis switches the cooler to software mode and may affect lighting. Exit iCUE first. Firmware resumes on exit.\n\nFixed RPM uses feedback. Minimum duty is 30% except Zero RPM. Full speed overrides all presets at 45 °C coolant.");
            if unsafe {
                MessageBoxW(
                    self.window,
                    message.as_ptr(),
                    wide("Run fan control").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                )
            } != IDYES
            {
                return Ok(());
            }
            drive::start(controller, plan)?;
            self.start_monitor();
            set_text(self.message, "Running the applied plan.");
        }
        Ok(())
    }

    pub fn handle(&self, command: usize) {
        let id = command & 0xffff;
        match id {
            SCAN => self.refresh(),
            SELECT => self.show_source(),
            RUN => {
                if let Err(error) = self.toggle_control() {
                    self.notice(&error.to_string());
                }
            }
            SAVE => {
                let result = self.save_plan();
                let message = result
                    .map_or_else(|error| error.to_string(), |()| "Cooling plan saved.".into());
                set_text(self.message, &message);
            }
            VIEW => {
                self.preview.set(!self.preview.get());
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

    fn refresh(&self) {
        let sources = detect();
        let selected = sources
            .iter()
            .position(|source| Some(&source.key) == self.key.borrow().as_ref())
            .unwrap_or(0);
        unsafe {
            SendMessageW(self.selector, CB_RESETCONTENT, 0, 0);
            for source in &sources {
                SendMessageW(
                    self.selector,
                    CB_ADDSTRING,
                    0,
                    wide(&source.name).as_ptr() as isize,
                );
            }
            SendMessageW(self.selector, CB_SETCURSEL, selected, 0);
        }
        self.sources.replace(sources);
        self.show_source();
    }

    fn show_source(&self) {
        let index = unsafe { SendMessageW(self.selector, CB_GETCURSEL, 0, 0) };
        if let Some(source) = self.sources.borrow().get(index as usize) {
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
            set_text(self.message, "Save stores a local plan.");
            self.show_planner(true);
            self.update_title();
        } else {
            self.stop_monitor();
            self.has_hub.set(false);
            self.key.replace(None);
            self.show_planner(true);
            set_text(
                self.detail,
                "No supported USB fan controller found. Connect a controller and scan again.",
            );
            unsafe { InvalidateRect(self.window, std::ptr::null(), 1) };
        }
    }

    fn show_planner(&self, visible: bool) {
        let hub = self.has_hub.get();
        for &item in &self.planner {
            unsafe {
                ShowWindow(item, if visible && hub { SW_SHOWNA } else { SW_HIDE });
            }
        }
        if visible && hub {
            unsafe { ShowWindow(self.run, if self.pump.get() { SW_SHOWNA } else { SW_HIDE }) };
            for &card in &self.channels[6..] {
                unsafe { ShowWindow(card, if self.pump.get() { SW_SHOWNA } else { SW_HIDE }) };
            }
            self.show_editor();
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
            FIXED_PERCENT => ("Fixed %", "Fan duty (0–100%)"),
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
        plan.fixed_percent = text(self.fixed[0])
            .parse::<u8>()
            .ok()
            .filter(|value| *value <= 100)
            .ok_or("Fixed percent must be a whole number from 0 to 100.")?;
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
        let key = self
            .key
            .borrow()
            .clone()
            .ok_or("Select a Corsair cooling unit")?;
        let plan = self.current_plan()?;
        let mut plans = self.plans.borrow().clone();
        plans.insert(key, plan);
        let lines = plans
            .iter()
            .map(|(key, plan)| {
                let numbers = plan
                    .presets
                    .into_iter()
                    .chain(plan.custom.into_iter().flat_map(|(t, p)| [t, p]))
                    .chain([plan.fixed_percent])
                    .map(u16::from)
                    .chain([plan.fixed_rpm]);
                format!(
                    "{key}\t{}",
                    numbers
                        .map(|number| number.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        crate::devices::put_file(PLAN_FILE, &lines)?;
        self.plans.replace(plans);
        Ok(())
    }

    fn graph_bounds(&self) -> [i32; 4] {
        let width = self.width.get();
        let inputs = self.preview.get()
            && matches!(self.selected_preset(), CUSTOM | FIXED_PERCENT | FIXED_RPM);
        let x = if inputs && width >= 795 { 615 } else { 425 };
        let height = if inputs && width < 795 { 105 } else { 222 };
        [x, chart_top(width) + 55, right_edge(width) - x - 17, height]
    }

    pub fn draw_button(&self, item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
        let dc = item.hDC;
        let id = item.CtlID as usize;
        let width = item.rcItem.right;
        let height = item.rcItem.bottom;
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
            [10, 2, width - 16, 21],
            &channel_name(channel),
            appearance::TEXT,
            false,
        );
        label(
            dc,
            [10, 22, width - 16, 24],
            &measurement(channel, current),
            ink,
            true,
        );
        if channel >= 6 && width > 285 {
            label(
                dc,
                [width - 115, 0, 105, 44],
                "Sensor only",
                appearance::MUTED,
                false,
            );
        }
        draw_history(
            dc,
            [9, 47, width - 18, height - 50],
            &history,
            channel,
            false,
        );
    }

    pub fn paint(&self, dc: HDC) {
        let width = self.width.get().max(490);
        let right = right_edge(width);
        if !self.has_hub.get() {
            return;
        }
        for index in 0..if self.pump.get() { 8 } else { 6 } {
            let edge = if self.selected.get() == index {
                appearance::ACCENT
            } else {
                appearance::OUTLINE
            };
            appearance::beveled(dc, fan_bounds(width, index), appearance::FIELD, edge, 5);
        }
        let chart = chart_top(width);
        appearance::card(dc, [247, chart, 156, 295]);
        appearance::card(dc, [411, chart, right - 411, 295]);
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
                let top = chart + 53 + row as i32 * 71;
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
        if !self.preview.get() {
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
                [x, y + h - 21, w - 60, 21],
                &format!("{} seconds ago", history_seconds(&history)),
                appearance::MUTED,
                false,
            );
            label(
                dc,
                [x + w - 38, y + h - 21, 38, 21],
                "Now",
                appearance::MUTED,
                false,
            );
            return;
        }
        for &field in self.points.iter().chain(&self.fixed) {
            unsafe {
                if GetWindowLongW(field, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
                    continue;
                }
                let mut rect = Default::default();
                GetWindowRect(field, &mut rect);
                MapWindowPoints(
                    std::ptr::null_mut(),
                    self.window,
                    (&mut rect as *mut windows_sys::Win32::Foundation::RECT).cast(),
                    2,
                );
                InflateRect(&mut rect, 3, 2);
                appearance::rounded(dc, rect, appearance::FIELD, Some(appearance::OUTLINE), 6);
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
    appearance::draw_text(
        dc,
        bounds,
        text,
        ink,
        font,
        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
    );
}

fn sensor_color(channel: usize) -> u32 {
    if channel == 7 {
        appearance::rgb(255, 181, 90)
    } else {
        appearance::rgb(103, 205, 255)
    }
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

fn right_edge(width: i32) -> i32 {
    super::panels::SIDEBAR_WIDTH + width - 25
}

fn fan_bounds(width: i32, index: usize) -> [i32; 4] {
    let card = (right_edge(width) - 247 - 12) / 2;
    let height = if width < 660 { 102 } else { 72 };
    [
        247 + index as i32 / 4 * (card + 12),
        245 + index as i32 % 4 * (height + 8),
        card,
        height,
    ]
}

fn chart_top(width: i32) -> i32 {
    let [_, y, _, height] = fan_bounds(width, 3);
    y + height + 14
}

pub fn height(width: i32) -> i32 {
    chart_top(width) + 360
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
    matches!(id, SCAN | SAVE | VIEW | RUN)
        || owns_button(id)
        || ((id == SELECT || (PRESETS..PRESETS + 6).contains(&id))
            && event == CBN_SELCHANGE as usize)
        || ((POINT_FIELD..POINT_FIELD + 8).contains(&id) && event == EN_CHANGE as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cooling_preview_rejects_unordered_curves() {
        assert!(valid_curve(Plan::default().custom));
        assert!(!valid_curve([(25, 45), (25, 65), (45, 100)]));
        assert!(!valid_curve([(25, 45), (35, 40), (45, 100)]));
    }

    #[test]
    fn fixed_targets_render_as_flat_lines_in_their_own_units() {
        let mut plan = Plan::default();
        plan.fixed_percent = 40;
        plan.fixed_rpm = 2500;
        plan.presets[0] = FIXED_PERCENT;
        plan.presets[1] = FIXED_RPM;
        assert_eq!(plan.preview(0), ([(15, 40), (40, 40), (65, 40)], 100));
        assert_eq!(
            plan.preview(1),
            ([(15, 2500), (40, 2500), (65, 2500)], 2500)
        );
    }

    #[test]
    fn cooling_cards_reflow_and_keep_a_wide_dropdown() {
        let wide = fan_bounds(760, 2);
        let narrow = fan_bounds(490, 2);
        assert_eq!(wide[1], fan_bounds(760, 6)[1]);
        assert!(wide[0] < fan_bounds(760, 6)[0]);
        assert_eq!(fan_bounds(760, 3)[1], fan_bounds(760, 7)[1]);
        assert!(narrow[1] > fan_bounds(490, 0)[1]);
        assert!(narrow[2] - 20 >= 180);
        assert!(height(490) > height(760));
    }
}
