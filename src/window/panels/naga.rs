mod dpi_save;
pub(in crate::window) use dpi_save::pending as dpi_saving;
use super::mouse_art;
use super::{appearance, button, caption, control, edit, label, macros, set_text, text, wide};
use crate::{
    devices::{self, DpiProfiles, DPI_SLOTS},
    profile_path, Result,
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    io,
    mem::size_of,
    ptr::null_mut,
    rc::Rc,
};
use windows_sys::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::{
        CreatePen, DeleteObject, InvalidateRect, Polyline, SelectObject, HDC, PS_SOLID,
    },
    UI::{
        Controls::{
            InitCommonControlsEx, EM_SETSEL, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, TBM_SETLINESIZE,
            TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE, TBS_NOTICKS,
        },
        Input::{
            KeyboardAndMouse::*,
            *,
        },
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub const DPI_TAB: usize = 420;
pub const BUTTONS_TAB: usize = 421;
pub const MOUSE_TABS: [(&str, usize, [i32; 4]); 4] = [
    ("DPI", DPI_TAB, [29, appearance::TAB_ROW_Y, 140, 46]),
    ("Hot Keys", BUTTONS_TAB, [177, appearance::TAB_ROW_Y, 140, 46]),
    ("Lighting", super::super::MOUSE_LIGHTING, [325, appearance::TAB_ROW_Y, 140, 46]),
    ("Mousepad", super::super::MOUSEPAD, [473, appearance::TAB_ROW_Y, 140, 46]),
];
pub(super) const BUTTON_PICK: usize = 424;
const BUTTON_LEARN: usize = 425;
const DPI_ONLY: usize = 427;
const RESTORE_ONBOARD: usize = 428;
pub(super) const SAVE_DPI_SETTINGS: usize = 429;
pub const SAVE_HOTKEY_SETTINGS: usize = 464;
pub const REPLACE_INPUT: usize = 465;
const MARKER_HOTKEY: i32 = 580;
pub const MOUSE_COMMANDS: std::ops::RangeInclusive<usize> = DPI_TAB..=SAVE_DPI_SETTINGS;
pub const MAP_VIEW: usize = 460;
pub const CLOSE_ASSIGNMENT: usize = 462;
pub const OPEN_ASSIGNMENT: usize = 463;
pub const MAP_BUTTON: usize = 470;
pub const MAP_BUTTONS: std::ops::Range<usize> = MAP_BUTTON..MAP_BUTTON + 12;
const BINDINGS_FILE: &str = "naga-buttons.txt";
const KEY_INPUT: u32 = 1 << 31;
pub const APP_PROFILES: usize = 4;
const DPI_FIELD: usize = 490;
const DPI_SLIDER: usize = 495;
pub const DPI_COUNT: usize = 500;
pub const DPI_ACTIVE: usize = 501;
const DPI_NAME: usize = 502;
pub(super) const DPI_NAMES: std::ops::Range<usize> = DPI_NAME..DPI_NAME + DPI_SLOTS;
const DPI_INDICATOR: usize = DPI_NAME + DPI_SLOTS;
pub(super) const DPI_STARTUP: usize = DPI_INDICATOR + 1;
const TBM_GETPOS: u32 = WM_USER;
pub const DPI_FIELDS: std::ops::Range<usize> = DPI_FIELD..DPI_FIELD + DPI_SLOTS;

const MOUSE_TOP: i32 = 269;

type Bindings = BTreeMap<u32, Action>;

#[derive(Default)]
struct BindingProfiles {
    active: usize,
    slots: [Bindings; APP_PROFILES],
}

impl BindingProfiles {
    fn read() -> Result<Self> {
        let path = profile_path()?.with_file_name(BINDINGS_FILE);
        let content = match crate::settings::read_setting(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.into()),
        };
        Self::parse(&content)
    }

    fn parse(content: &str) -> Result<Self> {
        let mut profiles = Self::default();
        let mut active_seen = false;
        for line in content.lines() {
            let (first, rest) = line.split_once('\t').ok_or("Invalid mouse binding")?;
            if first == "active" {
                if active_seen { return Err("Duplicate active mouse profile".into()); }
                profiles.active = rest.parse()?;
                if profiles.active >= APP_PROFILES { return Err("Unknown mouse profile".into()); }
                active_seen = true;
                continue;
            }
            let (slot, key, action) = if let Some((key, action)) = rest.split_once('\t') {
                (first.parse::<usize>()?, key, action)
            } else {
                (0, first, rest)
            };
            let bindings = profiles.slots.get_mut(slot).ok_or("Unknown mouse profile")?;
            let key = key.parse::<u32>()?;
            if !(1..=9).contains(&key)
                && (key & KEY_INPUT == 0 || !(1..=254).contains(&(key & 0xff)))
            {
                return Err("Unknown mouse button".into());
            }
            if action.contains(['\t', '\r', '\0']) { return Err("Invalid mouse action".into()); }
            let action = Action::parse(action)?.ok_or("Missing mouse action")?;
            if bindings.insert(key, action).is_some() {
                return Err("Duplicate mouse assignment in the same profile".into());
            }
        }
        Ok(profiles)
    }

    fn save(&self) -> Result<()> {
        use std::fmt::Write;
        let mut file = format!("active\t{}\n", self.active);
        for (slot, bindings) in self.slots.iter().enumerate() {
            for (key, action) in bindings {
                writeln!(file, "{slot}\t{key}\t{}", action.storage()).expect("writing to String");
            }
        }
        devices::put_file(BINDINGS_FILE, &file)
    }

    fn activate(mut self) {
        INPUT_STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.profile = self.active;
            let slot = state.game_profile.unwrap_or(self.active);
            state.bindings = std::mem::take(&mut self.slots[slot]);
            let buttons: Vec<_> = state.bindings.keys().copied().collect();
            state.buttons.extend(buttons);
        });
    }
}

#[derive(Clone)]
enum Action {
    Next,
    Macro(String),
    Previous,
    Disabled,
    NextApp,
    Shortcut { text: String, events: Vec<INPUT> },
}

impl Action {
    fn parse(text: &str) -> Result<Option<Self>> {
        match text {
            "" => Ok(None),
            "next" => Ok(Some(Self::Next)),
            "previous" => Ok(Some(Self::Previous)),
            "disabled" => Ok(Some(Self::Disabled)),
            "next-app" => Ok(Some(Self::NextApp)),
            value if value.starts_with("macro:") && value.len() > 6 => {
                Ok(Some(Self::Macro(value.to_owned())))
            }
            chord if chord.starts_with("keys:") => {
                let events = macros::compile_shortcut(&chord["keys:".len()..])?;
                Ok(Some(Self::Shortcut {
                    text: chord.to_owned(),
                    events,
                }))
            }
            _ => Err("Invalid mouse button action".into()),
        }
    }

    fn storage(&self) -> &str {
        match self {
            Self::Next => "next",
            Self::Macro(name) => name,
            Self::Previous => "previous",
            Self::Disabled => "disabled",
            Self::NextApp => "next-app",
            Self::Shortcut { text, .. } => text,
        }
    }

    fn display(&self) -> &str {
        match self {
            Self::Next => "Next DPI profile",
            Self::Macro(name) => name.strip_prefix("macro:").unwrap_or(name),
            Self::Previous => "Previous DPI profile",
            Self::Disabled => "Disabled when replacing input",
            Self::NextApp => "Next mouse profile",
            Self::Shortcut { text, .. } => text.strip_prefix("keys:").unwrap_or(text),
        }
    }
}

pub(crate) fn validate_bindings(file: &str) -> Result<()> {
    BindingProfiles::parse(file).map(drop)
}

#[test]
fn reject_ambiguous_mouse_files_instead_of_dropping_assignments() {
    for file in [
        "active\t1\nactive\t0", "active\t99", "4\tprevious\n0\t4\tnext",
        "0\t0\tnext", "1\t5\tmacro:test\tother", "4\tunknown", "bad",
    ] {
        assert!(validate_bindings(file).is_err(), "{file}");
    }
    let file = format!("active\t1\n4\tprevious\n1\t4\tnext\n2\t{}\tmacro:Test", KEY_INPUT | 65);
    let parsed = BindingProfiles::parse(&file).unwrap();
    assert_eq!(parsed.active, 1);
    assert!(matches!(parsed.slots[0].get(&4), Some(Action::Previous)));
    assert!(matches!(parsed.slots[1].get(&4), Some(Action::Next)));
}

#[derive(Default)]
struct InputState {
    listening: bool,
    devices: Vec<HANDLE>,
    buttons: BTreeSet<u32>,
    pressed: BTreeSet<u32>,
    bindings: BTreeMap<u32, Action>,
    profile: usize,
    game_profile: Option<usize>,
    replacements: Vec<devices::Replacement>,
    profiles: Option<DpiProfiles>,
}

thread_local! {
    static INPUT_STATE: RefCell<InputState> = RefCell::new(InputState::default());
    static BUTTON_VIEW: RefCell<Option<ButtonView>> = const { RefCell::new(None) };
    static DPI_VIEW: RefCell<Option<(HWND, HWND)>> = const { RefCell::new(None) };
}

pub fn initialize(root: HWND) {
    if !crate::hardware::Device::Mouse.enabled() {
        return;
    }
    if let Ok(profiles) = BindingProfiles::read() {
        profiles.activate();
    }
    refresh_replacements(root);
    if INPUT_STATE.with(|state| !state.borrow().bindings.is_empty() || !state.borrow().replacements.is_empty()) {
        let _ = start_input(root);
    }
}

pub fn is_reserved_hotkey(id: usize) -> bool {
    (MARKER_HOTKEY as usize..(MARKER_HOTKEY + 12) as usize).contains(&id)
}

pub fn refresh_replacements(root: HWND) {
    if !crate::hardware::Device::Mouse.enabled() {
        return;
    }
    let entries = devices::active_replacements().unwrap_or_default();
    let mut state_entries = Vec::new();
    INPUT_STATE.with(|state| {
        let mut state = state.borrow_mut();
        for old in &state.replacements {
            if !entries.iter().any(|entry| entry.key == old.key) {
                unsafe { UnregisterHotKey(root, MARKER_HOTKEY + i32::from(old.key)); }
            }
        }
        for entry in entries {
            if state.replacements.iter().any(|old| old.key == entry.key) || reserve_marker(root, entry.key) {
                state_entries.push(entry);
            } else {
                crate::settings::log("mouse-remap", "Windows could not reserve the replacement function key.");
            }
        }
        state.replacements = state_entries;
        let originals: Vec<_> = state.replacements.iter().map(|entry| entry.original_code).collect();
        state.buttons.extend(originals);
    });
    if INPUT_STATE.with(|state| !state.borrow().replacements.is_empty()) {
        if let Err(error) = start_input(root) {
            crate::settings::log("mouse-remap", &error.to_string());
        }
    }
}

fn reserve_marker(root: HWND, key: u8) -> bool {
    unsafe { RegisterHotKey(root, MARKER_HOTKEY + i32::from(key), MOD_NOREPEAT, u32::from(VK_F13) + u32::from(key)) != 0 }
}

pub fn reload(root: HWND) {
    INPUT_STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.bindings.clear();
        state.pressed.clear();
        state.profile = 0;
        state.profiles = None;
    });
    initialize(root);
}

fn start_input(root: HWND) -> Result<()> {
    if INPUT_STATE.with(|state| state.borrow().listening) {
        return Ok(());
    }
    let devices = [2, 6].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 1,
        usUsage: usage,
        dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
        hwndTarget: root,
    });
    if unsafe {
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    INPUT_STATE.with(|state| state.borrow_mut().listening = true);
    refresh_devices();
    Ok(())
}

fn is_naga(handle: HANDLE, identity: &str) -> bool {
    let mut size = 0;
    unsafe {
        if GetRawInputDeviceInfoW(handle, RIDI_DEVICENAME, null_mut(), &mut size) == u32::MAX
            || size == 0
        {
            return false;
        }
        let mut buffer = vec![0u16; size as usize];
        let read = GetRawInputDeviceInfoW(
            handle,
            RIDI_DEVICENAME,
            buffer.as_mut_ptr().cast(),
            &mut size,
        );
        read != u32::MAX
            && String::from_utf16_lossy(&buffer)
                .to_ascii_uppercase()
                .contains(identity)
    }
}

