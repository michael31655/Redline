use super::{appearance, color_picker, control, cooling, profile_backup, set_text, HWND};
use crate::{hardware::aio::{self, Manifest, Model, Point, Zone}, Color, Result};
use std::{
    cell::{Cell, OnceCell, RefCell},
    ptr::{null, null_mut},
    rc::Rc,
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::{LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    UI::{
        Controls::DRAWITEMSTRUCT,
        Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetFocus},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

mod ram_hardware;
pub(crate) use ram_hardware::check_ram_driver;

pub const RAM: usize = 178;
pub const PUMP: usize = 179;
pub const SAVE: usize = 1300;
const PICK: usize = 1301;
const SWATCH_VALUE: usize = 1302;
const ALL: usize = 1303;
const GROUP: usize = 1304;
const SHOW_EXTRA: usize = 1308;
const RAM_LED: usize = 1320;
const PUMP_LED: usize = 0x2400;
pub const TIMER: usize = 950;
pub const POINTER_DOWN: u32 = WM_APP + 46;
const RAM_FILE: &str = "ram-leds.txt";
const PUMP_FILE: &str = "pump-leds.txt";
const OFF: Color = [0; 3];
const RAM_LEDS: usize = 24;
const MAP: [i32; 4] = [247, 174, 454, 369];
const TOOLS: [i32; 4] = [718, 174, 240, 369];
const PUMP_SURFACE: u32 = appearance::rgb(21, 22, 25);

pub fn is_page(page: usize) -> bool {
    matches!(page, RAM | PUMP)
}

pub fn handles(id: usize) -> bool {
    matches!(id, SAVE | PICK | ALL | SHOW_EXTRA)
        || (GROUP..GROUP + 4).contains(&id)
        || led_index(id).is_some()
}

pub fn draws(id: usize) -> bool {
    id == PICK || led_index(id).is_some()
}

fn led_index(id: usize) -> Option<usize> {
    if (RAM_LED..RAM_LED + RAM_LEDS).contains(&id) {
        Some(id - RAM_LED)
    } else if (PUMP_LED..PUMP_LED + aio::MAX_LAYOUTS * aio::MAX_LEDS).contains(&id) {
        Some((id - PUMP_LED) % aio::MAX_LEDS)
    } else {
        None
    }
}

pub fn parse_colors(input: &str, ram: bool) -> Result<Vec<Color>> {
    let body = if ram { input } else { pump_body(input)?.1 };
    let mut entries = body.split_whitespace();
    let count: usize = entries.next().ok_or("Missing LED count.")?.parse()?;
    if (ram && count != RAM_LEDS) || (!ram && !(1..=aio::MAX_LEDS).contains(&count)) {
        return Err("This preset does not match the supported LED layout.".into());
    }
    let colors = (0..count)
        .map(|_| crate::parse_color(entries.next().ok_or("Missing LED color.")?))
        .collect::<Result<Vec<_>>>()?;
    if entries.next().is_some() {
        return Err("The LED preset contains unexpected data.".into());
    }
    Ok(colors)
}

fn encode(frame: &[Color]) -> String {
    let mut value = format!("{}\n", frame.len());
    for &color in frame {
        value.push_str(&crate::format_color(Some(color)));
        value.push('\n');
    }
    value
}

fn load(file: &str, ram: bool) -> Result<Vec<Color>> {
    let path = crate::profile_path()?.with_file_name(file);
    match std::fs::read_to_string(path) {
        Ok(value) => parse_colors(&value, ram),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

fn pump_body(input: &str) -> Result<(Option<&str>, &str)> {
    let Some(header) = input.strip_prefix("aio-model ") else {
        return Ok((None, input));
    };
    let (model, colors) = header.lines().next().zip(header.split_once(char::from(10)).map(|(_, colors)| colors))
        .ok_or("Missing AIO model header.")?;
    if !aio::valid_model_id(model) {
        return Err("Invalid AIO model ID in preset.".into());
    }
    Ok((Some(model), colors))
}

fn colors_for_model(input: &str, model: &Model) -> Result<Vec<Color>> {
    let (owner, _) = pump_body(input)?;
    if !owner.map_or(model.accepts_legacy, |owner| owner == model.id) {
        return Err("This pump preset belongs to a different AIO model.".into());
    }
    parse_colors(input, false)
}

pub fn load_pump(model: &Model) -> Result<Vec<Color>> {
    let path = crate::profile_path()?.with_file_name(PUMP_FILE);
    match std::fs::read_to_string(path) {
        Ok(value) => colors_for_model(&value, model),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

struct Editor {
    colors: Vec<Color>,
    selected: Vec<bool>,
    preview: Option<Color>,
}

struct LedDrag {
    origin: POINT,
    original: Vec<bool>,
    widgets: Vec<(usize, HWND, RECT)>,
    additive: bool,
    marquee: Option<RECT>,
}

fn pointer(l: LPARAM) -> POINT {
    POINT { x: i32::from(l as i16), y: i32::from((l >> 16) as i16) }
}

fn inside(rect: RECT, point: POINT) -> bool {
    (rect.left..rect.right).contains(&point.x) && (rect.top..rect.bottom).contains(&point.y)
}

fn intersects(a: RECT, b: RECT) -> bool {
    a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top
}

unsafe extern "system" fn led_pointer(
    window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, parent: usize,
) -> LRESULT {
    if matches!(message, WM_LBUTTONDOWN | WM_LBUTTONDBLCLK) {
        let dashboard = parent as HWND;
        let mut point = pointer(l);
        unsafe {
            SetFocus(window);
            MapWindowPoints(window, dashboard, &mut point, 1);
            let l = ((u32::from(point.y as u16) << 16) | u32::from(point.x as u16)) as LPARAM;
            SendMessageW(dashboard, POINTER_DOWN, w, l)
        }
    } else {
        unsafe { DefSubclassProc(window, message, w, l) }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum Dimm {
    #[default]
    Unknown,
    Empty,
    Rgb,
    Unsupported,
}

impl Dimm {
    fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Editable",
            Self::Empty => "Empty",
            Self::Rgb => "Installed",
            Self::Unsupported => "Other RAM",
        }
    }
}

impl Editor {
    fn new(mut colors: Vec<Color>, count: usize) -> Self {
        colors.resize(count, OFF);
        Self {
            colors,
            selected: vec![false; count],
            preview: None,
        }
    }

    fn overlay(&self, color: Color) -> Vec<Color> {
        self.colors
            .iter()
            .zip(&self.selected)
            .map(|(&entry, &selected)| if selected { color } else { entry })
            .collect()
    }

    fn select(&mut self, id: usize, points: Option<&[Point]>, extra: bool) {
        if let Some(index) = led_index(id) {
            if let Some(value) = self.selected.get_mut(index) {
                *value = !*value;
            }
            return;
        }
        if let Some(points) = points {
            for (selected, point) in self.selected.iter_mut().zip(points) {
                *selected = match id {
                    ALL => extra || point.zone != Zone::Extra,
                    GROUP => point.zone == Zone::Center,
                    id if id == GROUP + 1 => point.zone == Zone::Perimeter,
                    _ => false,
                };
            }
        } else if id == ALL {
            self.selected.fill(true);
        } else if (GROUP..GROUP + 4).contains(&id) {
            self.selected.fill(false);
            self.selected[(id - GROUP) * 6..(id - GROUP + 1) * 6].fill(true);
        }
    }
}

struct PumpMap {
    points: Vec<Point>,
    widgets: Vec<HWND>,
}

struct PumpMaps {
    model: Model,
    layouts: Vec<PumpMap>,
}

pub struct Controls {
    dashboard: HWND,
    common: Vec<HWND>,
    groups: [HWND; 4],
    ram_leds: Vec<HWND>,
    pump_maps: OnceCell<std::result::Result<PumpMaps, String>>,
    hardware: HWND,
    status: HWND,
    selection: HWND,
    pick: HWND,
    swatch: HWND,
    ram: Rc<RefCell<Editor>>,
    pump: Rc<RefCell<Editor>>,
    pump_count: Cell<usize>,
    probe:
        RefCell<Option<mpsc::Receiver<std::result::Result<cooling::PumpLighting, String>>>>,
    pending: Cell<Option<u32>>,
    dimms: [HWND; 4],
    dimm_state: [HWND; 4],
    ram_apply: RefCell<Option<mpsc::Receiver<std::result::Result<usize, String>>>>,
    ram_live: Cell<bool>,
    extra: HWND,
    extra_open: Cell<bool>,
    drag: RefCell<Option<LedDrag>>,
}

impl Controls {
    pub fn new(dashboard: HWND) -> Self {
        let button =
            |name: &str, bounds, id| control(dashboard, "BUTTON", name, WS_TABSTOP, bounds, id);
        let led_button = |name: &str, bounds, id| {
            let widget = button(name, bounds, id);
            unsafe { SetWindowSubclass(widget, Some(led_pointer), 1, dashboard as usize) };
            widget
        };
        let label =
            |name: &str, bounds, style| control(dashboard, "STATIC", name, 0, bounds, style);
        let hardware = label("", [269, 558, 670, 42], appearance::LABEL_MUTED);
        let status = label("", [269, 627, 508, 49], appearance::LABEL_MUTED);
        let selection = label("", [740, 464, 192, 27], appearance::LABEL_CARD_MUTED);
        let pick = button("Choose color", [740, 358, 140, 46], PICK);
        let swatch = control(dashboard, "EDIT", "#E12431", 0, [0; 4], SWATCH_VALUE);
        unsafe { ShowWindow(swatch, SW_HIDE) };
        let common = vec![
            hardware,
            status,
            selection,
            pick,
            label(
                "LED selection",
                [740, 196, 195, 28],
                appearance::LABEL_CARD_HEADING,
            ),
            button("Select all", [740, 232, 196, 34], ALL),
        ];
        let groups = std::array::from_fn(|index| {
            button(
                "",
                [
                    740 + (index % 2) as i32 * 103,
                    278 + (index / 2) as i32 * 41,
                    93,
                    33,
                ],
                GROUP + index,
            )
        });
        let extra = button("Show extra channels", [740, 320, 196, 30], SHOW_EXTRA);
        let dimms = std::array::from_fn(|slot| {
            label(
                &format!("DIMM {}", slot + 1),
                [299 + slot as i32 * 97, 198, 78, 25],
                appearance::LABEL_CARD_HEADING,
            )
        });
        let dimm_state = std::array::from_fn(|slot| {
            label(
                "",
                [304 + slot as i32 * 97, 515, 76, 23],
                appearance::LABEL_CARD_MUTED,
            )
        });
        let ram_leds = (0..RAM_LEDS)
            .map(|index| {
                led_button(
                    &format!("DIMM {}, LED {}", index / 6 + 1, index % 6 + 1),
                    [
                        319 + (index / 6) as i32 * 97,
                        247 + (index % 6) as i32 * 42,
                        29,
                        29,
                    ],
                    RAM_LED + index,
                )
            })
            .collect();

        let controls = Self {
            dashboard,
            common,
            groups,
            ram_leds,
            pump_maps: OnceCell::new(),
            hardware,
            status,
            selection,
            pick,
            swatch,
            ram: Rc::new(RefCell::new(Editor::new(
                load(RAM_FILE, true).unwrap_or_default(),
                RAM_LEDS,
            ))),
            pump: Rc::new(RefCell::new(Editor::new(Vec::new(), 0))),
            pump_count: Cell::new(0),
            probe: RefCell::new(None),
            pending: Cell::new(None),
            dimms,
            dimm_state,
            ram_apply: RefCell::new(None),
            ram_live: Cell::new(false),
            extra,
            extra_open: Cell::new(false),
            drag: RefCell::new(None),
        };
        controls.visible(0);
        controls
    }

    fn install_pump_maps(&self, manifest: Manifest) -> PumpMaps {
        let saved = load_pump(&manifest.model).unwrap_or_default();
        let count = if manifest.layouts.iter().any(|map| map.len() == saved.len()) {
            saved.len()
        } else {
            manifest.default_count
        };
        self.pump_count.set(count);
        self.pump.replace(Editor::new(if saved.len() == count { saved } else { Vec::new() }, count));
        let maps = manifest.layouts.into_iter().enumerate().map(|(layout, points)| {
            let widgets = points.iter().enumerate().map(|(address, point)| {
                let widget = control(
                    self.dashboard,
                    "BUTTON",
                    &format!("Pump LED {}", address + 1),
                    WS_TABSTOP,
                    [MAP[0] + point.x - 14, MAP[1] + point.y - 14, 28, 28],
                    PUMP_LED + layout * aio::MAX_LEDS + address,
                );
                unsafe {
                    SetWindowSubclass(widget, Some(led_pointer), 1, self.dashboard as usize);
                    ShowWindow(widget, SW_HIDE);
                }
                widget
            }).collect();
            PumpMap { points, widgets }
        }).collect();
        super::panels::scale::capture_new_children(self.dashboard);
        PumpMaps { model: manifest.model, layouts: maps }
    }

    fn pump_map(&self) -> Option<&PumpMap> {
        self.pump_maps.get()?.as_ref().ok()?.layouts.iter().find(|layout| layout.points.len() == self.pump_count.get())
    }

    fn visible(&self, page: usize) {
        let show = |widget, visible| unsafe {
            ShowWindow(widget, if visible { SW_SHOWNA } else { SW_HIDE })
        };
        for &widget in &self.common {
            show(widget, is_page(page));
        }
        for (index, &widget) in self.groups.iter().enumerate() {
            show(
                widget,
                page == RAM || (page == PUMP && [Zone::Center, Zone::Perimeter].get(index).is_some_and(|zone| {
                    self.pump_map().is_some_and(|layout| layout.points.iter().any(|point| point.zone == *zone))
                })),
            );
        }
        for &widget in self
            .dimms
            .iter()
            .chain(&self.dimm_state)
            .chain(&self.ram_leds)
        {
            show(widget, page == RAM);
        }
        if let Some(Ok(maps)) = self.pump_maps.get() {
            for layout in &maps.layouts {
                let visible = page == PUMP && layout.points.len() == self.pump_count.get();
                for (point, &widget) in layout.points.iter().zip(&layout.widgets) {
                    show(widget, visible && (self.extra_open.get() || point.zone != Zone::Extra));
                }
            }
        }
        show(self.extra, page == PUMP && self.pump_map().is_some_and(|layout| {
            layout.points.iter().any(|point| point.zone == Zone::Extra)
        }));
    }

    pub fn show(&self, page: usize) {
        self.cancel_drag();
        if page == PUMP {
            self.pump_maps.get_or_init(|| aio::manifest()
                .map(|manifest| self.install_pump_maps(manifest))
                .map_err(|error| error.to_string()));
        }
        self.visible(page);
        unsafe { KillTimer(self.dashboard, TIMER) };
        if !is_page(page) {
            return;
        }
        set_text(self.status, "");
        if page == RAM {
            for (index, group) in self.groups.into_iter().enumerate() {
                set_text(group, &format!("DIMM {}", index + 1));
            }
            let slots = installed_dimms().unwrap_or_default();
            for (widget, state) in self.dimm_state.into_iter().zip(slots) {
                set_text(widget, state.label());
            }
            let count = slots.iter().filter(|&&slot| slot == Dimm::Rgb).count();
            set_text(self.hardware, &format!("{count} supported DIMMs detected. Empty slots can store colors for future modules."));
            if self.ram_apply.borrow().is_some() {
                unsafe { SetTimer(self.dashboard, TIMER, 180, None) };
            }
        } else {
            if let Some(Err(error)) = self.pump_maps.get() {
                set_text(self.hardware, error);
                return;
            }
            set_text(self.groups[0], "Center");
            set_text(self.groups[1], "Perimeter");
            if let Some(layout) = cooling::pump_hardware() {
                self.detected(Ok(layout));
            } else {
                set_text(self.hardware, "Detecting pump lighting…");
                if self.probe.borrow().is_none() {
                    let (send, receive) = mpsc::channel();
                    if std::thread::Builder::new()
                        .name("redline-pump-detection".into())
                        .spawn(move || {
                            let _ = send.send(cooling::detect_pump_lighting());
                        })
                        .is_ok()
                    {
                        self.probe.replace(Some(receive));
                    } else {
                        set_text(self.hardware, "Could not start pump detection. Reopen this page to retry.");
                    }
                }
            }
            unsafe { SetTimer(self.dashboard, TIMER, 180, None) };
        }
        self.repaint(page);
    }

    fn detected(&self, result: std::result::Result<cooling::PumpLighting, String>) {
        match result {
            Ok(layout) if self.pump_maps.get().and_then(|maps| maps.as_ref().ok())
                .is_some_and(|maps| maps.layouts.iter().any(|map| map.points.len() == layout.ports[0])) => {
                let count = layout.ports[0];
                if self.pump_count.replace(count) != count {
                    self.cancel_drag();
                    let saved = self.pump_maps.get().and_then(|maps| maps.as_ref().ok())
                        .and_then(|maps| load_pump(&maps.model).ok()).unwrap_or_default();
                    self.pump.replace(Editor::new(
                        if saved.len() == count {
                            saved
                        } else {
                            Vec::new()
                        },
                        count,
                    ));
                    self.visible(PUMP);
                    self.repaint(PUMP);
                }
                let note = if layout.ports[1..].iter().any(|&count| count != 0) {
                    "Pump and fan LEDs share a stream. Preview is available in the editor."
                } else if cooling::controls_fans() {
                    "Redline cooling is active."
                } else {
                    "Start Redline cooling control to output pump colors."
                };
                let extra = self.pump_map().map_or(0, |map| {
                    map.points.iter().filter(|point| point.zone == Zone::Extra).count()
                });
                let detail = if extra > 0 {
                    format!("{} visible LEDs and {extra} extra channels. {note}", count - extra)
                } else {
                    format!("{count} LEDs. {note}")
                };
                set_text(self.hardware, &detail);
            }
            Ok(_) => set_text(
                self.hardware,
                "This pump LED layout is unavailable. The saved layout can still be edited.",
            ),
            Err(error) => set_text(self.hardware, &error),
        }
    }

    pub fn tick(&self) {
        if super::active_page() == RAM {
            let reply = self
                .ram_apply
                .borrow()
                .as_ref()
                .map(mpsc::Receiver::try_recv);
            let result = match reply {
                Some(Ok(result)) => Some(result),
                Some(Err(mpsc::TryRecvError::Disconnected)) =>
                    Some(Err("The RAM lighting task stopped. Try Save and apply again.".into())),
                _ => None,
            };
            if let Some(result) = result {
                self.ram_apply.replace(None);
                unsafe { KillTimer(self.dashboard, TIMER) };
                match result {
                    Ok(count) => {
                        self.ram_live.set(count > 0);
                        set_text(
                            self.status,
                            &format!("RAM lighting saved and sent to {count} DIMMs."),
                        );
                    }
                    Err(error) => {
                        self.ram_live.set(false);
                        set_text(self.status, &format!("RAM preset saved. {error}"));
                    }
                }
            }
            return;
        }
        if let Some(revision) = self.pending.get() {
            if let Some(result) = cooling::pump_result(revision) {
                self.pending.set(None);
                match result {
                    Ok(()) => set_text(self.status, "Pump lighting saved and sent."),
                    Err(error) => {
                        set_text(self.status, &format!("Preset saved. Apply failed: {error}"))
                    }
                }
                unsafe { InvalidateRect(self.status, null(), 1) };
            } else if !cooling::controls_fans() {
                self.pending.set(None);
                set_text(
                    self.status,
                    "Pump preset saved. Cooling control stopped before the frame could be sent.",
                );
            }
        }
        let probe = self.probe.borrow().as_ref().map(mpsc::Receiver::try_recv);
        match probe {
            Some(Ok(result)) => {
                self.probe.replace(None);
                self.detected(result);
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.probe.replace(None);
                self.detected(Err("Pump detection stopped. Reopen this page to retry.".into()));
            }
            _ => {}
        }
        if self.probe.borrow().is_none() && self.pending.get().is_none() {
            unsafe { KillTimer(self.dashboard, TIMER) };
        }
    }

    fn editor(&self, page: usize) -> &Rc<RefCell<Editor>> {
        if page == RAM {
            &self.ram
        } else {
            &self.pump
        }
    }

    fn map_bounds(&self) -> RECT {
        super::panels::scale::rect(
            self.dashboard,
            super::panels::SIDEBAR_WIDTH,
            appearance::rect(MAP),
        )
    }

    pub fn begin_drag(&self, page: usize, w: WPARAM, l: LPARAM) -> bool {
        let origin = pointer(l);
        if !inside(self.map_bounds(), origin) {
            return false;
        }
        let leds = if page == RAM {
            &self.ram_leds
        } else if let Some(layout) = self.pump_map() {
            &layout.widgets
        } else {
            return false;
        };
        let widgets = leds.iter().enumerate().filter_map(|(index, &widget)| unsafe {
            if GetWindowLongW(widget, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
                return None;
            }
            let mut bounds = RECT::default();
            (GetWindowRect(widget, &mut bounds) != 0).then(|| {
                MapWindowPoints(null_mut(), self.dashboard, (&mut bounds as *mut RECT).cast(), 2);
                (index, widget, bounds)
            })
        }).collect();
        self.drag.replace(Some(LedDrag {
            origin,
            original: self.editor(page).borrow().selected.clone(),
            widgets,
            additive: w & 8 != 0, // MK_CONTROL
            marquee: None,
        }));
        true
    }

    pub fn update_drag(&self, page: usize, l: LPARAM, finished: bool) -> bool {
        let mut state = self.drag.borrow_mut();
        let Some(drag) = state.as_mut() else { return false };
        let point = pointer(l);
        let moved = drag.marquee.is_some() || (point.x - drag.origin.x).abs() >= 4
            || (point.y - drag.origin.y).abs() >= 4;
        if !moved && !finished {
            return true;
        }
        let mut editor = self.editor(page).borrow_mut();
        let before = editor.selected.iter().filter(|&&selected| selected).count();
        let previous = drag.marquee;
        if moved {
            let map = self.map_bounds();
            let area = RECT {
                left: point.x.min(drag.origin.x).max(map.left),
                right: (point.x.max(drag.origin.x) + 1).min(map.right),
                top: point.y.min(drag.origin.y).max(map.top),
                bottom: (point.y.max(drag.origin.y) + 1).min(map.bottom),
            };
            for &(index, widget, bounds) in &drag.widgets {
                let selected = intersects(area, bounds) || drag.additive && drag.original[index];
                if selected != editor.selected[index] {
                    editor.selected[index] = selected;
                    unsafe { InvalidateRect(widget, null(), 0) };
                }
            }
            drag.marquee = (!finished).then_some(area);
        } else if let Some(&(index, widget, _)) = drag.widgets.iter().find(|entry| inside(entry.2, drag.origin)) {
            editor.selected[index] = !drag.original[index];
            unsafe { InvalidateRect(widget, null(), 0) };
        } else if !drag.additive {
            for &(index, widget, _) in &drag.widgets {
                if editor.selected[index] {
                    editor.selected[index] = false;
                    unsafe { InvalidateRect(widget, null(), 0) };
                }
            }
        }
        for area in [previous, drag.marquee].into_iter().flatten() {
            unsafe { InvalidateRect(self.dashboard, &area, 0) };
        }
        let count = editor.selected.iter().filter(|&&selected| selected).count();
        if finished {
            *state = None;
        }
        drop(editor);
        drop(state);
        if count != before {
            set_text(self.selection, &format!("{count} LEDs selected"));
        }
        true
    }

    pub fn cancel_drag(&self) {
        if let Some(area) = self.drag.take().and_then(|drag| drag.marquee) {
            unsafe { InvalidateRect(self.dashboard, &area, 0) };
        }
        if unsafe { GetCapture() } == self.dashboard {
            unsafe { ReleaseCapture() };
        }
    }

    pub fn paint_drag(&self, dc: HDC) {
        let Some(RECT { left, top, right, bottom }) = self.drag.borrow().as_ref().and_then(|drag| drag.marquee) else {
            return;
        };
        for edge in [[left, top, right - left, 1], [left, bottom - 1, right - left, 1],
            [left, top, 1, bottom - top], [right - 1, top, 1, bottom - top]] {
            appearance::block(dc, edge, appearance::ACCENT);
        }
    }

    pub fn command(&self, root: HWND, page: usize, id: usize) {
        let points = if page == PUMP {
            let Some(layout) = self.pump_map() else {
                set_text(self.status, "No compatible AIO module is available.");
                return;
            };
            Some(layout.points.as_slice())
        } else {
            None
        };
        let editor = self.editor(page);
        match id {
            SHOW_EXTRA => {
                let expanded = !self.extra_open.get();
                self.extra_open.set(expanded);
                if !expanded {
                    if let Some(points) = points {
                        for (point, selected) in points.iter().zip(&mut editor.borrow_mut().selected) {
                            if point.zone == Zone::Extra {
                                *selected = false;
                            }
                        }
                    }
                }
                set_text(
                    self.extra,
                    if expanded {
                        "Hide extra channels"
                    } else {
                        "Show extra channels"
                    },
                );
                self.visible(page);
                self.repaint(page);
            }
            PICK => {
                if !editor.borrow().selected.contains(&true) {
                    set_text(self.status, "Select one or more LEDs first.");
                    return;
                }
                let live = Rc::clone(editor);
                let chosen = Rc::clone(editor);
                let dashboard = self.dashboard;
                let ram_live =
                    page == RAM && self.ram_live.get() && self.ram_apply.borrow().is_none();
                color_picker::open(
                    root,
                    self.swatch,
                    "LED color",
                    color_picker::Callbacks {
                        preview: Box::new(move |color| {
                            let mut editor = live.borrow_mut();
                            editor.preview = Some(color);
                            if page == PUMP {
                                let _ = cooling::set_pump_frame(editor.overlay(color));
                            } else if ram_live {
                                preview_ram(&editor, editor.overlay(color));
                            }
                            drop(editor);
                            unsafe {
                                RedrawWindow(
                                    dashboard,
                                    null(),
                                    null_mut(),
                                    RDW_INVALIDATE | RDW_ALLCHILDREN,
                                )
                            };
                        }),
                        finish: Box::new(move |color| {
                            let mut editor = chosen.borrow_mut();
                            editor.preview = None;
                            if let Some(color) = color {
                                editor.colors = editor.overlay(color);
                            }
                            if page == PUMP {
                                let _ = cooling::set_pump_frame(editor.colors.clone());
                            } else if ram_live {
                                preview_ram(&editor, editor.colors.clone());
                            }
                            drop(editor);
                            unsafe {
                                RedrawWindow(
                                    dashboard,
                                    null(),
                                    null_mut(),
                                    RDW_INVALIDATE | RDW_ALLCHILDREN,
                                )
                            };
                        }),
                    },
                );
            }
            SAVE => {
                let ram = page == RAM;
                if ram && self.ram_apply.borrow().is_some() {
                    set_text(
                        self.status,
                        "The previous RAM lighting request is still running.",
                    );
                    return;
                }
                if ram {
                    color_picker::settle();
                }
                let frame = editor.borrow().colors.clone();
                let saved = crate::devices::put_file(
                    if ram { RAM_FILE } else { PUMP_FILE },
                    &if ram {
                        encode(&frame)
                    } else {
                        let Some(Ok(maps)) = self.pump_maps.get() else { return };
                        format!("aio-model {}
{}", maps.model.id, encode(&frame))
                    },
                )
                .and_then(|()| {
                    profile_backup::save_section(if ram {
                        profile_backup::Section::RamLighting
                    } else {
                        profile_backup::Section::PumpLighting
                    })
                });
                if let Err(error) = saved {
                    set_text(self.status, &format!("Could not save lighting: {error}"));
                    return;
                }
                super::confirm_saved(root, page);
                if ram {
                    let (send, receive) = mpsc::channel();
                    let worker = std::thread::Builder::new()
                        .name("redline-ram-lighting".into())
                        .spawn(move || {
                            let _ = send.send(
                                ram_hardware::apply(&frame, [true; 4])
                                    .map_err(|error| error.to_string()),
                            );
                        });
                    if worker.is_ok() {
                        self.ram_apply.replace(Some(receive));
                        set_text(self.status, "RAM preset saved. Checking SMBus access…");
                        unsafe { SetTimer(self.dashboard, TIMER, 180, None) };
                    } else {
                        set_text(
                            self.status,
                            "RAM preset saved. Could not start the lighting task.",
                        );
                    }
                } else {
                    match cooling::set_pump_frame(frame) {
                        Ok(revision) => {
                            self.pending.set(Some(revision));
                            set_text(self.status, "Pump preset saved. Sending colors…");
                            unsafe { SetTimer(self.dashboard, TIMER, 180, None) };
                        }
                        Err(error) => set_text(self.status, &format!("Pump preset saved. {error}")),
                    }
                }
            }
            _ => {
                editor
                    .borrow_mut()
                    .select(id, points, self.extra_open.get());
                self.repaint(page);
            }
        }
    }

    fn repaint(&self, page: usize) {
        let count = self
            .editor(page)
            .borrow()
            .selected
            .iter()
            .filter(|&&selected| selected)
            .count();
        set_text(self.selection, &format!("{count} LEDs selected"));
        unsafe {
            InvalidateRect(self.pick, null(), 0);
            RedrawWindow(
                self.dashboard,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
        }
    }

    pub fn draw(&self, page: usize, item: &DRAWITEMSTRUCT) {
        let id = item.CtlID as usize;
        if id == PICK {
            let field = super::text(self.swatch);
            appearance::color_button(item, crate::parse_color(&field).ok());
            return;
        }
        let editor = self.editor(page).borrow();
        let Some(index) = led_index(id).filter(|&index| index < editor.colors.len()) else {
            return;
        };
        let selected = editor.selected[index];
        let [r, g, b] = if selected {
            editor.preview.unwrap_or(editor.colors[index])
        } else {
            editor.colors[index]
        };
        let width = item.rcItem.right - item.rcItem.left;
        let height = item.rcItem.bottom - item.rcItem.top;
        appearance::block(item.hDC, [0, 0, width, height], PUMP_SURFACE);
        let outline = if selected || item.itemState & 0x10 != 0 {
            appearance::ACCENT
        } else {
            appearance::rgb(101, 109, 121)
        };
        appearance::rounded(item.hDC, item.rcItem, PUMP_SURFACE, Some(outline), width);
        appearance::rounded(
            item.hDC,
            appearance::rect([4, 4, width - 8, height - 8]),
            appearance::rgb(r, g, b),
            None,
            width,
        );
    }
}

fn preview_ram(editor: &Editor, frame: Vec<Color>) {
    let slots = std::array::from_fn(|slot| editor.selected[slot * 6..slot * 6 + 6].contains(&true));
    color_picker::preview(move || {
        let _ = ram_hardware::apply(&frame, slots);
    });
}

pub fn paint(dc: HDC, page: usize) {
    appearance::card(dc, MAP);
    appearance::card(dc, TOOLS);
    appearance::block(dc, [247, 613, 711, 1], appearance::OUTLINE);
    if page == RAM {
        for index in 0..4 {
            let x = 308 + index * 97;
            appearance::beveled(dc, [x, 229, 52, 282], PUMP_SURFACE, appearance::OUTLINE, appearance::CUT_CARD);
            appearance::block(dc, [x + 13, 510, 26, 4], appearance::rgb(96, 76, 46));
        }
    } else {
        appearance::beveled(
            dc,
            [316, 200, 317, 317],
            PUMP_SURFACE,
            appearance::rgb(74, 84, 96),
            50,
        );
        appearance::beveled(
            dc,
            [364, 248, 221, 221],
            PUMP_SURFACE,
            appearance::rgb(51, 60, 71),
            41,
        );
    }
}


fn installed_dimms() -> Option<[Dimm; 4]> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemFirmwareTable(provider: u32, id: u32, data: *mut u8, len: u32) -> u32;
    }
    let provider = u32::from_be_bytes(*b"RSMB");
    let size = unsafe { GetSystemFirmwareTable(provider, 0, null_mut(), 0) };
    if !(8..=1024 * 1024).contains(&size) {
        return None;
    }
    let mut bytes = vec![0; size as usize];
    if unsafe { GetSystemFirmwareTable(provider, 0, bytes.as_mut_ptr(), size) } != size {
        return None;
    }
    let length = u32::from_le_bytes(bytes[4..8].try_into().ok()?) as usize;
    parse_dimms(bytes.get(8..8 + length)?)
}

fn parse_dimms(mut table: &[u8]) -> Option<[Dimm; 4]> {
    let mut slots = [Dimm::Unknown; 4];
    let mut seen = [false; 4];
    while table.len() >= 4 {
        let body_size = usize::from(table[1]);
        if body_size < 4 {
            return None;
        }
        let body = table.get(..body_size)?;
        let strings = &table[body_size..];
        let end = strings.windows(2).position(|pair| pair == [0, 0])?;
        if body[0] == 17 && body.len() > 26 {
            let string = |index: u8| {
                strings[..end]
                    .split(|&byte| byte == 0)
                    .nth(usize::from(index.checked_sub(1)?))
            };
            let locator = string(body[16]);
            let bank = string(body[17]);
            let slot = match (locator, bank) {
                (Some(b"DIMM 0"), Some(b"P0 CHANNEL A")) | (Some(b"DIMM_A1"), _) => Some(0),
                (Some(b"DIMM 1"), Some(b"P0 CHANNEL A")) | (Some(b"DIMM_A2"), _) => Some(1),
                (Some(b"DIMM 0"), Some(b"P0 CHANNEL B")) | (Some(b"DIMM_B1"), _) => Some(2),
                (Some(b"DIMM 1"), Some(b"P0 CHANNEL B")) | (Some(b"DIMM_B2"), _) => Some(3),
                _ => None,
            };
            if let Some(slot) = slot {
                let part = string(body[26]);
                let state = if seen[slot] {
                    Dimm::Unknown
                } else if body[12..14] == [0, 0] {
                    Dimm::Empty
                } else if body[18] == 0x22
                    && part.is_some_and(|part| {
                        part.starts_with(b"CMG") && part.windows(3).any(|window| window == b"GX5")
                    })
                {
                    Dimm::Rgb
                } else {
                    Dimm::Unsupported
                };
                slots[slot] = state;
                seen[slot] = true;
            }
        }
        if body[0] == 127 {
            break;
        }
        table = &strings[end + 2..];
    }
    Some(slots)
}

#[cfg(test)]
#[test]
fn ram_preset_keeps_the_fourth_slot_editable_without_hardware() {
    let mut editor = Editor::new(Vec::new(), RAM_LEDS);
    editor.select(GROUP + 3, None, false);
    let frame = editor.overlay([225, 36, 49]);
    assert_eq!(frame[..18], [[0; 3]; 18]);
    assert_eq!(frame[18..], [[225, 36, 49]; 6]);
    assert_eq!(parse_colors(&encode(&frame), true).unwrap(), frame);
}

#[cfg(test)]
#[test]
fn tagged_presets_cannot_apply_to_a_different_aio_with_the_same_count() {
    let legacy = Model { id: "capellix-xt".into(), accepts_legacy: true };
    let replacement = Model { id: "replacement".into(), accepts_legacy: false };
    assert!(colors_for_model("1
FF0000
", &legacy).is_ok());
    assert!(colors_for_model("1
FF0000
", &replacement).is_err());
    assert!(colors_for_model("aio-model capellix-xt
1
FF0000
", &replacement).is_err());
    assert!(parse_colors("aio-model replacement
1
FF0000
", false).is_ok());
}

#[cfg(test)]
#[test]
fn pump_selection_respects_the_module_zones() {
    let points = [
        Point { x: 80, y: 80, zone: Zone::Center },
        Point { x: 100, y: 100, zone: Zone::Extra },
    ];
    let mut editor = Editor::new(Vec::new(), points.len());
    editor.select(ALL, Some(&points), false);
    assert_eq!(editor.selected, [true, false]);
    editor.select(ALL, Some(&points), true);
    assert_eq!(editor.selected, [true, true]);
}

#[cfg(test)]
#[test]
fn lighting_widgets_fit_the_resized_dashboard() {
    use windows_sys::Win32::{Foundation::RECT, System::LibraryLoader::GetModuleHandleW};
    unsafe {
        let root = CreateWindowExW(
            0,
            windows_sys::core::w!("STATIC"),
            null(),
            WS_POPUP,
            -16_000,
            -16_000,
            704,
            510,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!root.is_null());
        let dashboard = super::panels::create_dashboard(root).unwrap();
        let controls = Controls::new(dashboard);
        controls.pump_maps.get_or_init(|| Ok(controls.install_pump_maps(Manifest {
            model: Model { id: "test-aio".into(), accepts_legacy: false },
            default_count: 2,
            layouts: vec![vec![
                Point { x: 80, y: 80, zone: Zone::Center },
                Point { x: 110, y: 110, zone: Zone::Extra },
            ]],
        })));
        super::panels::scale::capture_children(dashboard);
        for page in [RAM, PUMP] {
            super::panels::show(root, page, OFF).unwrap();
            super::panels::layout(root, page);
            controls.visible(page);
            let mut area = RECT::default();
            GetClientRect(dashboard, &mut area);
            let mut leds = 0;
            let mut child = GetWindow(dashboard, GW_CHILD);
            while !child.is_null() {
                if GetWindowLongW(child, GWL_STYLE) as u32 & WS_VISIBLE != 0 {
                    let mut bounds = RECT::default();
                    GetWindowRect(child, &mut bounds);
                    MapWindowPoints(null_mut(), dashboard, (&mut bounds as *mut RECT).cast(), 2);
                    assert!(
                        bounds.left >= 0
                            && bounds.top >= 0
                            && bounds.right <= area.right
                            && bounds.bottom <= area.bottom
                    );
                    leds += usize::from(led_index(GetDlgCtrlID(child) as usize).is_some());
                }
                child = GetWindow(child, GW_HWNDNEXT);
            }
            assert_eq!(leds, if page == RAM { 24 } else { 1 });
            let bounds = controls.map_bounds();
            let position = |x: i32, y: i32| ((y << 16) | (x & 0xffff)) as LPARAM;
            assert!(controls.begin_drag(page, 0, position(bounds.left + 2, bounds.top + 2)));
            assert!(controls.update_drag(page, position(bounds.right - 2, bounds.bottom - 2), true));
            assert_eq!(
                controls.editor(page).borrow().selected.iter().filter(|&&value| value).count(),
                leds,
                "drag selection includes exactly the visible LEDs"
            );
        }
        DestroyWindow(root);
    }
}

#[cfg(test)]
#[test]
#[ignore = "queries only the local SMBIOS memory inventory"]
fn read_installed_dimm_slots() {
    let slots = installed_dimms().expect("Windows did not return DIMM slots");
    println!("Memory slots A1, A2, B1, B2: {slots:?}");
    assert!(slots.contains(&Dimm::Rgb));
}
