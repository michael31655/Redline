use super::{appearance, control, set_text, text, wide, HWND};
use hidapi::HidApi;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};
use windows_sys::Win32::{
    Foundation::POINT, Graphics::Gdi::*, System::SystemInformation::GetSystemFirmwareTable,
    UI::WindowsAndMessaging::*,
};

const SELECT: usize = 510;
const SCAN: usize = 511;
const SAVE: usize = 512;
const PRESETS: usize = 520;
const FAN_CARDS: usize = 530;
const POINT_FIELD: usize = 540;
const PLAN_FILE: &str = "cooling-plans.txt";
const PRESET_NAMES: [&str; 4] = ["Quiet", "Balanced", "Performance", "Custom"];
type Curve = [(u8, u8); 3];

#[derive(Clone, Copy)]
struct Plan {
    presets: [u8; 6],
    custom: Curve,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            presets: [1; 6],
            custom: [(25, 40), (35, 65), (45, 100)],
        }
    }
}

impl Plan {
    fn curve(self, fan: usize) -> Curve {
        match self.presets[fan] {
            0 => [(25, 35), (35, 55), (45, 100)],
            1 => [(25, 40), (35, 70), (45, 100)],
            2 => [(25, 60), (35, 85), (45, 100)],
            _ => self.custom,
        }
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
                .collect::<Result<Vec<u8>, _>>()
                .ok()?;
            let presets: [u8; 6] = values.get(..6)?.try_into().ok()?;
            let curve = values.get(6..12)?;
            let custom = [
                (curve[0], curve[1]),
                (curve[2], curve[3]),
                (curve[4], curve[5]),
            ];
            (values.len() == 12 && presets.iter().all(|&preset| preset < 4) && valid_curve(custom))
                .then(|| (key.to_owned(), Plan { presets, custom }))
        })
        .collect()
}
const BOARD_HEADERS: &[&str] = &[
    "CPU_FAN", "CPU_OPT", "AIO_PUMP", "CHA_FAN1", "CHA_FAN2", "CHA_FAN3", "CHA_FAN4",
];

struct Source {
    name: String,
    header_names: Vec<String>,
    detail: &'static str,
    key: Option<String>,
}

fn baseboard() -> Option<String> {
    let provider = u32::from_be_bytes(*b"RSMB");
    let size = unsafe { GetSystemFirmwareTable(provider, 0, std::ptr::null_mut(), 0) };
    if !(8..=1024 * 1024).contains(&size) {
        return None;
    }
    let mut bytes = vec![0; size as usize];
    if unsafe { GetSystemFirmwareTable(provider, 0, bytes.as_mut_ptr(), size) } != size {
        return None;
    }
    let length = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    let mut table = bytes.get(8..8 + length)?;
    while table.len() >= 4 && table[0] != 127 {
        let body = usize::from(table[1]);
        if body < 4 {
            return None;
        }
        let strings = table.get(body..)?;
        let end = strings.windows(2).position(|end| end == [0, 0])?;
        if table[0] == 2 && body >= 6 {
            let product = usize::from(table[5]).checked_sub(1)?;
            let text = strings[..end].split(|&byte| byte == 0).nth(product)?;
            return Some(String::from_utf8_lossy(text).trim().to_owned());
        }
        table = strings.get(end + 2..)?;
    }
    None
}

fn detect() -> Vec<Source> {
    let board = baseboard();
    let listed = board
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case("ROG STRIX B850-F GAMING WIFI"));
    let mut sources = vec![Source {
        name: board.unwrap_or_else(|| "Motherboard".into()),
        header_names: if listed {
            BOARD_HEADERS.iter().map(|name| (*name).into()).collect()
        } else {
            Vec::new()
        },
        detail: if listed {
            "Header labels come from the detected board model. Windows did not report which headers are occupied."
        } else {
            "The board is listed for identification. Redline has no verified fan-header map for this model."
        },
        key: None,
    }];
    if let Ok(api) = HidApi::new() {
        for device in api
            .device_list()
            .filter(|device| device.vendor_id() == 0x1b1c && device.interface_number() == 0)
        {
            let (name, channels) = match device.product_id() {
                0x0c32 => ("Corsair Commander ST", 6),
                0x0c1c => ("Corsair Commander Core", 6),
                0x0c2a => ("Corsair Commander Core XT", 6),
                0x0c10 => ("Corsair Commander Pro", 6),
                _ => continue,
            };
            let suffix = sources
                .iter()
                .filter(|entry| entry.name.starts_with(name))
                .count()
                + 1;
            sources.push(Source {
                name: if suffix == 1 { name.into() } else { format!("{name} ({suffix})") },
                header_names: (1..=channels).map(|channel| format!("Fan channel {channel}")).collect(),
                detail: if device.product_id() == 0x0c32 {
                    "Commander ST detected. RPM, pump, and coolant readings remain with iCUE. Presets here are a local plan."
                } else {
                    "Controller detected over USB. This build shows the channel layout. Live RPM and speed controls are unavailable."
                },
                key: Some(format!("{:04X}-{suffix}", device.product_id())),
            });
        }
    }
    sources
}