pub fn refresh_devices() {
    let Ok(identity) = devices::naga_raw_id() else {
        INPUT_STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.pressed.clear();
            state.devices.clear();
        });
        return;
    };
    let mut size = 0;
    let entry_size = size_of::<RAWINPUTDEVICELIST>() as u32;
    unsafe {
        if GetRawInputDeviceList(null_mut(), &mut size, entry_size) == u32::MAX {
            return;
        }
        let mut entries = vec![RAWINPUTDEVICELIST::default(); size as usize];
        let read = GetRawInputDeviceList(entries.as_mut_ptr(), &mut size, entry_size);
        if read == u32::MAX {
            return;
        }
        INPUT_STATE.with(|state| {
            let mut state = state.borrow_mut();
            state.pressed.clear();
            state.devices.clear();
            for entry in entries.iter().take(read as usize) {
                if !matches!(entry.dwType, RIM_TYPEMOUSE | RIM_TYPEKEYBOARD)
                    || !is_naga(entry.hDevice, &identity)
                {
                    continue;
                }
                state.devices.push(entry.hDevice);
                if entry.dwType == RIM_TYPEMOUSE {
                    let mut info = RID_DEVICE_INFO {
                        cbSize: size_of::<RID_DEVICE_INFO>() as u32,
                        ..Default::default()
                    };
                    let mut size = info.cbSize;
                    if GetRawInputDeviceInfoW(
                        entry.hDevice,
                        RIDI_DEVICEINFO,
                        (&mut info as *mut RID_DEVICE_INFO).cast(),
                        &mut size,
                    ) != u32::MAX
                        && info.dwType == RIM_TYPEMOUSE
                    {
                        state
                            .buttons
                            .extend(1..=info.Anonymous.mouse.dwNumberOfButtons.min(5));
                    }
                }
            }
        });
    }
    BUTTON_VIEW.with(|view| {
        if let Some(view) = view.borrow().as_ref() {
            view.refresh_detected();
        }
    });
}

pub fn raw_input(root: HWND, handle: HRAWINPUT) {
    let header_size = size_of::<RAWINPUTHEADER>() as u32;
    let mut header = RAWINPUTHEADER::default();
    let mut size = header_size;
    if unsafe {
        GetRawInputData(
            handle,
            RID_HEADER,
            (&mut header as *mut RAWINPUTHEADER).cast(),
            &mut size,
            header_size,
        )
    } != header_size
        || !INPUT_STATE.with(|state| state.borrow().devices.contains(&header.hDevice))
    {
        return;
    }
    let mut input = RAWINPUT::default();
    let mut size = size_of::<RAWINPUT>() as u32;
    if unsafe {
        GetRawInputData(
            handle,
            RID_INPUT,
            (&mut input as *mut RAWINPUT).cast(),
            &mut size,
            header_size,
        )
    } == u32::MAX
    {
        return;
    }
    match header.dwType {
        RIM_TYPEMOUSE => {
            let mouse = unsafe { input.data.mouse.Anonymous.Anonymous };
            let flags = u32::from(mouse.usButtonFlags);
            for index in 0..5 {
                if flags & (1 << (index * 2)) != 0 {
                    input_button(root, index + 1, true);
                }
                if flags & (2 << (index * 2)) != 0 {
                    input_button(root, index + 1, false);
                }
            }
            let delta = mouse.usButtonData as i16;
            let wheel = match (flags & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL), delta) {
                (RI_MOUSE_WHEEL, 1..) => Some(6),
                (RI_MOUSE_WHEEL, ..=-1) => Some(7),
                (RI_MOUSE_HWHEEL, ..=-1) => Some(8),
                (RI_MOUSE_HWHEEL, 1..) => Some(9),
                _ => None,
            };
            if let Some(code) = wheel {
                input_button(root, code, true);
                input_button(root, code, false);
            }
        }
        RIM_TYPEKEYBOARD => {
            let key = unsafe { input.data.keyboard };
            if !(1..255).contains(&key.VKey) {
                return;
            }
            let code = KEY_INPUT
                | (u32::from(key.Flags) & (RI_KEY_E0 | RI_KEY_E1)) << 24
                | u32::from(key.MakeCode) << 8
                | u32::from(key.VKey);
            let replacement = u8::try_from(key.VKey.saturating_sub(VK_F13)).ok()
                .filter(|_| key.VKey >= VK_F13)
                .and_then(|key| INPUT_STATE.with(|state| state.borrow().replacements.iter()
                    .find(|entry| entry.key == key).map(|entry| entry.original_code)));
            let pressed = u32::from(key.Flags) & RI_KEY_BREAK == 0;
            if let Some(button) = replacement {
                input_action(root, button, pressed, true);
            } else {
                input_button(root, code, pressed);
            }
        }
        _ => {}
    }
}

fn input_button(root: HWND, code: u32, pressed: bool) {
    input_action(root, code, pressed, false);
}

pub fn button_is_down(code: u32) -> bool {
    INPUT_STATE.with(|state| state.borrow().pressed.contains(&code))
}

fn input_action(root: HWND, code: u32, pressed: bool, replaced: bool) {
    let (fresh, released, action) = INPUT_STATE.with(|state| {
        let mut state = state.borrow_mut();
        if pressed {
            if !state.pressed.insert(code) {
                return (false, false, None);
            }
            (
                state.buttons.insert(code),
                false,
                state.bindings.get(&code).filter(|action| matches!(action, Action::Macro(_))).cloned(),
            )
        } else {
            let was_pressed = state.pressed.remove(&code);
            (
                false,
                was_pressed,
                was_pressed
                    .then(|| state.bindings.get(&code).cloned())
                    .flatten(),
            )
        }
    });
    let configuring = BUTTON_VIEW.with(|view| {
        let view = view.borrow();
        let Some(view) = view.as_ref() else {
            return false;
        };
        let visible = unsafe { IsWindowVisible(view.map_view) } != 0;
        let editing = visible && unsafe { GetForegroundWindow() } == root;
        if accepts_identification(editing, pressed, view.learning.get(), code, view.target.get().is_some()) {
            view.learning.set(false);
            if let Some(target) = view.target.get() {
                view.identified.borrow_mut().insert(target, code);
            }
            view.refresh(Some(code));
            set_text(
                view.status,
                &format!(
                    "Detected {}. Choose an action and save it.",
                    button_name(code)
                ),
            );
        } else if visible && fresh {
            view.refresh_detected();
        }
        editing
    });
    if configuring || super::super::background::paused() || macros::recording_active() {
        return;
    }
    if replaced && released && action.is_none() {
        replay_original(code);
    }
    if let Some(action) = action {
        let result = match action {
            Action::Next => shift_profile(true),
            Action::Previous => shift_profile(false),
            Action::Disabled => Ok(()),
            Action::NextApp => cycle_bindings(),
            Action::Macro(name) => {
                macros::trigger_named(root, name.strip_prefix("macro:").unwrap_or(&name), pressed.then_some(code))
            }
            Action::Shortcut { events, .. } => macros::send_shortcut(&events),
        };
        if let Err(error) = result {
            DPI_VIEW.with(|view| {
                if let Some((_, status)) = *view.borrow() {
                    set_text(status, &error.to_string());
                }
            });
        }
    }
}

fn cycle_bindings() -> Result<()> {
    let mut profiles = BindingProfiles::read()?;
    let current = INPUT_STATE.with(|state| state.borrow().game_profile.unwrap_or(profiles.active));
    profiles.active = (current + 1) % APP_PROFILES;
    profiles.save()?;
    INPUT_STATE.with(|state| state.borrow_mut().game_profile = None);
    profiles.activate();
    Ok(())
}

fn replay_original(code: u32) {
    if !crate::admin::allow_input() { return; }
    if matches!(code, 8 | 9) {
        let event = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_HWHEEL, mouseData: if code == 8 { (-120_i32) as u32 } else { 120 }, ..Default::default() }
        }};
        unsafe { SendInput(1, &event, size_of::<INPUT>() as i32); }
        return;
    }
    let events: [INPUT; 2] = if code & KEY_INPUT != 0 {
        let vk = (code & 0xff) as u16;
        let flag = if (code >> 24) & RI_KEY_E0 != 0 { KEYEVENTF_EXTENDEDKEY } else { 0 };
        [flag, flag | KEYEVENTF_KEYUP].map(|flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
        })
    } else {
        let (down, up, data) = match code {
            3 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
            4 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
            5 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
            _ => return,
        };
        [down, up].map(|flag| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dwFlags: flag, mouseData: data, ..Default::default() }
        } })
    };
    let _ = macros::send_shortcut(&events);
}

fn button_name(code: u32) -> String {
    let name = match code {
        1 => "Left click",
        2 => "Right click",
        3 => "Wheel click",
        4 => "Mouse button 4",
        5 => "Mouse button 5",
        6 => "Scroll up",
        7 => "Scroll down",
        8 => "Tilt left",
        9 => "Tilt right",
        _ => "",
    };
    if code & KEY_INPUT == 0 {
        return if name.is_empty() {
            format!("Mouse button {code}")
        } else {
            name.into()
        };
    }
    let key = (code & 0xff) as u8;
    let scan = (code >> 8) & 0xffff;
    match key {
        b'0'..=b'9' | b'A'..=b'Z' => format!("Side input {} (scan {scan:02X})", char::from(key)),
        0x60..=0x69 => format!("Side input Numpad {} (scan {scan:02X})", key - 0x60),
        _ => format!("Side input {key:02X} (scan {scan:02X})"),
    }
}

thread_local! {
    static DETECTED_DPI: Cell<Option<u16>> = const { Cell::new(None) };
}

pub fn seed_dpi(dpi: Option<u16>) {
    DETECTED_DPI.set(dpi);
}

fn profiles() -> Result<DpiProfiles> {
    if let Some(profiles) = INPUT_STATE.with(|state| state.borrow().profiles) {
        return Ok(profiles);
    }
    let profiles = match DpiProfiles::read()? {
        Some(profiles) => profiles,
        None => {
            let legacy = devices::load_dpi().ok();
            DpiProfiles::from_model(
                devices::mouse_model()?,
                legacy.map(|[dpi, _]| dpi).or_else(|| DETECTED_DPI.get()),
                legacy.is_some(),
            )
        }
    };
    INPUT_STATE.with(|state| state.borrow_mut().profiles = Some(profiles));
    Ok(profiles)
}

pub(in crate::window) fn observe_hardware_dpi(axes: [u16; 2]) {
    if let Ok(mut current) = profiles() {
        let slot = current.matching_slot(axes);
        if let Some(index) = slot {
            current.active = index;
            INPUT_STATE.with_borrow_mut(|state| state.profiles = Some(current));
        }
        refresh_dpi_view(slot);
    }
}

fn highlighted_profile(picker: HWND) -> Option<usize> {
    match super::super::dpi_toast::current() {
        Some(axes) => INPUT_STATE.with_borrow(|state| state.profiles?.matching_slot(axes)),
        None => choose(picker, CB_GETCURSEL),
    }
}

pub(in crate::window) fn refresh_dpi_view(select: Option<usize>) {
    let Some((picker, status)) = DPI_VIEW.with_borrow(|view| *view) else { return };
    let panel = unsafe { GetParent(picker) };
    let count = choose(picker, CB_GETCOUNT).unwrap_or(0).min(DPI_SLOTS);
    if let Some(index) = select.filter(|&index| index < count) {
        unsafe { SendMessageW(picker, CB_SETCURSEL, index, 0) };
    }
    if let Some([x, y]) = super::super::dpi_toast::current() {
        let active = highlighted_profile(picker);
        let summary = match active {
            Some(index) => format!("Profile {}  ·  {x} DPI", index + 1),
            None if x == y => format!("Mouse  ·  {x} DPI"),
            None => format!("Mouse  ·  {x} × {y} DPI"),
        };
        set_text(unsafe { GetDlgItem(panel, DPI_INDICATOR as i32) }, &summary);
        let detail = match active {
            Some(index) if index >= count => "Outside the selected profile count.",
            Some(index) if devices::parse_dpi(&text(unsafe {
                GetDlgItem(panel, (DPI_FIELD + index) as i32)
            })).ok() != Some(x) => "The edited value is not applied yet.",
            Some(_) => "Hold Shift while dragging for 1 DPI per pixel.",
            None => "No unique match in the enabled profiles.",
        };
        set_text(status, &format!("{summary}    |    {detail}"));
    }
    unsafe {
        InvalidateRect(panel, std::ptr::null(), 0);
        for id in DPI_NAMES.take(count) {
            let label = GetDlgItem(panel, id as i32);
            if !label.is_null() { InvalidateRect(label, std::ptr::null(), 0); }
        }
    }
}

pub(super) fn draw_profile_name(item: &windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT) {
    use windows_sys::Win32::Graphics::Gdi::{DT_CENTER, DT_SINGLELINE, DT_VCENTER};
    let index = item.CtlID as usize - DPI_NAME;
    let picker = unsafe { GetDlgItem(GetParent(item.hwndItem), DPI_ACTIVE as i32) };
    let active = !picker.is_null() && highlighted_profile(picker) == Some(index);
    let bounds = [0, 0, item.rcItem.right, item.rcItem.bottom];
    appearance::block(item.hDC, bounds, appearance::SURFACE);
    if active {
        appearance::beveled(item.hDC, bounds, appearance::NAV_SELECTED_FILL, appearance::NAV_SELECTED_EDGE, 5);
    }
    appearance::draw_text(item.hDC, bounds, &format!("Profile {}", index + 1),
        if active { appearance::NAV_INK } else { appearance::TEXT },
        unsafe { SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as usize },
        DT_CENTER | DT_VCENTER | DT_SINGLELINE);
}

fn apply_profiles(profiles: DpiProfiles) -> Result<()> {
    let dpi = profiles.current()?;
    super::super::dpi_toast::apply([dpi; 2])?;
    super::super::dpi_toast::show([dpi; 2]);
    INPUT_STATE.with_borrow_mut(|state| state.profiles = Some(profiles));
    refresh_dpi_view(Some(profiles.active));
    profiles.save()
}

pub fn select_game_slot(root: HWND, slot: Option<usize>) -> Result<()> {
    if INPUT_STATE.with(|state| state.borrow().game_profile == slot) {
        return Ok(());
    }
    let bindings = BindingProfiles::read()?;
    apply_game_bindings(bindings, slot, || start_input(root))
}

fn apply_game_bindings(
    bindings: BindingProfiles,
    slot: Option<usize>,
    listen: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let selected = bindings.slots.get(slot.unwrap_or(bindings.active)).ok_or("Unknown mouse profile")?;
    if !selected.is_empty() {
        listen()?;
    }
    INPUT_STATE.with_borrow_mut(|state| {
        state.game_profile = slot;
        state.pressed.clear();
    });
    bindings.activate();
    Ok(())
}

#[test]
fn changing_game_bindings_requires_input_before_switching_profiles() {
    let parse = || BindingProfiles::parse("active\t0\n0\t4\tprevious\n1\t4\tnext").unwrap();
    apply_game_bindings(parse(), None, || Ok(())).unwrap();
    assert!(apply_game_bindings(parse(), Some(1), || Err("Input unavailable".into())).is_err());
    assert!(apply_game_bindings(parse(), Some(APP_PROFILES), || unreachable!()).is_err());
    INPUT_STATE.with_borrow(|s| {
        assert_eq!(s.game_profile, None);
        assert!(matches!(s.bindings.get(&4), Some(Action::Previous)));
    });
    apply_game_bindings(parse(), Some(1), || Ok(())).unwrap();
    INPUT_STATE.with_borrow(|s| assert!(matches!(s.bindings.get(&4), Some(Action::Next))));
    apply_game_bindings(parse(), Some(2), || unreachable!()).unwrap();
    INPUT_STATE.with_borrow(|s| assert!(s.bindings.is_empty()));
    INPUT_STATE.with_borrow_mut(|s| *s = InputState::default());
}

fn shift_profile(forward: bool) -> Result<()> {
    if dpi_save::defer_shift(forward) { return Ok(()); }
    let current = profiles()?;
    let next = current.shifted(forward);
    if next.active == current.active {
        return Err("Configure at least two DPI profiles first".into());
    }
    apply_profiles(next)
}

fn choose(field: HWND, message: u32) -> Option<usize> {
    usize::try_from(unsafe { SendMessageW(field, message, 0, 0) }).ok()
}

fn combo(window: HWND, bounds: [i32; 4], options: impl IntoIterator<Item = String>) -> HWND {
    combo_id(window, bounds, options, 0)
}

fn combo_id(
    window: HWND,
    bounds: [i32; 4],
    options: impl IntoIterator<Item = String>,
    id: usize,
) -> HWND {
    let field = control(
        window,
        "COMBOBOX",
        "",
        WS_TABSTOP | CBS_DROPDOWNLIST as u32,
        bounds,
        id,
    );
    for option in options {
        unsafe { SendMessageW(field, CB_ADDSTRING, 0, wide(&option).as_ptr() as isize) };
    }
    unsafe { SendMessageW(field, CB_SETCURSEL, 0, 0) };
    field
}

#[derive(Clone)]
struct ButtonView {
    map: Rc<devices::ButtonMap>,
    pick: HWND,
    action: HWND,
    shortcut: HWND,
    status: HWND,
    learning: Rc<Cell<bool>>,
    target: Rc<Cell<Option<(usize, usize)>>>,
    identified: Rc<RefCell<BTreeMap<(usize, usize), u32>>>,
    input_name: HWND,
    map_view: HWND,
}

fn accepts_identification(editing: bool, pressed: bool, learning: bool, code: u32, mapped: bool) -> bool {
    editing && pressed && learning && (code != 1 || !mapped)
}

fn preserve_button_draft(before: Option<u32>, after: Option<u32>) -> bool {
    before.is_some() && before == after
}

#[test]
fn discovery_keeps_the_same_buttons_draft_and_ignores_background_learning() {
    assert!(preserve_button_draft(Some(9), Some(9)));
    assert!(!preserve_button_draft(Some(9), Some(4)));
    assert!(!preserve_button_draft(None, Some(9)));
    assert!(!accepts_identification(false, true, true, 4, false));
    assert!(!accepts_identification(true, false, true, 4, true));
    assert!(!accepts_identification(true, true, true, 1, true));
    assert!(accepts_identification(true, true, true, 4, true));
    assert!(matches!(Action::parse("keys:Ctrl+C"), Ok(Some(Action::Shortcut { .. }))));
    assert!(Action::parse("keys:").is_err());
}

impl ButtonView {
    fn replace_input(&self, window: HWND) -> Result<()> {
        let (view, index) = self.target.get().ok_or("Select the physical control on the button map first.")?;
        let source = self.map.source(view, index)
            .ok_or("Select a side button, wheel click, or wheel tilt. The DPI pair has its own controls.")?;
        if self.learning.get() { return Err("Identify the side button first.".into()); }
        let original = self.chosen().ok_or("Identify this button before replacing its input.")?;
        let root = unsafe { GetAncestor(window, GA_ROOT) };
        let existing = INPUT_STATE.with(|state| state.borrow().replacements.iter()
            .find(|entry| entry.source == source).copied());
        if existing.is_none() && INPUT_STATE.with(|state| state.borrow().replacements.iter().any(|entry| entry.original_code == original)) {
            return Err("Another replaced button uses the same original input. Restore the mouse before changing plates.".into());
        }
        let capacity = devices::mouse_model()?.markers;
        let key = existing.map(|entry| entry.key).or_else(|| (0..capacity).find(|&key| INPUT_STATE.with(|state| state.borrow().replacements.iter().all(|entry| entry.key != key))))
            .ok_or("All replacement triggers are in use.")?;
        self.save()?;
        if existing.is_none() && !reserve_marker(root, key) {
            return Err("Windows could not reserve the replacement trigger.".into());
        }
        let result = devices::replace_naga_button(source, key, existing.map_or(original, |entry| entry.original_code));
        if existing.is_none() {
            unsafe { UnregisterHotKey(root, MARKER_HOTKEY + i32::from(key)); }
        }
        refresh_replacements(root);
        result?;
        set_text(self.status, "Replacement saved and verified on the mouse.");
        Ok(())
    }

    fn select_code(&self, code: u32) {
        INPUT_STATE.with(|state| state.borrow_mut().buttons.insert(code));
        self.refresh(Some(code));
    }

    fn chosen(&self) -> Option<u32> {
        let index = choose(self.pick, LB_GETCURSEL)?;
        let code = unsafe { SendMessageW(self.pick, LB_GETITEMDATA, index, 0) };
        u32::try_from(code).ok().filter(|&code| code != 0)
    }

    fn refresh_detected(&self) {
        let before = self.chosen();
        self.rebuild_list(before);
        if !preserve_button_draft(before, self.chosen()) {
            self.show_binding();
        }
    }

    fn refresh(&self, select: Option<u32>) {
        self.rebuild_list(select.or_else(|| self.chosen()));
        self.show_binding();
    }

    fn rebuild_list(&self, previous: Option<u32>) {
        unsafe {
            SendMessageW(self.pick, LB_RESETCONTENT, 0, 0);
        }
        INPUT_STATE.with(|state| {
            let state = state.borrow();
            for &button in &state.buttons {
                let mut name = button_name(button);
                if let Some(action) = state.bindings.get(&button) {
                    name.push_str("  |  ");
                    name.push_str(action.display());
                }
                unsafe {
                    let index =
                        SendMessageW(self.pick, LB_ADDSTRING, 0, wide(&name).as_ptr() as isize);
                    if index >= 0 {
                        SendMessageW(self.pick, LB_SETITEMDATA, index as usize, button as isize);
                        if Some(button) == previous || (previous.is_none() && index == 0) {
                            SendMessageW(self.pick, LB_SETCURSEL, index as usize, 0);
                        }
                    }
                }
            }
        });
    }

    fn show_binding(&self) {
        let selected = self.chosen();
        set_text(
            self.input_name,
            &selected.map_or_else(|| "Select a mouse control".into(), button_name),
        );
        let action = selected.and_then(|button| {
            INPUT_STATE.with(|state| state.borrow().bindings.get(&button).cloned())
        });
        let (index, shortcut) = match action {
            None => (0, String::new()),
            Some(Action::Previous) => (1, String::new()),
            Some(Action::Next) => (2, String::new()),
            Some(Action::Disabled) => (5, String::new()),
            Some(Action::NextApp) => (6, String::new()),
            Some(Action::Macro(name)) => {
                (4, name.strip_prefix("macro:").unwrap_or(&name).to_owned())
            }
            Some(Action::Shortcut { text, .. }) => {
                (3, text.strip_prefix("keys:").unwrap_or(&text).to_owned())
            }
        };
        unsafe { SendMessageW(self.action, CB_SETCURSEL, index, 0) };
        set_text(self.shortcut, &shortcut);
    }

    fn save(&self) -> Result<()> {
        if self.learning.get()
            || self
                .target
                .get()
                .is_some_and(|(view, index)| view == 0 && self.map.top.get(index).is_none_or(|entry| entry.code.is_none()))
        {
            return Err("Select an identified input before saving an assignment".into());
        }
        let button = self
            .chosen()
            .ok_or("Select a detected mouse button first")?;
        let action = match choose(self.action, CB_GETCURSEL).unwrap_or(0) {
            0 => None,
            1 => Some(Action::Previous),
            2 => Some(Action::Next),
            5 => Some(Action::Disabled),
            6 => Some(Action::NextApp),
            4 => {
                let name = text(self.shortcut);
                let name = name.trim();
                if !macros::contains_macro(name) {
                    return Err("Enter the name of a saved macro".into());
                }
                Action::parse(&format!("macro:{name}"))?
            }
            _ => Action::parse(&format!("keys:{}", text(self.shortcut).trim()))?,
        };
        let mut profiles = BindingProfiles::read()?;
        profiles.active = INPUT_STATE.with(|state| state.borrow().profile);
        let entries = &mut profiles.slots[profiles.active];
        if let Some(action) = action {
            entries.insert(button, action);
        } else {
            entries.remove(&button);
        }
        profiles.save()?;
        profiles.activate();
        self.refresh(Some(button));
        set_text(self.status, "Assignment saved.");
        Ok(())
    }
}