pub struct Controls {
    window: HWND,
    widgets: Vec<HWND>,
    selector: HWND,
    title: HWND,
    list: HWND,
    detail: HWND,
    loaded: Cell<bool>,
    sources: RefCell<Vec<Source>>,
    planner: Vec<HWND>,
    channels: [HWND; 6],
    presets: [HWND; 6],
    points: [HWND; 6],
    chart_title: HWND,
    message: HWND,
    selected: Cell<usize>,
    plans: RefCell<BTreeMap<String, Plan>>,
    key: RefCell<Option<String>>,
    has_hub: Cell<bool>,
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
        let title = control(
            window,
            "STATIC",
            "",
            0,
            [269, 257, 669, 26],
            appearance::LABEL_CARD_HEADING,
        );
        let list = control(
            window,
            "STATIC",
            "",
            0,
            [270, 296, 650, 190],
            appearance::LABEL_CARD,
        );
        let detail = control(
            window,
            "STATIC",
            "",
            0,
            [270, 411, 650, 42],
            appearance::LABEL_CARD_MUTED,
        );
        let channels = std::array::from_fn(|index| {
            let [x, y, _, _] = fan_bounds(index);
            control(
                window,
                "BUTTON",
                &format!("Fan #{}", index + 1),
                WS_TABSTOP,
                [x + 7, y + 8, 86, 41],
                FAN_CARDS + index,
            )
        });
        let presets = std::array::from_fn(|index| {
            let [x, y, _, _] = fan_bounds(index);
            let picker = control(
                window,
                "COMBOBOX",
                "",
                WS_TABSTOP | CBS_DROPDOWNLIST as u32,
                [x + 101, y + 11, 110, 150],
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
        let save = control(
            window,
            "BUTTON",
            "Save cooling plan",
            WS_TABSTOP,
            [759, 670, 178, 36],
            SAVE,
        );
        let message = control(
            window,
            "STATIC",
            "",
            0,
            [267, 668, 474, 38],
            appearance::LABEL_MUTED,
        );
        let mut planner = vec![chart_title, edit_title, units, save, message];
        planner.extend(channels);
        planner.extend(presets);
        planner.extend(points);
        Self {
            window,
            widgets: vec![selector, scan, title, list, detail],
            selector,
            title,
            list,
            detail,
            loaded: Cell::new(false),
            sources: RefCell::new(Vec::new()),
            planner,
            channels,
            presets,
            points,
            chart_title,
            message,
            selected: Cell::new(0),
            plans: RefCell::new(BTreeMap::new()),
            key: RefCell::new(None),
            has_hub: Cell::new(false),
        }
    }

    pub fn show(&self, visible: bool) {
        for &widget in &self.widgets {
            unsafe { ShowWindow(widget, if visible { SW_SHOWNA } else { SW_HIDE }) };
        }
        if visible && !self.loaded.replace(true) {
            self.plans.replace(load_plans());
            self.refresh();
        }
        self.show_planner(visible);
    }

    pub fn handle(&self, command: usize) {
        let id = command & 0xffff;
        match id {
            SCAN => self.refresh(),
            SELECT => self.show_source(),
            SAVE => {
                let result = self.save_plan();
                let message = result.map_or_else(
                    |error| error.to_string(),
                    |()| "Cooling plan saved to Documents.".into(),
                );
                set_text(self.message, &message);
            }
            id if (FAN_CARDS..FAN_CARDS + 6).contains(&id) => {
                self.selected.set(id - FAN_CARDS);
                self.update_title();
            }
            id if (PRESETS..PRESETS + 6).contains(&id) => {
                self.selected.set(id - PRESETS);
                self.update_title();
            }
            _ => unsafe {
                InvalidateRect(self.window, std::ptr::null(), 1);
            },
        }
    }

    fn refresh(&self) {
        let sources = detect();
        let selected = if sources.len() > 1 { 1 } else { 0 };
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
            set_text(self.title, &source.name);
            set_text(self.list, &source.header_names.join("\r\n"));
            set_text(self.detail, source.detail);
            self.has_hub.set(source.key.is_some());
            self.key.replace(source.key.clone());
            let plan = source
                .key
                .as_ref()
                .and_then(|key| self.plans.borrow().get(key).copied())
                .unwrap_or_default();
            for (control, preset) in self.presets.into_iter().zip(plan.presets) {
                unsafe { SendMessageW(control, CB_SETCURSEL, preset as usize, 0) };
            }
            for (index, (temperature, speed)) in plan.custom.into_iter().enumerate() {
                set_text(self.points[2 * index], &temperature.to_string());
                set_text(self.points[2 * index + 1], &speed.to_string());
            }
            self.selected.set(0);
            set_text(self.message, "");
            self.show_planner(true);
            self.update_title();
        }
    }

    fn show_planner(&self, visible: bool) {
        let hub = self.has_hub.get();
        unsafe {
            ShowWindow(self.list, if visible && !hub { SW_SHOWNA } else { SW_HIDE });
        }
        for &item in &self.planner {
            unsafe {
                ShowWindow(item, if visible && hub { SW_SHOWNA } else { SW_HIDE });
            }
        }
    }

    fn update_title(&self) {
        set_text(
            self.chart_title,
            &format!("Fan #{} · Cooling plan preview", self.selected.get() + 1),
        );
        for &channel in &self.channels {
            unsafe { InvalidateRect(channel, std::ptr::null(), 0) };
        }
        unsafe { InvalidateRect(self.window, std::ptr::null(), 1) };
    }

    fn current_plan(&self) -> crate::Result<Plan> {
        let mut plan = Plan::default();
        for (control, preset) in self.presets.into_iter().zip(&mut plan.presets) {
            let value = unsafe { SendMessageW(control, CB_GETCURSEL, 0, 0) };
            *preset = u8::try_from(value)
                .ok()
                .filter(|value| *value < 4)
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
        Ok(plan)
    }

    fn save_plan(&self) -> crate::Result<()> {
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
                    .chain(plan.custom.into_iter().flat_map(|(t, p)| [t, p]));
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

    pub fn paint(&self, dc: HDC) {
        appearance::card(
            dc,
            [247, 178, 713, if self.has_hub.get() { 278 } else { 300 }],
        );
        appearance::block(dc, [269, 247, 666, 1], appearance::OUTLINE);
        if !self.has_hub.get() {
            return;
        }
        for index in 0..6 {
            let bounds = fan_bounds(index);
            appearance::beveled(
                dc,
                bounds,
                appearance::FIELD,
                if self.selected.get() == index {
                    appearance::ACCENT
                } else {
                    appearance::OUTLINE
                },
                8,
            );
        }
        appearance::card(dc, [247, 464, 713, 198]);
        for x in [477, 568, 659, 750, 841, 932] {
            appearance::block(dc, [x, 515, 1, 117], appearance::OUTLINE);
        }
        for y in [515, 544, 573, 602, 631] {
            appearance::block(dc, [477, y, 455, 1], appearance::OUTLINE);
        }
        let Ok(plan) = self.current_plan() else {
            return;
        };
        let points = plan.curve(self.selected.get()).map(|(temp, speed)| POINT {
            x: 477 + 455 * i32::from(temp - 15) / 50,
            y: 631 - 116 * i32::from(speed - 30) / 70,
        });
        unsafe {
            let pen = CreatePen(PS_SOLID, 2, appearance::ACCENT);
            let old = SelectObject(dc, pen);
            Polyline(dc, points.as_ptr(), points.len() as i32);
            SelectObject(dc, old);
            DeleteObject(pen);
        }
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

fn fan_bounds(index: usize) -> [i32; 4] {
    [
        267 + (index % 3) as i32 * 226,
        283 + (index / 3) as i32 * 61,
        219,
        55,
    ]
}

pub fn handles(command: usize) -> bool {
    let id = command & 0xffff;
    let event = command >> 16;
    matches!(id, SCAN | SAVE)
        || (FAN_CARDS..FAN_CARDS + 6).contains(&id)
        || ((id == SELECT || (PRESETS..PRESETS + 6).contains(&id))
            && event == CBN_SELCHANGE as usize)
        || ((POINT_FIELD..POINT_FIELD + 6).contains(&id) && event == EN_CHANGE as usize)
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
}