pub struct MousePage {
    window: HWND,
    dpi_loaded: bool,
    dpi_controls: Vec<HWND>,
    button_controls: Vec<HWND>,
    assignment_controls: Vec<HWND>,
    assignment_open: bool,
    dpi_rows: [[HWND; 3]; DPI_SLOTS],
    count: HWND,
    active_label: HWND,
    active: HWND,
    startup: HWND,
    status: HWND,
    buttons_tab: bool,
    buttons: ButtonView,
    onboard: [HWND; 2],
    onboard_status: HWND,
    map_view: HWND,
    hotspots: [HWND; 12],
}

impl MousePage {
    pub fn new(window: HWND, model: &devices::MouseModel) -> Self {
        Self::with_map(window, devices::naga_button_map().unwrap_or_default(), model)
    }

    fn with_map(window: HWND, map: devices::ButtonMap, model: &devices::MouseModel) -> Self {
        appearance::title(label(window, "MOUSE", [super::HEADER_X, super::HEADER_Y, 600, 48]));
        caption(
            window,
            &model.name,
            [super::HEADER_X, super::CAPTION_Y, 600, 21],
            appearance::LABEL_MUTED,
        );
        for (label, id, bounds) in MOUSE_TABS {
            if id == super::super::MOUSEPAD && !crate::hardware::Device::Firefly.enabled() {
                continue;
            }
            button(window, label, bounds, id);
        }
        let config = dpi_save::editor_draft();
        let defaults = config
            .as_ref()
            .copied()
            .unwrap_or_else(|_| DpiProfiles::from_model(model, None, false));
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            });
        }
        let mut dpi_controls = vec![
            caption(
                window,
                "Profile",
                [45, 202, 108, 24],
                appearance::LABEL_CARD_MUTED,
            ),
            caption(
                window,
                "DPI",
                [164, 202, 102, 24],
                appearance::LABEL_CARD_MUTED,
            ),
        ];
        let dpi_rows = std::array::from_fn(|index| {
            let [x, y, width, height] = dpi_box(index);
            let name = control(
                window, "STATIC", &format!("Profile {}", index + 1),
                super::super::STATIC_OWNER_DRAW, [43, y + 1, 106, 28], DPI_NAME + index,
            );
            let value = defaults.slots[index].map_or_else(String::new, |dpi| dpi.to_string());
            let field = control(
                window,
                "EDIT",
                &value,
                WS_TABSTOP | (ES_NUMBER | ES_CENTER | ES_AUTOHSCROLL) as u32,
                [x + 5, y + 3, width - 10, height - 6],
                DPI_FIELD + index,
            );
            let slider = control(
                window,
                "msctls_trackbar32",
                &format!("Profile {} DPI", index + 1),
                WS_TABSTOP | TBS_NOTICKS,
                [290, y, 344, 30],
                DPI_SLIDER + index,
            );
            super::super::fields::install_native_edit(field);
            unsafe {
                SetWindowSubclass(field, Some(dpi_field_proc), 3, 0);
                SetWindowSubclass(slider, Some(dpi_slider_proc), 3, 0);
                let range = ((model.max as isize) << 16) | model.min as isize;
                SendMessageW(slider, TBM_SETRANGE, 0, range);
                SendMessageW(slider, TBM_SETLINESIZE, 0, 1);
                SendMessageW(slider, TBM_SETPAGESIZE, 0, 50);
            }
            position_dpi(slider, defaults.slots[index].unwrap_or(model.min));
            [name, field, slider]
        });
        let count = combo_id(window, [535, 195, 100, 170],
            (1..=model.count).map(|count| count.to_string()), DPI_COUNT);
        let active_label = label(window, "Active profile", [28, 479, 125, 26]);
        let active = combo_id(
            window,
            [157, 477, 150, 170],
            std::iter::empty::<String>(),
            DPI_ACTIVE,
        );
        let startup = control(
            window,
            "BUTTON",
            "Reapply at Windows sign-in",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            [321, 474, 297, 29],
            DPI_STARTUP,
        );
        unsafe {
            SendMessageW(count, CB_SETCURSEL, defaults.count - 1, 0);
            SendMessageW(startup, BM_SETCHECK, usize::from(defaults.startup), 0);
        }
        let number = |dpi: u16| if dpi < 1000 { dpi.to_string() } else { format!("{},{:03}", dpi / 1000, dpi % 1000) };
        let range = format!("{} \u{2013} {}", number(model.min), number(model.max));
        dpi_controls.extend([
            caption(window, &range, [290, 202, 108, 24], appearance::LABEL_CARD_MUTED),
            caption(window, "Profile count", [405, 202, 123, 24], appearance::LABEL_CARD_MUTED),
            count,
            active_label,
            active,
            startup,
        ]);
        let status = caption(
            window,
            "Type a DPI or drag the slider. Hold Shift while dragging for 1 DPI per pixel.",
            [28, 531, 638, 53],
            appearance::LABEL_MUTED,
        );
        let dpi_loaded = config.is_ok();
        if let Err(error) = config {
            crate::settings::log("dpi-load", &error.to_string());
            set_text(status, "Could not open saved DPI profiles. See Logs for details.");
        }
        dpi_controls.push(status);
        DPI_VIEW.with(|view| view.replace(Some((active, status))));

        let map = Rc::new(map);
        let map_view = combo_id(
            window,
            [42, 230, 181, 167],
            std::iter::once("Top controls".to_owned()).chain(
                map.plates.iter().map(|plate| format!("{}-button side plate", plate.len()))
            ),
            MAP_VIEW,
        );
        let hotspots = std::array::from_fn(|index| {
            control(
                window,
                "BUTTON",
                "",
                WS_TABSTOP,
                [43, 278, 102, 30],
                MAP_BUTTON + index,
            )
        });
        let pick = control(
            window,
            "LISTBOX",
            "",
            WS_TABSTOP | LBS_NOTIFY as u32,
            [412, 278, 232, 65],
            BUTTON_PICK,
        );
        let input_name = caption(
            window,
            "",
            [412, 235, 234, 26],
            appearance::LABEL_CARD_MUTED,
        );
        let action = combo(
            window,
            [412, 375, 232, 256],
            [
                "Default action",
                "Previous DPI profile",
                "Next DPI profile",
                "Keyboard shortcut",
                "Run saved macro",
                "Disable (with Replace input)",
                "Next mouse profile",
            ]
            .map(String::from),
        );
        let shortcut = edit(window, "", [417, 437, 222, 24]);
        let button_status = caption(
            window,
            "Select a control on the map or use Identify.",
            [28, 538, 638, 30],
            appearance::LABEL_MUTED,
        );
        let physical = &map.choices;
        let onboard = [[28, 606, 184, 270], [225, 606, 184, 270]].map(|bounds| {
            combo(
                window,
                bounds,
                physical.iter().map(|(_, name)| name.clone()),
            )
        });
        unsafe {
            SendMessageW(onboard[1], CB_SETCURSEL, 1, 0);
        }
        let onboard_status = caption(window, "", [28, 644, 445, 36], appearance::LABEL_MUTED);
        let assignment_controls = vec![
            caption(
                window,
                "Assignment",
                [423, 200, 157, 27],
                appearance::LABEL_CARD_HEADING,
            ),
            control(
                window,
                "BUTTON",
                "Close",
                WS_TABSTOP,
                [588, 199, 62, 27],
                CLOSE_ASSIGNMENT,
            ),
            input_name,
            pick,
            caption(
                window,
                "Action",
                [412, 350, 225, 23],
                appearance::LABEL_CARD_MUTED,
            ),
            action,
            caption(
                window,
                "Shortcut or saved macro name",
                [412, 410, 233, 22],
                appearance::LABEL_CARD_MUTED,
            ),
            shortcut,
            control(
                window,
                "BUTTON",
                "Identify",
                WS_TABSTOP,
                [412, 478, 92, 35],
                BUTTON_LEARN,
            ),
            control(window, "BUTTON", "Replace input", WS_TABSTOP, [514, 478, 130, 35], REPLACE_INPUT),
        ];
        let mut button_controls = vec![
            map_view,
            caption(window, "Button map", [42, 197, 200, 27], appearance::LABEL_CARD_HEADING),
            control(window, "BUTTON", "Detected inputs", WS_TABSTOP, [235, 229, 151, 30], OPEN_ASSIGNMENT),
            button_status,
            caption(window, "Previous DPI", [28, 575, 187, 22], appearance::LABEL_MUTED),
            caption(window, "Next DPI", [225, 575, 184, 22], appearance::LABEL_MUTED),
            caption(window, "Onboard controls", [422, 575, 236, 22], DPI_INDICATOR),
            onboard[0], onboard[1], onboard_status,
            control(window, "BUTTON", "Write DPI pair", WS_TABSTOP, [422, 602, 126, 36], DPI_ONLY),
            control(window, "BUTTON", "Restore all", WS_TABSTOP, [559, 602, 105, 36], RESTORE_ONBOARD),
            caption(window, "Write saves the pair and DPI stages to the mouse.\r\nRestore all reverts backed-up stages and buttons.",
                [28, 681, 445, 42], appearance::LABEL_MUTED),
        ];
        button_controls.extend(hotspots);
        if map.top.is_empty() {
            set_text(button_status, "Button map unavailable. Check the matching mouse module.");
            for field in [map_view, onboard[0], onboard[1], unsafe { GetDlgItem(window, DPI_ONLY as i32) },
                          unsafe { GetDlgItem(window, REPLACE_INPUT as i32) }] {
                if !field.is_null() { unsafe { EnableWindow(field, 0) }; }
            }
        }
        let buttons = ButtonView {
            map,
            pick,
            action,
            shortcut,
            status: button_status,
            learning: Default::default(),
            target: Default::default(),
            identified: Default::default(),
            input_name,
            map_view,
        };
        BUTTON_VIEW.with(|view| view.replace(Some(buttons.clone())));
        let mut page = Self {
            window,
            dpi_loaded,
            dpi_controls,
            button_controls,
            assignment_controls,
            assignment_open: false,
            dpi_rows,
            count,
            active_label,
            active,
            startup,
            status,
            buttons_tab: false,
            buttons,
            onboard,
            onboard_status,
            map_view,
            hotspots,
        };
        page.update_dpi_count(defaults.active);
        page.show_tab(false);
        page
    }

    fn show_tab(&mut self, buttons: bool) {
        if self.buttons_tab != buttons {
            super::super::clear_saved(unsafe { GetAncestor(self.window, GA_ROOT) });
        }
        self.buttons_tab = buttons;
        self.assignment_open = false;
        self.buttons.learning.set(false);
        self.buttons.target.set(None);
        for (controls, visible) in [
            (&self.dpi_controls, !buttons),
            (&self.button_controls, buttons),
        ] {
            for &control in controls {
                if super::shown_in_parent(control) != visible {
                    unsafe { ShowWindow(control, if visible { SW_SHOWNA } else { SW_HIDE }) };
                }
            }
        }
        if buttons {
            if let Err(error) = start_input(unsafe { GetAncestor(self.window, GA_ROOT) }) {
                set_text(self.buttons.status, &error.to_string());
            }
            self.buttons.refresh(None);
        }
        self.show_dpi_rows();
        self.layout_map();
    }

    fn profile_count(&self) -> usize {
        choose(self.count, CB_GETCURSEL).map_or_else(|| choose(self.count, CB_GETCOUNT).unwrap_or(1).clamp(1, DPI_SLOTS), |index| index + 1)
    }

    fn show_dpi_rows(&self) {
        let count = if self.buttons_tab { 0 } else { self.profile_count() };
        for (index, row) in self.dpi_rows.iter().enumerate() {
            let visible = index < count;
            for &widget in row {
                if super::shown_in_parent(widget) != visible {
                    unsafe { ShowWindow(widget, if visible { SW_SHOWNA } else { SW_HIDE }) };
                }
            }
        }
        if !self.buttons_tab {
            let moves = self.dpi_positions().map(|(control, bounds)| {
                (control, super::scale::bounds(self.window, bounds))
            });
            super::scale::place_children(&moves);
        }
    }

    fn update_dpi_count(&self, active: usize) {
        let count = self.profile_count();
        let configured = |index: usize| devices::parse_dpi(&text(self.dpi_rows[index][1])).is_ok();
        let active = if active < count && configured(active) {
            active
        } else {
            (0..count).find(|&index| configured(index)).unwrap_or(0)
        };
        unsafe {
            SendMessageW(self.active, CB_RESETCONTENT, 0, 0);
            for index in 1..=count {
                SendMessageW(self.active, CB_ADDSTRING, 0, wide(&format!("Profile {index}")).as_ptr() as isize);
            }
            SendMessageW(self.active, CB_SETCURSEL, active, 0);
        }
        self.show_dpi_rows();
        refresh_dpi_view(None);
    }

    fn hidden_height(&self) -> i32 {
        (DPI_SLOTS.saturating_sub(self.profile_count()) * 43) as i32
    }

    fn dpi_positions(&self) -> [(HWND, [i32; 4]); 4] {
        let gap = self.hidden_height();
        [
            (self.active_label, [28, 479 - gap, 125, 26]),
            (self.active, [157, 477 - gap, 150, 170]),
            (self.startup, [321, 474 - gap, 297, 29]),
            (self.status, [28, 531 - gap, 638, 53]),
        ]
    }

    pub(super) fn layout_positions(&self) -> Vec<(HWND, [i32; 4])> {
        if self.buttons_tab { self.map_positions() } else { self.dpi_positions().to_vec() }
    }

    fn map_positions(&self) -> Vec<(HWND, [i32; 4])> {
        if !self.buttons_tab {
            return Vec::new();
        }
        let view = choose(self.map_view, CB_GETCURSEL).unwrap_or(0);
        let count = self.buttons.map.count(view);
        self.hotspots[..count].iter().enumerate().map(|(index, &button)| {
            let bounds = if view == 0 {
                self.callout_bounds(index)
            } else {
                self.side_button_bounds(view, index)
            };
            (button, bounds)
        }).collect()
    }

    fn layout_map(&self) {
        let view = choose(self.map_view, CB_GETCURSEL).unwrap_or(0);
        let positions = self.map_positions();
        for &control in &self.assignment_controls {
            unsafe {
                ShowWindow(
                    control,
                    if self.buttons_tab && self.assignment_open {
                        SW_SHOWNA
                    } else {
                        SW_HIDE
                    },
                )
            };
        }
        for (index, &button) in self.hotspots.iter().enumerate() {
            let visible = index < positions.len();
            if visible {
                let title = if view == 0 {
                    self.buttons.map.top[index].label.clone()
                } else {
                    (index + 1).to_string()
                };
                set_text(button, &title);
            }
            unsafe {
                ShowWindow(button, if visible { SW_SHOWNA } else { SW_HIDE });
            }
        }
        let moves: Vec<_> = positions
            .into_iter()
            .map(|(button, bounds)| (button, super::scale::bounds(self.window, bounds)))
            .collect();
        super::scale::place_children(&moves);
        super::scale::invalidate_children(self.window);
    }

    fn map_center(&self) -> i32 {
        if self.assignment_open {
            213
        } else {
            345
        }
    }

    fn photo_bounds(&self) -> [i32; 4] {
        let width = if self.assignment_open { 146 } else { 168 };
        [
            self.map_center() - width / 2,
            MOUSE_TOP,
            width,
            width * 3 / 2,
        ]
    }

    fn callout_bounds(&self, index: usize) -> [i32; 4] {
        let item = &self.buttons.map.top[index];
        let (right, row) = (item.right, item.row);
        let x = match (self.assignment_open, right) {
            (false, false) => 86,
            (false, true) => 494,
            (true, false) => 42,
            (true, true) => 278,
        };
        [x, 274 + 46 * row, 109, 30]
    }

    fn anchor(&self, index: usize) -> POINT {
        let [x, y, width, height] = self.photo_bounds();
        let [px, py] = self.buttons.map.top[index].anchor;
        POINT {
            x: x + px * width / mouse_art::WIDTH,
            y: y + py * height / mouse_art::HEIGHT,
        }
    }

    fn plate(&self) -> [i32; 4] {
        [self.map_center() - 141, 275, 282, 232]
    }

    fn side_button_bounds(&self, view: usize, index: usize) -> [i32; 4] {
        let [left, top, _, _] = self.plate();
        let [x, y, w, h] = self.buttons.map.plates[view - 1][index].rect;
        [left + x, top + y, w, h]
    }

    pub fn pick_picture(&mut self, point: POINT) -> bool {
        if !self.buttons_tab || choose(self.map_view, CB_GETCURSEL) != Some(0) {
            return false;
        }
        let [x, y, w, h] = self.photo_bounds();
        if !(x..x + w).contains(&point.x) || !(y..y + h).contains(&point.y) {
            return false;
        }
        let nearest = (0..self.buttons.map.top.len())
            .map(|index| {
                let anchor = self.anchor(index);
                let distance = (point.x - anchor.x).pow(2) + (point.y - anchor.y).pow(2);
                (distance, index)
            })
            .min();
        if let Some((_, index)) = nearest.filter(|(distance, _)| *distance <= 16 * 16) {
            self.map_button(index);
            true
        } else {
            false
        }
    }

    fn map_button(&mut self, index: usize) {
        let view = choose(self.map_view, CB_GETCURSEL).unwrap_or(0);
        if index >= self.buttons.map.count(view) { return; }
        self.assignment_open = true;
        let target = (view, index);
        self.buttons.target.set(Some(target));
        self.buttons.learning.set(false);
        let known = if view == 0 {
            self.buttons.map.top[index].code
        } else {
            self.buttons.map.plates[view - 1][index].code
                .or_else(|| self.buttons.identified.borrow().get(&target).copied())
        };
        let source = self.buttons.map.source(view, index);
        let known = source.and_then(|source| INPUT_STATE.with(|state| state.borrow().replacements.iter()
            .find(|entry| entry.source == source).map(|entry| entry.original_code))).or(known);
        if let Some(code) = known {
            self.buttons.select_code(code);
            set_text(
                self.buttons.status,
                "Replace input writes to the mouse and needs Redline running.",
            );
        } else if view == 0 {
            unsafe { SendMessageW(self.buttons.pick, LB_SETCURSEL, usize::MAX, 0) };
            self.buttons.show_binding();
            set_text(
                self.buttons.input_name,
                &self.buttons.map.top[index].label,
            );
            set_text(
                self.buttons.status,
                "Select the pair below and use Write DPI pair to program the mouse.",
            );
        } else {
            unsafe { SendMessageW(self.buttons.pick, LB_SETCURSEL, usize::MAX, 0) };
            self.buttons.show_binding();
            set_text(
                self.buttons.input_name,
                &format!("Side button {}", index + 1),
            );
            self.buttons.learning.set(true);
            set_text(
                self.buttons.status,
                &format!(
                    "Press side button {} once to identify its input.",
                    index + 1
                ),
            );
        }
        self.layout_map();
    }

    fn draft_profiles(&self) -> Result<DpiProfiles> {
        if !self.dpi_loaded {
            return Err("DPI profiles were unreadable. Reload a valid preset before saving.".into());
        }
        let stored = profiles()?;
        let count = self.profile_count();
        let mut profiles = DpiProfiles {
            slots: stored.slots,
            count,
            active: choose(self.active, CB_GETCURSEL).unwrap_or(0),
            startup: unsafe { SendMessageW(self.startup, BM_GETCHECK, 0, 0) } == 1,
        };
        for (index, (slot, &[_, field, _])) in profiles.slots.iter_mut().zip(&self.dpi_rows).enumerate() {
            let value = text(field);
            if value.trim().is_empty() {
                *slot = None;
            } else {
                match devices::parse_dpi(&value) {
                    Ok(dpi) => *slot = Some(dpi),
                    Err(error) if index < count => return Err(error),
                    Err(_) => (),
                }
            }
        }
        profiles.current()?;
        Ok(profiles)
    }

    fn save_hotkey_draft(&self) -> Result<()> {
        if self.assignment_open && !self.buttons.learning.get() && self.buttons.chosen().is_some() {
            self.buttons.save()?;
        }
        Ok(())
    }

    fn save_dpi_settings(&self, profiles: DpiProfiles) -> Result<()> {
        profiles.save()?;
        INPUT_STATE.with(|state| state.borrow_mut().profiles = Some(profiles));
        Ok(())
    }

    pub fn save_draft(&self) -> Result<()> {
        dpi_save::check_disk(profiles()?, DpiProfiles::read()?)?;
        let profiles = self.draft_profiles()?;
        self.save_hotkey_draft()?;
        self.save_dpi_settings(profiles)
    }

    pub fn handle(&mut self, command: usize) -> Result<()> {
        if dpi_saving() && matches!(command, REPLACE_INPUT | DPI_ONLY | RESTORE_ONBOARD | SAVE_DPI_SETTINGS) {
            return Err("Wait for the current DPI save to finish.".into());
        }
        if matches!(command, REPLACE_INPUT | DPI_ONLY | RESTORE_ONBOARD)
            && (!self.buttons_tab
                || (command == REPLACE_INPUT && !self.assignment_open)
                || unsafe { IsWindowVisible(GetDlgItem(self.window, command as i32)) } == 0)
        {
            return Ok(());
        }
        match command {
            DPI_ACTIVE => refresh_dpi_view(None),
            DPI_TAB => self.show_tab(false),
            BUTTONS_TAB => self.show_tab(true),
            DPI_COUNT => self.update_dpi_count(choose(self.active, CB_GETCURSEL).unwrap_or(0)),
            SAVE_DPI_SETTINGS => {
                let root = unsafe { GetAncestor(self.window, GA_ROOT) };
                dpi_save::begin(root, profiles()?, self.draft_profiles()?)?;
                self.report(dpi_save::SAVING);
            }
            SAVE_HOTKEY_SETTINGS => {
                self.save_hotkey_draft()?;
                super::super::profile_backup::save_section(super::super::profile_backup::Section::HotKeys)?;
                self.report("Hot keys saved and applied.");
            }
            MAP_VIEW => {
                self.assignment_open = false;
                self.buttons.target.set(None);
                self.buttons.learning.set(false);
                self.layout_map();
            }
            id if MAP_BUTTONS.contains(&id) => self.map_button(id - MAP_BUTTON),
            CLOSE_ASSIGNMENT => {
                self.assignment_open = false;
                self.buttons.target.set(None);
                self.buttons.learning.set(false);
                self.layout_map();
            }
            OPEN_ASSIGNMENT => {
                self.assignment_open = true;
                self.buttons.target.set(None);
                self.buttons.learning.set(false);
                self.buttons.refresh(None);
                self.layout_map();
            }
            BUTTON_PICK => {
                self.buttons.target.set(None);
                self.buttons.learning.set(false);
                self.buttons.show_binding();
            }
            BUTTON_LEARN => {
                self.buttons.target.set(None);
                self.buttons.learning.set(true);
                set_text(
                    self.buttons.status,
                    "Press the mouse button you want to identify.",
                );
            }
            REPLACE_INPUT => self.buttons.replace_input(self.window)?,
            DPI_ONLY => {
                let choices = &self.buttons.map.choices;
                let sources = self.onboard.map(|control| {
                    choose(control, CB_GETCURSEL)
                        .and_then(|index| choices.get(index))
                        .map(|entry| entry.0)
                });
                let [Some(previous), Some(next)] = sources else {
                    return Err("Select the previous and next buttons".into());
                };
                let profiles = profiles()?;
                super::super::dpi_toast::stop_monitor();
                let result = devices::set_naga_dpi_only(previous, next, profiles);
                super::super::dpi_toast::start_monitor(unsafe { GetAncestor(self.window, GA_ROOT) });
                set_text(
                    self.onboard_status,
                    &result.map_or_else(
                        |error| error.to_string(),
                        |_| "Mouse verified both DPI-only buttons.".into(),
                    ),
                );
            }
            RESTORE_ONBOARD => {
                super::super::dpi_toast::stop_monitor();
                let result = devices::restore_naga_replacements().and_then(|restored| {
                    match devices::restore_naga_buttons() {
                        Err(error) if restored && error.downcast_ref::<io::Error>().is_some_and(|error| error.kind() == io::ErrorKind::NotFound) => Ok(()),
                        result => result,
                    }
                });
                refresh_replacements(unsafe { GetAncestor(self.window, GA_ROOT) });
                super::super::dpi_toast::start_monitor(unsafe { GetAncestor(self.window, GA_ROOT) });
                set_text(
                    self.onboard_status,
                    &result.map_or_else(
                        |error| error.to_string(),
                        |_| "Original onboard settings restored.".into(),
                    ),
                );
            }
            _ => {}
        }
        Ok(())
    }

    pub fn report(&self, error: &str) {
        set_text(
            if self.buttons_tab {
                self.buttons.status
            } else {
                self.status
            },
            error,
        );
    }

    pub fn paint(&self, dc: HDC) {
        appearance::card(
            dc,
            if self.buttons_tab {
                [25, appearance::TAB_ROW_Y + 46 + appearance::TAB_CONTENT_GAP, if self.assignment_open { 373 } else { 639 }, 340]
            } else {
                [25, appearance::TAB_ROW_Y + 46 + appearance::TAB_CONTENT_GAP, 639, 274 - self.hidden_height()]
            },
        );
        let field = |bounds| {
            appearance::beveled(dc, bounds, appearance::FIELD, appearance::OUTLINE, 5)
        };
        if self.buttons_tab {
            if self.assignment_open {
                appearance::card(dc, [406, 187, 262, 340]);
                appearance::block(dc, [420, 229, 231, 1], appearance::OUTLINE);
                field([412, 432, 232, 33]);
            }
            if choose(self.map_view, CB_GETCURSEL) == Some(0) {
                super::super::lighting_stage::draw_hotkeys_mouse(dc, self.photo_bounds());
                let active = self
                    .buttons
                    .target
                    .get()
                    .filter(|&(view, _)| view == 0)
                    .map(|(_, index)| index);
                for index in (0..self.buttons.map.top.len())
                    .filter(|&index| Some(index) != active)
                    .chain(active)
                {
                    self.draw_callout(dc, index, Some(index) == active);
                }
            } else {
                appearance::beveled(
                    dc,
                    self.plate(),
                    appearance::SURFACE,
                    appearance::OUTLINE,
                    18,
                );
                let cx = self.map_center();
                let count = self.buttons.map.count(choose(self.map_view, CB_GETCURSEL).unwrap_or(0));
                if count == 7 {
                    appearance::beveled(dc, [cx - 36, 355, 72, 72], appearance::FIELD, appearance::OUTLINE, 21);
                    appearance::slashes(dc, cx - 10, 386, 3, appearance::NAV_SELECTED_FILL, appearance::FIELD);
                } else if count == 2 {
                    for y in [332, 446] {
                        appearance::block(dc, [cx - 95, y, 190, 1], appearance::OUTLINE);
                    }
                    appearance::slashes(dc, cx - 10, 311, 3, appearance::NAV_SELECTED_FILL, appearance::SURFACE);
                }
            }
        } else {
            appearance::block(dc, [45, 229, 590, 1], appearance::OUTLINE);
            let active = highlighted_profile(self.active);
            let focused = unsafe { GetFocus() };
            for index in 0..self.profile_count() as i32 {
                let bounds = dpi_box(index as usize);
                let y = bounds[1];
                if active == Some(index as usize) {
                    appearance::block(dc, [34, y + 5, 3, 20], appearance::NAV_SELECTED_FILL);
                }
                if self.dpi_rows[index as usize][1] == focused {
                    appearance::beveled(dc, bounds, appearance::FIELD, appearance::ACCENT, 5);
                } else {
                    field(bounds);
                }
            }
        }
    }

    fn draw_callout(&self, dc: HDC, index: usize, active: bool) {
        let right = self.buttons.map.top[index].right;
        let [x, y, width, height] = self.callout_bounds(index);
        let end_x = if right { x - 5 } else { x + width + 5 };
        let end_y = y + height / 2;
        let anchor = self.anchor(index);
        let elbow_x = anchor.x + (end_x - anchor.x) * 2 / 3;
        let color = if active {
            appearance::ACCENT
        } else {
            appearance::rgb(116, 111, 116)
        };
        let path = [
            anchor,
            POINT {
                x: elbow_x,
                y: end_y,
            },
            POINT { x: end_x, y: end_y },
        ];
        unsafe {
            let pen = CreatePen(PS_SOLID, if active { 2 } else { 1 }, color);
            let old = SelectObject(dc, pen);
            Polyline(dc, path.as_ptr(), path.len() as i32);
            SelectObject(dc, old);
            DeleteObject(pen);
        }
        appearance::rounded(
            dc,
            appearance::rect([anchor.x - 3, anchor.y - 3, 7, 7]),
            color,
            Some(appearance::SURFACE),
            7,
        );
    }
}

pub(crate) fn active_tab() -> usize {
    BUTTON_VIEW.with(|view| {
        if view
            .borrow()
            .as_ref()
            .is_some_and(|view| unsafe { GetWindowLongW(view.map_view, GWL_STYLE) as u32 & WS_VISIBLE != 0 })
        {
            BUTTONS_TAB
        } else {
            DPI_TAB
        }
    })
}

pub(crate) fn save_command() -> Option<usize> {
    Some(match active_tab() {
        BUTTONS_TAB => SAVE_HOTKEY_SETTINGS,
        _ => SAVE_DPI_SETTINGS,
    })
}

pub(crate) fn active_hotspot(id: usize) -> bool {
    MAP_BUTTONS.contains(&id)
        && BUTTON_VIEW.with(|view| {
            view.try_borrow()
                .ok()
                .and_then(|view| view.as_ref().and_then(|view| view.target.get()))
                .is_some_and(|(_, index)| index == id - MAP_BUTTON)
        })
}

fn dpi_box(index: usize) -> [i32; 4] {
    [160, 236 + index as i32 * 43, 112, 30]
}

pub(super) fn focus_dpi_border(panel: HWND, point: POINT) -> bool {
    for index in 0..DPI_SLOTS {
        let [x, y, width, height] = super::scale::bounds(panel, dpi_box(index));
        if (x..x + width).contains(&point.x) && (y..y + height).contains(&point.y) {
            unsafe {
                let field = GetDlgItem(panel, (DPI_FIELD + index) as i32);
                if field.is_null() || !super::shown_in_parent(field) || IsWindowEnabled(field) == 0 {
                    return false;
                }
                SetFocus(field);
                SendMessageW(field, EM_SETSEL, 0, -1);
                return true;
            }
        }
    }
    false
}

unsafe extern "system" fn dpi_field_proc(
    field: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize,
) -> LRESULT {
    unsafe {
        if matches!(message, WM_SETFOCUS | WM_KILLFOCUS) {
            let result = DefSubclassProc(field, message, w, l);
            let panel = GetParent(field);
            if message == WM_SETFOCUS {
                SendMessageW(field, EM_SETSEL, 0, -1);
            }
            let sibling = w as HWND;
            let transfer = !sibling.is_null() && GetParent(sibling) == panel
                && DPI_FIELDS.contains(&(GetDlgCtrlID(sibling) as usize));
            if !transfer {
                macros::dpi_focus(GetAncestor(panel, GA_ROOT), message == WM_SETFOCUS);
            }
            let index = GetDlgCtrlID(field) as usize - DPI_FIELD;
            let rect = appearance::rect(super::scale::bounds(panel, dpi_box(index)));
            InvalidateRect(panel, &rect, 0);
            return result;
        }
        if message == WM_NCHITTEST {
            let hit = DefSubclassProc(field, message, w, l);
            return if hit == HTBORDER as isize { HTCLIENT as isize } else { hit };
        }
        if message == WM_KEYDOWN && w == b'A' as usize && GetKeyState(VK_CONTROL as i32) < 0 {
            SendMessageW(field, EM_SETSEL, 0, -1);
            return 0;
        }
        if message == WM_LBUTTONDOWN && GetFocus() != field {
            SetFocus(field);
            return 0;
        }
        DefSubclassProc(field, message, w, l)
    }
}

#[derive(Clone, Copy)]
struct DpiDrag {
    last_x: i32,
    left: i32,
    right: i32,
}

impl DpiDrag {
    fn value_at(&mut self, x: i32, previous: i32, fine: bool) -> u16 {
        let delta = x - self.last_x;
        self.last_x = x;
        let Ok(model) = devices::mouse_model() else { return previous as u16 };
        let low = i32::from(model.min);
        let high = i32::from(model.max);
        if fine || delta == 0 {
            return (previous + delta).clamp(low, high) as u16;
        }
        let span = (self.right - self.left).max(1);
        let offset = (x - self.left).clamp(0, span);
        (low + (offset * (high - low) + span / 2) / span) as u16
    }
}

thread_local! {
    static DPI_DRAG: Cell<Option<(HWND, DpiDrag)>> = const { Cell::new(None) };
}

unsafe extern "system" fn dpi_slider_proc(
    slider: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize,
) -> LRESULT {
    use windows_sys::Win32::{Foundation::RECT, UI::Controls::{TBM_GETCHANNELRECT, TBM_GETTHUMBRECT}};
    let x = i32::from(l as i16);
    unsafe {
        if message == WM_LBUTTONDOWN {
            let mut thumb = RECT::default();
            SendMessageW(slider, TBM_GETTHUMBRECT, 0, (&mut thumb as *mut RECT) as isize);
            let mut rail = RECT::default();
            SendMessageW(slider, TBM_GETCHANNELRECT, 0, (&mut rail as *mut RECT) as isize);
            let center = (thumb.left + thumb.right) / 2;
            let left = rail.left + (thumb.right - thumb.left) / 2;
            let right = rail.right - (thumb.right - thumb.left + 1) / 2;
            if right > left {
                SetFocus(slider);
                SetCapture(slider);
                if GetCapture() == slider {
                    let mut drag = DpiDrag { last_x: center, left, right };
                    let fine = w & windows_sys::Win32::System::SystemServices::MK_SHIFT as usize != 0;
                    if !fine && (x - center).abs() > 7 {
                        let previous = SendMessageW(slider, TBM_GETPOS, 0, 0) as i32;
                        position_dpi(slider, drag.value_at(x, previous, false));
                        slide_dpi(GetParent(slider), slider);
                    }
                    drag.last_x = x;
                    DPI_DRAG.set(Some((slider, drag)));
                    return 0;
                }
            }
        }
        if let Some((_, mut drag)) = DPI_DRAG.get().filter(|(owner, _)| *owner == slider) {
            match message {
                WM_MOUSEMOVE | WM_LBUTTONUP if GetCapture() == slider => {
                    let previous = SendMessageW(slider, TBM_GETPOS, 0, 0) as i32;
                    let fine = w & windows_sys::Win32::System::SystemServices::MK_SHIFT as usize != 0;
                    let value = drag.value_at(x, previous, fine);
                    DPI_DRAG.set(Some((slider, drag)));
                    if i32::from(value) != previous {
                        position_dpi(slider, value);
                        slide_dpi(GetParent(slider), slider);
                    }
                    if message == WM_LBUTTONUP {
                        DPI_DRAG.set(None);
                        ReleaseCapture();
                    }
                    return 0;
                }
                WM_CANCELMODE | WM_CAPTURECHANGED | WM_NCDESTROY => {
                    DPI_DRAG.set(None);
                    if message == WM_CANCELMODE && GetCapture() == slider { ReleaseCapture(); }
                }
                _ => {}
            }
        }
        DefSubclassProc(slider, message, w, l)
    }
}

fn position_dpi(slider: HWND, value: u16) {
    unsafe { SendMessageW(slider, TBM_SETPOS, 1, value as isize) };
}

pub fn sync_dpi_editor(window: HWND, id: usize) {
    let field = unsafe { GetDlgItem(window, id as i32) };
    let slider = unsafe { GetDlgItem(window, (DPI_SLIDER + id - DPI_FIELD) as i32) };
    if !slider.is_null() {
        let input = text(field);
        if let Some(value) = devices::parse_dpi(&input)
            .ok()
            .or_else(|| if input.is_empty() { devices::mouse_model().ok().map(|m| m.min) } else { None })
        {
            if unsafe { SendMessageW(slider, TBM_GETPOS, 0, 0) } != value as isize {
                position_dpi(slider, value);
            }
        }
    }
}

pub fn slide_dpi(window: HWND, slider: HWND) {
    let id = unsafe { GetDlgCtrlID(slider) } as usize;
    if (DPI_SLIDER..DPI_SLIDER + DPI_SLOTS).contains(&id) {
        let field = unsafe { GetDlgItem(window, (DPI_FIELD + id - DPI_SLIDER) as i32) };
        let value = unsafe { SendMessageW(slider, TBM_GETPOS, 0, 0) };
        if devices::parse_dpi(&text(field)).ok() != Some(value as u16) {
            set_text(field, &value.to_string());
        }
    }
}

pub fn clear_view() {
    DETECTED_DPI.set(None);
    BUTTON_VIEW.with(|view| view.replace(None));
    DPI_VIEW.with(|view| view.replace(None));
}

#[test]
fn dpi_drag_switches_precision_mid_gesture_and_clamps_both_ends() {
    let mut drag = DpiDrag { last_x: 80, left: 10, right: 330 };
    assert_eq!(drag.value_at(170, 1723, false), 8050);
    assert_eq!(drag.value_at(173, 8050, true), 8053);
    assert_eq!(drag.value_at(172, 8053, true), 8052);
    assert_eq!(drag.value_at(172, 8052, false), 8052);
    assert_eq!(drag.value_at(-100, 8052, false), 100);
    assert_eq!(drag.value_at(-105, 100, true), 100);
    assert_eq!(drag.value_at(550, 100, false), 16000);
    assert_eq!(drag.value_at(560, 16000, true), 16000);
}

#[test]
fn dpi_panel_tracks_onboard_switches_without_writing_or_losing_edits() {
    use super::super::dpi_toast;
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut saved = DpiProfiles::defaults(800, true);
    saved.count = 3;
    INPUT_STATE.with_borrow_mut(|state| state.profiles = Some(saved));
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 1204, 772, null_mut(), null_mut(), null_mut(), null_mut());
        assert!(!root.is_null());
        let open = || {
            super::show(root, super::MOUSE, [0; 3]).unwrap();
            super::layout(root, super::MOUSE);
            GetDlgItem(super::VIEWPORT.get(), super::MOUSE as i32)
        };
        let panel = open();
        let picker = GetDlgItem(panel, DPI_ACTIVE as i32);
        let indicator = GetDlgItem(panel, DPI_INDICATOR as i32);
        let draft = GetDlgItem(panel, (DPI_FIELD + 1) as i32);
        let screen = GetDC(root);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 110, 32);
        let prior = SelectObject(dc, bitmap);
        ReleaseDC(root, screen);
        let highlighted = |index: usize| {
            let label = GetDlgItem(panel, (DPI_NAME + index) as i32);
            SendMessageW(label, WM_PRINTCLIENT, dc as usize, PRF_CLIENT as isize);
            GetPixel(dc, 8, 14) == appearance::NAV_SELECTED_FILL
        };
        assert!(!dpi_toast::observe([800; 2]));
        assert!(highlighted(0) && !highlighted(1));
        set_text(draft, "1723");
        SetFocus(draft);
        assert!(dpi_toast::observe([1800; 2]));
        assert_eq!(GetFocus(), draft);
        assert_eq!(text(draft), "1723");
        assert_eq!(choose(picker, CB_GETCURSEL), Some(1));
        assert!(highlighted(1) && !highlighted(0));
        assert!(text(indicator).contains("Profile 2"));
        assert_eq!(profiles().unwrap().shifted(true).active, 2);
        assert!(!dpi_toast::observe([1800; 2]));
        assert!(dpi_toast::observe([800; 2]));
        assert!(highlighted(0) && !highlighted(1));
        assert!(dpi_toast::observe([9000; 2]));
        assert!(!(0..3).any(highlighted));
        assert!(text(indicator).contains("9000 DPI"));
        assert_eq!(choose(picker, CB_GETCOUNT), Some(3));
        SelectObject(dc, prior);
        DeleteObject(bitmap);
        DeleteDC(dc);
        super::release_view();
        assert!(DPI_VIEW.with_borrow(Option::is_none));
        assert!(dpi_toast::observe([4500; 2]));
        let reopened = open();
        assert_eq!(choose(GetDlgItem(reopened, DPI_ACTIVE as i32), CB_GETCURSEL), Some(2));
        assert!(text(GetDlgItem(reopened, DPI_INDICATOR as i32)).contains("Profile 3"));
        super::release_view();
        dpi_toast::stop_monitor();
        DestroyWindow(root);
    }
}

#[cfg(test)]
#[test]
fn dpi_all_rows_keep_focus_selection_and_text_through_refresh_and_resize() {
    use windows_sys::Win32::{Graphics::Gdi::MapWindowPoints, UI::Controls::EM_GETSEL};
    INPUT_STATE.with_borrow_mut(|state| {
        state.profiles = Some(DpiProfiles::defaults(4500, false));
        state.listening = true;
    });
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 1204, 772, null_mut(), null_mut(), null_mut(), null_mut());
        assert!(!root.is_null());
        for (width, height) in [(1204, 772), (791, 555), (704, 510), (1537, 933)] {
            SetWindowPos(root, null_mut(), 0, 0, width, height, SWP_NOACTIVATE | SWP_NOZORDER);
            super::show(root, super::MOUSE, [0; 3]).unwrap();
            super::layout(root, super::MOUSE);
            let panel = GetDlgItem(super::VIEWPORT.get(), super::MOUSE as i32);
            let count = GetDlgItem(panel, DPI_COUNT as i32);
            for rows in [1, 3, 2, 4, 5] {
                SendMessageW(count, CB_SETCURSEL, rows - 1, 0);
                SendMessageW(panel, WM_COMMAND, DPI_COUNT | ((CBN_SELCHANGE as usize) << 16), count as isize);
                super::select_mouse_tab(root, BUTTONS_TAB);
                super::select_mouse_tab(root, DPI_TAB);
                super::layout(root, super::MOUSE);
                for i in 0..rows {
                    let field = GetDlgItem(panel, (DPI_FIELD + i) as i32);
                    let slider = GetDlgItem(panel, (DPI_SLIDER + i) as i32);
                    let [x, y, w, h] = super::scale::bounds(panel, dpi_box(i));
                    let click = |mut point: POINT| {
                        SetFocus(slider);
                        let target = ChildWindowFromPointEx(panel, point, CWP_SKIPDISABLED | CWP_SKIPINVISIBLE);
                        MapWindowPoints(panel, target, &mut point, 1);
                        let pos = ((point.y << 16) | (point.x & 0xffff)) as LPARAM;
                        SendMessageW(target, WM_LBUTTONDOWN, 1, pos);
                        SendMessageW(target, WM_LBUTTONUP, 0, pos);
                        assert_eq!(GetFocus(), field, "row {i} at {width}x{height}, target {}", GetDlgCtrlID(target));
                        assert_eq!(SendMessageW(field, EM_GETSEL, 0, 0) as usize,
                            text(field).len() << 16, "selection on row {i}");
                    };
                    click(POINT { x: x + 1, y: y + h / 2 });
                    click(POINT { x: x + w / 2, y: y + h / 2 });
                    for digit in b"12" { SendMessageW(field, WM_CHAR, *digit as usize, 1); }
                    assert_eq!(text(field), "12");
                    super::super::dpi_toast::observe([800; 2]);
                    assert!(super::super::dpi_toast::observe([1800; 2]));
                    SetWindowPos(root, null_mut(), 0, 0, 990, 649, SWP_NOACTIVATE | SWP_NOZORDER);
                    super::layout(root, super::MOUSE);
                    assert_eq!(GetFocus(), field);
                    assert_eq!(text(field), "12");
                    for digit in b"34" { SendMessageW(GetFocus(), WM_CHAR, *digit as usize, 1); }
                    assert_eq!(text(field), "1234");
                    assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 1234);
                    SetWindowPos(root, null_mut(), 0, 0, width, height, SWP_NOACTIVATE | SWP_NOZORDER);
                    super::layout(root, super::MOUSE);
                }
            }
            super::release_view();
        }
        super::super::dpi_toast::stop_monitor();
        DestroyWindow(root);
    }
}

#[cfg(test)]
#[test]
fn dpi_panel_click_typing_and_slider_share_one_scale() {
    use windows_sys::Win32::{Foundation::RECT, UI::Controls::{TBM_GETRANGEMAX, TBM_GETRANGEMIN, TBM_GETTHUMBRECT}};
    INPUT_STATE.with(|state| state.borrow_mut().profiles = Some(DpiProfiles::defaults(4500, false)));
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 1204, 772, null_mut(), null_mut(), null_mut(), null_mut());
        assert!(!root.is_null());
        super::show(root, super::MOUSE, [0; 3]).unwrap();
        let panel = GetDlgItem(super::VIEWPORT.get(), super::MOUSE as i32);
        let field = GetDlgItem(panel, DPI_FIELD as i32);
        let slider = GetDlgItem(panel, DPI_SLIDER as i32);
        let thumb = || {
            let mut rect = RECT::default();
            SendMessageW(slider, TBM_GETTHUMBRECT, 0, (&mut rect as *mut RECT) as isize);
            (rect.left + rect.right) / 2
        };
        for (w, h) in [(1204, 772), (704, 510)] {
            SetWindowPos(root, null_mut(), 0, 0, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
            super::layout(root, super::MOUSE);
            let click = |x| {
                SetFocus(slider);
                let [x, y, ..] = super::scale::bounds(panel, [x, 251, 1, 1]);
                let mut point = POINT { x, y };
                let target = ChildWindowFromPointEx(panel, point, CWP_SKIPDISABLED | CWP_SKIPINVISIBLE);
                windows_sys::Win32::Graphics::Gdi::MapWindowPoints(panel, target, &mut point, 1);
                let position = ((point.y << 16) | point.x) as LPARAM;
                SendMessageW(target, WM_LBUTTONDOWN, 1, position);
                SendMessageW(target, WM_LBUTTONUP, 0, position);
                assert_eq!(GetFocus(), field, "window {w}, point {x}, target ID {}", GetDlgCtrlID(target));
            };
            let [fx, fy, _, _] = super::scale::bounds(panel, dpi_box(0));
            let mut edge = POINT { x: fx + 12, y: fy + 4 };
            windows_sys::Win32::Graphics::Gdi::ClientToScreen(panel, &mut edge);
            let point = (edge.x & 0xffff) as isize | ((edge.y as isize) << 16);
            assert_eq!(SendMessageW(field, WM_NCHITTEST, 0, point), HTCLIENT as isize);
            click(216);
            let deliver = |message: &MSG| {
                if IsDialogMessageW(root, message) == 0 {
                    TranslateMessage(message);
                    DispatchMessageW(message);
                }
            };
            let mut ctrl = [0u8; 256];
            ctrl[VK_CONTROL as usize] = 0x80;
            SendMessageW(field, EM_SETSEL, 1, 1);
            assert_ne!(SetKeyboardState(ctrl.as_ptr()), 0);
            deliver(&MSG { hwnd: field, message: WM_KEYDOWN, wParam: VK_A as usize, lParam: 1, ..Default::default() });
            assert_ne!(SetKeyboardState([0u8; 256].as_ptr()), 0);
            let mut pending = MSG::default();
            while PeekMessageW(&mut pending, field, WM_CHAR, WM_CHAR, PM_REMOVE) != 0 {
                deliver(&pending);
            }
            assert_eq!(SendMessageW(field, windows_sys::Win32::UI::Controls::EM_GETSEL, 0, 0) as usize,
                text(field).len() << 16);
            for &digit in b"1723" {
                deliver(&MSG { hwnd: GetFocus(), message: WM_KEYDOWN, wParam: digit as usize, lParam: 1, ..Default::default() });
                let mut ch = MSG::default();
                assert_ne!(PeekMessageW(&mut ch, field, WM_CHAR, WM_CHAR, PM_REMOVE), 0);
                deliver(&ch);
            }
            assert_eq!(text(field), "1723");
            assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 1723);
            assert_eq!(SendMessageW(slider, TBM_GETRANGEMIN, 0, 0), 100);
            assert_eq!(SendMessageW(slider, TBM_GETRANGEMAX, 0, 0), 16000);
            let entered = thumb();
            set_text(field, "100");
            let low = thumb();
            set_text(field, "8050");
            let mid = thumb();
            set_text(field, "16000");
            let high = thumb();
            assert!(low < entered && entered < mid && mid < high);
            assert!((mid * 2 - low - high).abs() <= 2);
            assert!((entered - low - (high - low) * 1623 / 15900).abs() <= 2);
            set_text(field, "1723");
            SendMessageW(slider, WM_KEYDOWN, VK_RIGHT as usize, 0);
            SendMessageW(slider, WM_KEYUP, VK_RIGHT as usize, 0);
            assert_eq!(text(field), "1724");
            let pos = thumb() as isize;
            let shift = windows_sys::Win32::System::SystemServices::MK_SHIFT as usize;
            SendMessageW(slider, WM_LBUTTONDOWN, 1 | shift, pos);
            SendMessageW(slider, WM_MOUSEMOVE, 1 | shift, pos + 3);
            assert_eq!(text(field), "1727");
            SendMessageW(slider, WM_LBUTTONUP, 0, pos + 3);
            assert_eq!(text(field), "1727");
            assert!(DPI_DRAG.get().is_none());
            SendMessageW(slider, WM_LBUTTONDOWN, 1, thumb() as isize);
            for x in [mid, high - 5, low + 5] {
                SendMessageW(slider, WM_MOUSEMOVE, 1, x as isize);
                assert!((thumb() - x).abs() <= 1, "pointer {x}, thumb {}, limits {low}..{high}, rail {:?}",
                    thumb(), DPI_DRAG.get().map(|(_, d)| (d.left, d.right)));
            }
            SendMessageW(slider, WM_LBUTTONUP, 0, (low + 5) as isize);
            assert_eq!(text(field), SendMessageW(slider, TBM_GETPOS, 0, 0).to_string());
            for x in [mid, high, low] {
                SendMessageW(slider, WM_LBUTTONDOWN, 1, x as isize);
                assert!((thumb() - x).abs() <= 1);
                SendMessageW(slider, WM_LBUTTONUP, 0, x as isize);
                assert_eq!(text(field), SendMessageW(slider, TBM_GETPOS, 0, 0).to_string());
            }
            SendMessageW(slider, WM_LBUTTONDOWN, 1 | shift, mid as isize);
            SendMessageW(slider, WM_MOUSEMOVE, 1 | shift, (mid + 2) as isize);
            assert_eq!(text(field), "102");
            SendMessageW(slider, WM_CANCELMODE, 0, 0);
            assert!(DPI_DRAG.get().is_none());
            SetFocus(field);
            assert_eq!(SendMessageW(field, windows_sys::Win32::UI::Controls::EM_GETSEL, 0, 0), 3 << 16);
            SendMessageW(field, WM_CHAR, b'8' as usize, 1);
            assert_eq!(text(field), "8");
            click(162);
            click(269);
        }
        super::release_view();
        DestroyWindow(root);
    }
}

#[test]
fn top_controls_show_the_lighting_draft_and_keep_all_anchors() {
    use super::super::{Controls, CONTROLS};
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 1204, 772, null_mut(), null_mut(), null_mut(), null_mut());
        let controls = Controls::new(root).unwrap();
        let field = controls.colors[2];
        CONTROLS.with(|slot| slot.replace(Some(controls)));
        let window = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_CHILD, 0, 0, 710, 725, root, null_mut(), null_mut(), null_mut());
        let mut page = MousePage::with_map(window, devices::naga_map_fixture(), devices::mouse_model().unwrap());
        page.buttons_tab = true;
        SendMessageW(page.map_view, CB_SETCURSEL, 0, 0);
        let screen = GetDC(root);
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 710, 725);
        ReleaseDC(root, screen);
        let prior = SelectObject(dc, bitmap);
        for open in [false, true] {
            page.assignment_open = open;
            let [x, y, width, height] = page.photo_bounds();
            assert_eq!(page.buttons.map.top.len(), 9);
            for i in 0..page.buttons.map.top.len() {
                let a = page.anchor(i);
                assert!(a.x > x && a.x < x + width && a.y > y && a.y < y + height);
            }
            for (draft, rgb) in [("#0981D4", [9, 129, 212]), ("#FB0A2F", [251, 10, 47]), ("#0981D4", [9, 129, 212])] {
                set_text(field, draft);
                page.paint(dc);
                let expected = appearance::rgb(rgb[0], rgb[1], rgb[2]);
                let cx = page.map_center();
                assert!((cx-22..cx+22).any(|i| (y+height*2/3..y+height*7/8)
                    .any(|j| GetPixel(dc,i,j) == expected)), "missing palm color {draft}, drawer {open}");
            }
        }
        SelectObject(dc, prior);
        DeleteObject(bitmap);
        DeleteDC(dc);
        DestroyWindow(window);
        clear_view();
        super::super::release_controls(root);
        DestroyWindow(root);
    }
}

#[cfg(test)]
#[test]
fn all_side_plate_controls_fit_and_scale_with_the_assignment_drawer() {
    INPUT_STATE.with(|state| state.borrow_mut().profiles = Some(DpiProfiles::defaults(4500, false)));
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 710, 725, null_mut(), null_mut(), null_mut(), null_mut());
        let mut page = MousePage::with_map(root, devices::naga_map_fixture(), devices::mouse_model().unwrap());
        super::scale::capture_children(root);
        page.buttons_tab = true;
        for view in [3, 2, 1, 3] {
            SendMessageW(page.map_view, CB_SETCURSEL, view, 0);
            for open in [false, true, false] {
                page.assignment_open = open;
                page.layout_map();
                let positions = page.map_positions();
                assert_eq!(positions.len(), [0, 2, 7, 12][view]);
                for percent in (50..=100).rev().chain([71, 55, 83, 100]) {
                    super::scale::layout(root, percent, 0, &positions);
                    let [left, top, width, height] = super::scale::bounds(root, page.plate());
                    let mut occupied: Vec<[i32; 4]> = vec![];
                    for &(widget, design) in &positions {
                        let [x, y, w, h] = super::scale::bounds(root, design);
                        let mut actual = windows_sys::Win32::Foundation::RECT::default();
                        GetWindowRect(widget, &mut actual);
                        windows_sys::Win32::Graphics::Gdi::MapWindowPoints(null_mut(), root, &mut actual as *mut _ as *mut POINT, 2);
                        assert_eq!([actual.left, actual.top, actual.right, actual.bottom], [x,y,x+w,y+h]);
                        assert!(x > left && y > top && x+w < left+width && y+h < top+height);
                        for &[a,b,r,d] in &occupied {
                            assert!(x > r || y > d || x+w < a || y+h < b);
                        }
                        occupied.push([x,y,x+w,y+h]);
                    }
                }
            }
        }
        super::scale::forget(root);
        DestroyWindow(root);
        clear_view();
    }
}

#[cfg(test)]
#[test]
fn dpi_editor_shows_only_the_selected_number_of_profiles_without_a_button_map() {
    INPUT_STATE.with(|state| state.borrow_mut().profiles = Some(DpiProfiles::defaults(4500, false)));
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 700, 720, null_mut(), null_mut(), null_mut(), null_mut());
        assert!(!root.is_null());
        let mut page = MousePage::with_map(root, devices::ButtonMap::default(), devices::mouse_model().unwrap());
        assert_eq!(IsWindowEnabled(page.map_view), 0);
        assert_eq!(IsWindowEnabled(GetDlgItem(root, DPI_ONLY as i32)), 0);
        assert_eq!(IsWindowEnabled(GetDlgItem(root, REPLACE_INPUT as i32)), 0);
        assert_eq!(IsWindowEnabled(page.dpi_rows[0][1]), 1);
        page.map_button(0);
        assert!(!page.assignment_open);
        assert!(page.buttons.target.get().is_none());
        for count in [3, 1, 4, 2, 5] {
            SendMessageW(page.count, CB_SETCURSEL, count - 1, 0);
            page.update_dpi_count(4);
            let visible = page.dpi_rows.iter().filter(|row| {
                GetWindowLongW(row[1], GWL_STYLE) as u32 & WS_VISIBLE != 0
            }).count();
            assert_eq!(visible, count);
            let last = page.dpi_rows[count - 1][2];
            let mut row_bounds = Default::default();
            let mut active_bounds = Default::default();
            GetWindowRect(last, &mut row_bounds);
            GetWindowRect(page.active, &mut active_bounds);
            assert_eq!(active_bounds.top - row_bounds.bottom, 39);
            assert_eq!(choose(page.active, CB_GETCOUNT), Some(count));
            let draft = page.draft_profiles().unwrap();
            assert!(draft.active < count);
            assert_eq!(draft.slots[4], Some(16000));
        }
        DestroyWindow(root);
        clear_view();
    }
}

#[test]
fn replacement_mouse_editor_uses_module_dpi_range_and_capacity() {
    use windows_sys::Win32::UI::Controls::{TBM_GETRANGEMAX, TBM_GETRANGEMIN};
    let mut model = devices::mouse_model().unwrap().clone();
    model.count = 3;
    model.min = 200;
    model.max = 6000;
    model.initial = 1;
    model.defaults = [400, 1500, 3000, 0, 0];
    let draft = DpiProfiles::from_model(&model, None, false);
    INPUT_STATE.with_borrow_mut(|state| state.profiles = Some(draft));
    unsafe {
        let root = CreateWindowExW(0, windows_sys::core::w!("STATIC"), null_mut(),
            WS_POPUP, 0, 0, 700, 720, null_mut(), null_mut(), null_mut(), null_mut());
        assert!(!root.is_null());
        let page = MousePage::with_map(root, devices::ButtonMap::default(), &model);
        assert_eq!(choose(page.count, CB_GETCOUNT), Some(3));
        assert_eq!(page.profile_count(), 3);
        assert_eq!(choose(page.active, CB_GETCURSEL), Some(1));
        for (index, [_, field, slider]) in page.dpi_rows.into_iter().enumerate() {
            assert_eq!(SendMessageW(slider, TBM_GETRANGEMIN, 0, 0), 200);
            assert_eq!(SendMessageW(slider, TBM_GETRANGEMAX, 0, 0), 6000);
            assert_eq!(GetWindowLongW(field, GWL_STYLE) as u32 & WS_VISIBLE != 0, index < 3);
            if index < 3 { assert_eq!(text(field), model.defaults[index].to_string()); }
        }
        DestroyWindow(root);
        clear_view();
    }
    INPUT_STATE.with_borrow_mut(|state| state.profiles = None);
}
