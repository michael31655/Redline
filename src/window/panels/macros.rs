use super::{appearance, button, caption, control, edit, label, set_text, text, wide};
use crate::{devices::put_file, profile_path, Result};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap, VecDeque},
    fs, io,
    mem::size_of,
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND},
    Graphics::Gdi::HDC,
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{
        Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK},
        Controls::EM_SETSEL,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};

pub const MACRO_TIMER: usize = 0x4d43;
pub const GAME_CHANGED: u32 = WM_APP + 16;
pub const COMMANDS: std::ops::RangeInclusive<usize> = 430..=440;
const PICK: usize = 430;
const NEW: usize = 431;
const SAVE: usize = 432;
const DELETE: usize = 433;
const ADD_KEY: usize = 434;
const PICK_STEP: usize = 435;
const APPLY_STEP: usize = 436;
const MOVE_UP: usize = 437;
const MOVE_DOWN: usize = 438;
const REMOVE_STEP: usize = 439;
const STEP_KIND: usize = 440;
const FIRST_HOTKEY: i32 = 600;
const FILE: &str = "macro-sequences.txt";

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Hotkey {
    modifiers: u32,
    key: u16,
}

#[derive(Clone)]
enum Step {
    Input(Vec<INPUT>),
    Delay(Duration),
}

#[derive(Clone)]
struct Definition {
    name: String,
    shortcut: String,
    script: String,
    hotkey: Option<Hotkey>,
    steps: Vec<Step>,
    game: String,
}

impl Definition {
    fn parse(name: &str, shortcut: &str, script: &str, game: &str) -> Result<Self> {
        let name = name.trim();
        if name.is_empty() || name.contains(['\t', '\r', '\n']) {
            return Err("Enter a macro name on one line".into());
        }
        let shortcut = shortcut.trim();
        let game = game.trim().to_lowercase();
        if !game.is_empty()
            && (!game.ends_with(".exe") || game.contains(['\\', '/', ':', '\t', '\r', '\n']))
        {
            return Err(
                "Enter the game executable name, such as game.exe, or leave it blank".into(),
            );
        }
        let hotkey = (!shortcut.is_empty())
            .then(|| parse_hotkey(shortcut))
            .transpose()?;
        Ok(Self {
            name: name.into(),
            shortcut: shortcut.into(),
            script: script.into(),
            hotkey,
            steps: sequence(script)?,
            game,
        })
    }
}

struct Pending {
    steps: VecDeque<Step>,
    trigger: Option<u16>,
    foreground: HWND,
    release_deadline: Instant,
    resume: Instant,
}

#[derive(Default)]
struct State {
    definitions: Vec<Definition>,
    registered: HashMap<Hotkey, i32>,
    pending: Option<Pending>,
}

thread_local! {
    static ACTIVE: RefCell<State> = RefCell::new(State::default());
    static GAME_HOOK: Cell<HWINEVENTHOOK> = const { Cell::new(null_mut()) };
    static ROOT: Cell<HWND> = const { Cell::new(null_mut()) };
}

fn foreground_game() -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return String::new();
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let found = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if found == 0 {
            return String::new();
        }
        let name = path[..len as usize]
            .rsplit(|&unit| unit == b'\\' as u16)
            .next()
            .unwrap_or_default();
        String::from_utf16_lossy(name).to_lowercase()
    }
}

unsafe extern "system" fn foreground_event(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    unsafe { PostMessageW(ROOT.get(), GAME_CHANGED, 0, 0) };
}

fn watch_games(window: HWND, needed: bool) {
    if needed && GAME_HOOK.get().is_null() {
        ROOT.set(window);
        GAME_HOOK.set(unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(foreground_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        });
    } else if !needed {
        let hook = GAME_HOOK.replace(null_mut());
        if !hook.is_null() {
            unsafe { UnhookWinEvent(hook) };
        }
        ROOT.set(null_mut());
    }
}

pub fn stop_watching_games(window: HWND) {
    watch_games(window, false);
}

pub fn game_changed(window: HWND) {
    let game = foreground_game();
    ACTIVE.with(|state| {
        let mut state = state.borrow_mut();
        let desired: std::collections::HashSet<_> = state
            .definitions
            .iter()
            .filter(|entry| entry.game.is_empty() || entry.game == game)
            .filter_map(|entry| entry.hotkey)
            .collect();
        state.registered.retain(|hotkey, id| {
            if desired.contains(hotkey) {
                true
            } else {
                unsafe { UnregisterHotKey(window, *id) };
                false
            }
        });
        for hotkey in desired {
            if state.registered.contains_key(&hotkey) {
                continue;
            }
            let id =
                (FIRST_HOTKEY..0xc000).find(|id| !state.registered.values().any(|used| used == id));
            if let Some(id) = id.filter(|id| register(window, *id, hotkey)) {
                state.registered.insert(hotkey, id);
            }
        }
    });
}

fn read_definitions() -> Result<Vec<Definition>> {
    let path = profile_path()?;
    match fs::read_to_string(path.with_file_name(FILE)) {
        Ok(content) => content.lines().map(parse_definition).collect(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let old = match fs::read_to_string(path.with_file_name("macros.txt")) {
                Ok(text) => text,
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
                Err(error) => return Err(error.into()),
            };
            old.lines().enumerate().filter(|(_, action)| !action.is_empty())
                .map(|(index, action)| parse_legacy(index, action)).collect()
        }
        Err(error) => Err(error.into()),
    }
}

fn parse_definition(line: &str) -> Result<Definition> {
    let fields: Vec<_> = line.splitn(4, '\t').collect();
    match fields.as_slice() {
        [name, shortcut, script] => Definition::parse(name, shortcut, &unescape(script)?, ""),
        [name, shortcut, game, script] => {
            Definition::parse(name, shortcut, &unescape(script)?, game)
        }
        _ => Err("Invalid saved macro".into()),
    }
}

fn parse_legacy(index: usize, action: &str) -> Result<Definition> {
    let number = index + 1;
    let script = action
        .strip_prefix("keys:")
        .map_or_else(|| format!("text {action}"), |keys| format!("key {keys}"));
    Definition::parse(&format!("Macro {number}"), &format!("Ctrl+Alt+{number}"), &script, "")
}

pub(crate) fn validate_macros(file: &str, legacy: bool) -> Result<()> {
    for (index, line) in file.lines().enumerate() {
        if !legacy {
            parse_definition(line)?;
        } else if !line.is_empty() {
            parse_legacy(index, line)?;
        }
    }
    Ok(())
}

fn escape(script: &str) -> String {
    script
        .replace('\\', "\\\\")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
}

fn unescape(script: &str) -> Result<String> {
    let mut output = String::new();
    let mut chars = script.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        output.push(match chars.next() {
            Some('\\') => '\\',
            Some('r') => '\r',
            Some('n') => '\n',
            Some('t') => '\t',
            _ => return Err("Invalid macro escape".into()),
        });
    }
    Ok(output)
}

pub fn install_saved_macros(window: HWND) {
    let Ok(definitions) = read_definitions() else {
        return;
    };
    watch_games(
        window,
        definitions
            .iter()
            .any(|entry| entry.hotkey.is_some() && !entry.game.is_empty()),
    );
    ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        active.definitions = definitions;
        active.pending = None;
    });
    unsafe { KillTimer(window, MACRO_TIMER) };
    game_changed(window);
}

fn register(window: HWND, id: i32, hotkey: Hotkey) -> bool {
    unsafe {
        RegisterHotKey(
            window,
            id,
            hotkey.modifiers | MOD_NOREPEAT,
            hotkey.key.into(),
        ) != 0
    }
}

fn persist(window: HWND, definitions: Vec<Definition>) -> Result<()> {
    let mut names = BTreeSet::new();
    let mut chords = std::collections::HashSet::new();
    for entry in &definitions {
        if !names.insert((entry.name.to_ascii_lowercase(), &entry.game)) {
            return Err("Macro names must be unique within each game".into());
        }
        if entry
            .hotkey
            .is_some_and(|hotkey| !chords.insert((hotkey, &entry.game)))
        {
            return Err("A shortcut can trigger one macro per game".into());
        }
    }
    let game = foreground_game();
    let needs_hook = definitions
        .iter()
        .any(|entry| entry.hotkey.is_some() && !entry.game.is_empty());
    ACTIVE.with(|active| -> Result<()> {
        let mut active = active.borrow_mut();
        let mut registrations = HashMap::new();
        let mut added = Vec::new();
        let mut ids =
            (FIRST_HOTKEY..0xc000).filter(|id| !active.registered.values().any(|used| used == id));
        let result = (|| {
            for entry in &definitions {
                let Some(hotkey) = entry.hotkey else { continue };
                if (!entry.game.is_empty() && entry.game != game)
                    || registrations.contains_key(&hotkey)
                {
                    continue;
                }
                let id = match active.registered.get(&hotkey) {
                    Some(&id) => id,
                    None => {
                        let id = ids.next().ok_or("Windows hotkey identifiers exhausted")?;
                        if !register(window, id, hotkey) {
                            return Err(format!(
                                "{} is unavailable. Choose a different shortcut.",
                                entry.shortcut
                            )
                            .into());
                        }
                        added.push(id);
                        id
                    }
                };
                registrations.insert(hotkey, id);
            }
            let file = definitions
                .iter()
                .map(|entry| {
                    format!(
                        "{}\t{}\t{}\t{}",
                        entry.name,
                        entry.shortcut,
                        entry.game,
                        escape(&entry.script)
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            put_file(FILE, &file)
        })();
        if let Err(error) = result {
            for id in added {
                unsafe { UnregisterHotKey(window, id) };
            }
            return Err(error);
        }
        for (hotkey, id) in &active.registered {
            if !registrations.contains_key(hotkey) {
                unsafe { UnregisterHotKey(window, *id) };
            }
        }
        active.registered = registrations;
        active.definitions = definitions;
        Ok(())
    })?;
    watch_games(window, needs_hook);
    Ok(())
}

pub fn queue_macro(window: HWND, id: usize) {
    ACTIVE.with(|state| {
        let mut state = state.borrow_mut();
        let hotkey = state
            .registered
            .iter()
            .find_map(|(&hotkey, &registered)| (registered as usize == id).then_some(hotkey));
        if let Some(hotkey) = hotkey {
            let game = if state
                .definitions
                .iter()
                .any(|entry| entry.hotkey == Some(hotkey) && !entry.game.is_empty())
            {
                foreground_game()
            } else {
                String::new()
            };
            if let Some(entry) = state
                .definitions
                .iter()
                .filter(|entry| entry.hotkey == Some(hotkey))
                .filter(|entry| entry.game.is_empty() || entry.game == game)
                .max_by_key(|entry| !entry.game.is_empty())
            {
                state.pending = Some(pending(&entry.steps, Some(hotkey.key)));
                unsafe { SetTimer(window, MACRO_TIMER, 10, None) };
            }
        }
    });
}

pub fn contains_macro(name: &str) -> bool {
    ACTIVE.with(|state| {
        state
            .borrow()
            .definitions
            .iter()
            .any(|entry| entry.name.eq_ignore_ascii_case(name))
    })
}

pub fn trigger_named(window: HWND, name: &str) -> Result<()> {
    ACTIVE.with(|state| {
        let mut state = state.borrow_mut();
        let matching = || {
            state
                .definitions
                .iter()
                .filter(|entry| entry.name.eq_ignore_ascii_case(name))
        };
        if matching().next().is_none() {
            return Err("This mouse button's macro no longer exists".into());
        }
        let game = if matching().any(|entry| !entry.game.is_empty()) {
            foreground_game()
        } else {
            String::new()
        };
        let Some(entry) = matching()
            .filter(|entry| entry.game.is_empty() || entry.game == game)
            .max_by_key(|entry| !entry.game.is_empty())
        else {
            return Ok(());
        };
        state.pending = Some(pending(&entry.steps, None));
        unsafe { SetTimer(window, MACRO_TIMER, 10, None) };
        Ok(())
    })
}

fn pending(steps: &[Step], trigger: Option<u16>) -> Pending {
    let now = Instant::now();
    Pending {
        steps: steps.iter().cloned().collect(),
        trigger,
        foreground: unsafe { GetForegroundWindow() },
        release_deadline: now + Duration::from_secs(2),
        resume: now,
    }
}

pub fn play_pending(window: HWND) {
    ACTIVE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(pending) = state.pending.as_mut() else {
            unsafe { KillTimer(window, MACRO_TIMER) };
            return;
        };
        if !run_steps(pending) {
            state.pending = None;
            unsafe { KillTimer(window, MACRO_TIMER) };
        }
    });
}

fn run_steps(pending: &mut Pending) -> bool {
    if super::super::background::paused() {
        return false;
    }
    let current = unsafe { GetForegroundWindow() };
    if current.is_null() || current != pending.foreground {
        return false;
    }
    let now = Instant::now();
    if let Some(trigger) = pending.trigger {
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, trigger]
            .iter()
            .any(|&key| unsafe { GetAsyncKeyState(i32::from(key)) } < 0)
        {
            return now < pending.release_deadline;
        }
        pending.trigger = None;
    }
    if now < pending.resume {
        return true;
    }
    while let Some(step) = pending.steps.pop_front() {
        match step {
            Step::Delay(delay) if !delay.is_zero() => {
                pending.resume = Instant::now() + delay;
                return true;
            }
            Step::Delay(_) => {}
            Step::Input(events) => {
                let sent = unsafe {
                    SendInput(
                        events.len() as u32,
                        events.as_ptr(),
                        size_of::<INPUT>() as i32,
                    )
                };
                if sent != events.len() as u32 {
                    return false;
                }
            }
        }
    }
    false
}

fn sequence(script: &str) -> Result<Vec<Step>> {
    let mut steps = Vec::new();
    for (index, line) in script.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let (command, argument) = line
            .trim_start()
            .split_once(' ')
            .unwrap_or((line.trim(), ""));
        let step = match command {
            "key" | "text" => {
                let value = if command == "key" {
                    format!("keys:{}", argument.trim())
                } else {
                    argument.to_owned()
                };
                Step::Input(
                    compile(&value)?.ok_or_else(|| format!("Line {} needs an input", index + 1))?,
                )
            }
            "mouse" => Step::Input(mouse_click(argument.trim())?),
            "wait" => {
                let milliseconds: u64 = argument
                    .trim()
                    .parse()
                    .map_err(|_| format!("Line {} needs a delay in milliseconds", index + 1))?;
                if milliseconds > 600_000 {
                    return Err("A single delay can be at most 600,000 ms".into());
                }
                Step::Delay(Duration::from_millis(milliseconds))
            }
            _ => return Err(format!("Line {}: use key, mouse, text, or wait", index + 1).into()),
        };
        steps.push(step);
    }
    if steps.is_empty() {
        return Err("Add at least one macro step".into());
    }
    Ok(steps)
}

fn mouse_click(button: &str) -> Result<Vec<INPUT>> {
    let (down, up, data) = match button {
        "left" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
        "back" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
        "forward" => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
        _ => return Err("Mouse step must be left, right, middle, back, or forward".into()),
    };
    Ok([down, up]
        .into_iter()
        .map(|flag| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flag,
                    mouseData: data,
                    ..Default::default()
                },
            },
        })
        .collect())
}

fn parse_hotkey(value: &str) -> Result<Hotkey> {
    let parts: Vec<_> = value
        .split('+')
        .map(|key| key.trim().to_ascii_uppercase())
        .collect();
    let (key, modifiers) = parts.split_last().ok_or("Enter a keyboard shortcut")?;
    let mut flags = 0;
    for modifier in modifiers {
        let flag = match modifier.as_str() {
            "CTRL" => MOD_CONTROL,
            "ALT" => MOD_ALT,
            "SHIFT" => MOD_SHIFT,
            "WIN" => MOD_WIN,
            _ => return Err(format!("Unknown shortcut modifier {modifier}").into()),
        };
        if flags & flag != 0 {
            return Err("Repeated shortcut modifier".into());
        }
        flags |= flag;
    }
    Ok(Hotkey {
        modifiers: flags,
        key: virtual_key(key)?,
    })
}

pub struct MacroPage {
    window: HWND,
    list: HWND,
    name: HWND,
    shortcut: HWND,
    game: HWND,
    steps: HWND,
    step_type: HWND,
    value: HWND,
    draft: RefCell<Vec<String>>,
    status: HWND,
}

impl MacroPage {
    pub fn new(window: HWND) -> Self {
        appearance::title(label(window, "MACROS", [30, 25, 625, 48]));
        caption(
            window,
            "Build a sequence and trigger it with one shortcut or a mouse button.",
            [28, 77, 655, 23],
            appearance::LABEL_MUTED,
        );
        caption(
            window,
            "Saved macros",
            [43, 129, 202, 23],
            appearance::LABEL_CARD_HEADING,
        );
        let list = control(
            window,
            "LISTBOX",
            "",
            WS_TABSTOP | LBS_NOTIFY as u32,
            [43, 162, 195, 310],
            PICK,
        );
        caption(
            window,
            "Name",
            [261, 129, 180, 20],
            appearance::LABEL_CARD_MUTED,
        );
        caption(
            window,
            "Keyboard shortcut (optional)",
            [447, 129, 216, 20],
            appearance::LABEL_CARD_MUTED,
        );
        let name = edit(window, "", [266, 158, 167, 24]);
        let shortcut = edit(window, "", [452, 158, 189, 24]);
        caption(
            window,
            "Game executable (blank for all apps)",
            [261, 195, 385, 22],
            appearance::LABEL_CARD_MUTED,
        );
        let game = edit(window, "", [267, 224, 373, 24]);
        caption(
            window,
            "Sequence",
            [261, 264, 225, 23],
            appearance::LABEL_CARD_HEADING,
        );
        let steps = control(
            window,
            "LISTBOX",
            "",
            WS_TABSTOP | LBS_NOTIFY as u32,
            [265, 293, 377, 136],
            PICK_STEP,
        );
        let step_type = control(
            window,
            "COMBOBOX",
            "",
            WS_TABSTOP | CBS_DROPDOWNLIST as u32,
            [261, 448, 129, 159],
            STEP_KIND,
        );
        for kind in ["Keyboard", "Mouse", "Delay (ms)", "Text"] {
            unsafe { SendMessageW(step_type, CB_ADDSTRING, 0, wide(kind).as_ptr() as isize) };
        }
        unsafe { SendMessageW(step_type, CB_SETCURSEL, 0, 0) };
        let value = edit(window, "", [404, 452, 151, 24]);
        button(window, "Add step", [565, 444, 80, 35], ADD_KEY);
        button(window, "Update", [262, 490, 78, 34], APPLY_STEP);
        button(window, "Move up", [347, 490, 91, 34], MOVE_UP);
        button(window, "Move down", [445, 490, 105, 34], MOVE_DOWN);
        button(window, "Remove", [557, 490, 88, 34], REMOVE_STEP);
        button(window, "New macro", [28, 554, 128, 37], NEW);
        button(window, "Delete", [169, 554, 91, 37], DELETE);
        button(window, "Save Settings", [510, 554, 151, 37], SAVE);
        let status = caption(window, "", [28, 610, 640, 34], appearance::LABEL_MUTED);
        let page = Self {
            window,
            list,
            name,
            shortcut,
            game,
            steps,
            step_type,
            value,
            draft: RefCell::new(Vec::new()),
            status,
        };
        page.refresh(None);
        if ACTIVE.with(|state| state.borrow().definitions.is_empty()) {
            set_text(
                page.status,
                "No macros yet. Enter a name and add your first step.",
            );
        }
        page
    }

    fn selection(&self) -> Option<usize> {
        usize::try_from(unsafe { SendMessageW(self.list, LB_GETCURSEL, 0, 0) }).ok()
    }

    fn refresh(&self, selected: Option<usize>) {
        unsafe {
            SendMessageW(self.list, LB_RESETCONTENT, 0, 0);
        }
        ACTIVE.with(|state| {
            for entry in &state.borrow().definitions {
                unsafe {
                    SendMessageW(
                        self.list,
                        LB_ADDSTRING,
                        0,
                        wide(&if entry.game.is_empty() {
                            entry.name.clone()
                        } else {
                            format!("{} · {}", entry.name, entry.game)
                        })
                        .as_ptr() as isize,
                    );
                }
            }
        });
        if let Some(index) = selected {
            unsafe {
                SendMessageW(self.list, LB_SETCURSEL, index, 0);
            }
        }
        self.load_selected();
    }

    fn load_selected(&self) {
        let entry = self
            .selection()
            .and_then(|index| ACTIVE.with(|state| state.borrow().definitions.get(index).cloned()));
        let mut draft = self.draft.borrow_mut();
        draft.clear();
        if let Some(entry) = entry {
            set_text(self.name, &entry.name);
            set_text(self.shortcut, &entry.shortcut);
            set_text(self.game, &entry.game);
            draft.extend(
                entry
                    .script
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .map(str::to_owned),
            );
        } else {
            for field in [self.name, self.shortcut, self.game] {
                set_text(field, "");
            }
        }
        drop(draft);
        self.refresh_steps(None);
    }

    fn step_index(&self) -> Option<usize> {
        usize::try_from(unsafe { SendMessageW(self.steps, LB_GETCURSEL, 0, 0) }).ok()
    }

    fn refresh_steps(&self, selected: Option<usize>) {
        unsafe { SendMessageW(self.steps, LB_RESETCONTENT, 0, 0) };
        for (index, line) in self.draft.borrow().iter().enumerate() {
            let (kind, value) = split_step(line);
            let title = ["Keyboard", "Mouse", "Delay", "Text"][kind];
            let units = if kind == 2 { " ms" } else { "" };
            let display = format!("{:02}     {title}    {value}{units}", index + 1);
            unsafe {
                SendMessageW(
                    self.steps,
                    LB_ADDSTRING,
                    0,
                    wide(&display).as_ptr() as isize,
                )
            };
        }
        if let Some(index) = selected {
            unsafe { SendMessageW(self.steps, LB_SETCURSEL, index, 0) };
        }
        self.load_step();
    }

    fn load_step(&self) {
        let draft = self.draft.borrow();
        let step = self.step_index().and_then(|index| draft.get(index));
        if let Some(line) = step {
            let (kind, value) = split_step(line);
            unsafe { SendMessageW(self.step_type, CB_SETCURSEL, kind, 0) };
            set_text(self.value, value);
        } else {
            set_text(self.value, "");
        }
        self.style_step_value();
    }

    fn style_step_value(&self) {
        let kind = unsafe { SendMessageW(self.step_type, CB_GETCURSEL, 0, 0) };
        let font = if kind == 2 { appearance::data_font() } else { appearance::font() };
        unsafe { SendMessageW(self.value, WM_SETFONT, font, 1) };
    }

    fn entered_step(&self, default: bool) -> Result<String> {
        let kind = usize::try_from(unsafe { SendMessageW(self.step_type, CB_GETCURSEL, 0, 0) })
            .ok()
            .filter(|&index| index < 4)
            .unwrap_or(0);
        let entered = text(self.value);
        let value = if default && entered.is_empty() {
            ["Ctrl+C", "left", "250", "Text"][kind]
        } else {
            &entered
        };
        let step = format!("{} {value}", ["key", "mouse", "wait", "text"][kind]);
        sequence(&step)?;
        Ok(step)
    }

    pub fn save_draft(&self) -> Result<()> {
        if !self.draft.borrow().is_empty() || !text(self.name).is_empty() {
            self.edit(SAVE)?;
        }
        Ok(())
    }

    pub fn handle(&self, id: usize) {
        let result = if id == SAVE {
            use super::super::profile_backup::{save_section, Section};
            self.save_draft().and_then(|()| save_section(Section::Macros)).map(|()| {
                set_text(self.status, "Macro settings and preset saved.");
            })
        } else {
            self.edit(id)
        };
        if let Err(error) = result {
            set_text(self.status, &error.to_string());
        }
    }

    fn edit(&self, id: usize) -> Result<()> {
        let root = unsafe { GetAncestor(self.window, GA_ROOT) };
        match id {
            PICK => self.load_selected(),
            NEW => self.refresh(None),
            SAVE => {
                let selected = self.selection();
                let mut entries = ACTIVE.with(|state| state.borrow().definitions.clone());
                let item = Definition::parse(
                    &text(self.name),
                    &text(self.shortcut),
                    &self.draft.borrow().join("\n"),
                    &text(self.game),
                )?;
                let index = if let Some(index) = selected {
                    entries[index] = item;
                    index
                } else {
                    entries.push(item);
                    entries.len() - 1
                };
                persist(root, entries)?;
                self.refresh(Some(index));
                set_text(self.status, "Macro saved.");
            }
            DELETE => {
                let index = self.selection().ok_or("Select a macro to delete")?;
                let mut entries = ACTIVE.with(|state| state.borrow().definitions.clone());
                entries.remove(index);
                persist(root, entries)?;
                self.refresh(None);
                set_text(self.status, "Macro deleted.");
            }
            PICK_STEP => self.load_step(),
            STEP_KIND => self.style_step_value(),
            ADD_KEY => {
                let step = self.entered_step(true)?;
                let index = {
                    let mut draft = self.draft.borrow_mut();
                    let index = self.step_index().map_or(draft.len(), |index| index + 1);
                    draft.insert(index, step);
                    index
                };
                self.refresh_steps(Some(index));
                unsafe {
                    SetFocus(self.value);
                    SendMessageW(self.value, EM_SETSEL, 0, -1);
                }
            }
            APPLY_STEP | MOVE_UP | MOVE_DOWN | REMOVE_STEP => {
                let index = self.step_index().ok_or("Select a step first")?;
                let mut draft = self.draft.borrow_mut();
                let selected = match id {
                    APPLY_STEP => {
                        draft[index] = self.entered_step(false)?;
                        index
                    }
                    MOVE_UP if index > 0 => {
                        draft.swap(index, index - 1);
                        index - 1
                    }
                    MOVE_DOWN if index + 1 < draft.len() => {
                        draft.swap(index, index + 1);
                        index + 1
                    }
                    REMOVE_STEP => {
                        draft.remove(index);
                        index.min(draft.len().saturating_sub(1))
                    }
                    _ => index,
                };
                let selected = (!draft.is_empty()).then_some(selected);
                drop(draft);
                self.refresh_steps(selected);
            }
            _ => {}
        }
        Ok(())
    }
}

fn split_step(line: &str) -> (usize, &str) {
    let (kind, value) = line.trim_start().split_once(' ').unwrap_or((line, ""));
    (
        match kind {
            "mouse" => 1,
            "wait" => 2,
            "text" => 3,
            _ => 0,
        },
        value,
    )
}

pub fn paint(dc: HDC) {
    appearance::card(dc, [25, 112, 640, 427]);
    appearance::block(dc, [249, 129, 1, 389], appearance::OUTLINE);
    for bounds in [
        [40, 157, 201, 319],
        [261, 153, 178, 34],
        [447, 153, 199, 34],
        [261, 219, 385, 34],
        [261, 289, 385, 144],
        [399, 447, 160, 34],
    ] {
        appearance::rounded(
            dc,
            appearance::rect(bounds),
            appearance::FIELD,
            Some(appearance::OUTLINE),
            10,
        );
    }
}

pub(super) fn compile(value: &str) -> Result<Option<Vec<INPUT>>> {
    if value.is_empty() {
        return Ok(None);
    }
    if value.contains(['\r', '\n']) || value.encode_utf16().count() > 512 {
        return Err("Use no more than 512 characters on one line".into());
    }
    let mut inputs = Vec::new();
    if let Some(sequence) = value.strip_prefix("keys:") {
        for chord in sequence.split(',') {
            let parts: Vec<_> = chord
                .split('+')
                .map(|part| part.trim().to_ascii_uppercase())
                .collect();
            let (key, modifiers) = parts.split_last().ok_or("Enter at least one keystroke")?;
            let key = virtual_key(key)?;
            let mut pressed = Vec::new();
            for modifier in modifiers {
                let vk = match modifier.as_str() {
                    "CTRL" => VK_CONTROL,
                    "ALT" => VK_MENU,
                    "SHIFT" => VK_SHIFT,
                    "WIN" => VK_LWIN,
                    _ => return Err(format!("Unknown modifier {modifier}").into()),
                };
                if pressed.contains(&vk) {
                    return Err("A shortcut cannot repeat the same modifier".into());
                }
                pressed.push(vk);
                inputs.push(event(vk, 0, 0));
            }
            let extended = if matches!(
                key,
                VK_LEFT
                    | VK_RIGHT
                    | VK_UP
                    | VK_DOWN
                    | VK_DELETE
                    | VK_HOME
                    | VK_END
                    | VK_PRIOR
                    | VK_NEXT
            ) {
                KEYEVENTF_EXTENDEDKEY
            } else {
                0
            };
            inputs.push(event(key, 0, extended));
            inputs.push(event(key, 0, extended | KEYEVENTF_KEYUP));
            for modifier in pressed.into_iter().rev() {
                inputs.push(event(modifier, 0, KEYEVENTF_KEYUP));
            }
        }
    } else {
        for unit in value.encode_utf16() {
            inputs.push(event(0, unit, KEYEVENTF_UNICODE));
            inputs.push(event(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
    Ok(Some(inputs))
}

fn virtual_key(key: &str) -> Result<u16> {
    match key.as_bytes() {
        [letter] if letter.is_ascii_uppercase() || letter.is_ascii_digit() => {
            return Ok(u16::from(*letter))
        }
        [b'F', ..] => {
            if let Ok(index) = key[1..].parse::<u16>() {
                if (1..=12).contains(&index) {
                    return Ok(VK_F1 + index - 1);
                }
            }
        }
        _ => {}
    }
    Ok(match key {
        "ENTER" => VK_RETURN,
        "TAB" => VK_TAB,
        "ESC" => VK_ESCAPE,
        "SPACE" => VK_SPACE,
        "BACKSPACE" => VK_BACK,
        "DELETE" => VK_DELETE,
        "HOME" => VK_HOME,
        "END" => VK_END,
        "PAGEUP" => VK_PRIOR,
        "PAGEDOWN" => VK_NEXT,
        "LEFT" => VK_LEFT,
        "RIGHT" => VK_RIGHT,
        "UP" => VK_UP,
        "DOWN" => VK_DOWN,
        _ => return Err(format!("Unknown key {key}").into()),
    })
}

fn event(key: u16, scan: u16, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{escape, parse_hotkey, sequence, unescape, Step};
    use std::time::Duration;

    #[test]
    fn macro_keeps_keyboard_mouse_and_delay_steps_in_order() {
        let steps = sequence("key Ctrl+C\nwait 250\nmouse left\nwait 35\nkey Ctrl+V").unwrap();
        assert_eq!(steps.len(), 5);
        assert!(matches!(&steps[0], Step::Input(input) if input.len() == 4));
        assert!(matches!(steps[1], Step::Delay(delay) if delay == Duration::from_millis(250)));
        assert!(matches!(&steps[2], Step::Input(input) if input.len() == 2));
        assert!(matches!(steps[3], Step::Delay(delay) if delay == Duration::from_millis(35)));
        assert!(matches!(&steps[4], Step::Input(input) if input.len() == 4));
    }

    #[test]
    fn macro_file_escaping_preserves_multiline_input() {
        let script = "text C:\\Projects\r\nwait 100\nkey Ctrl+V";
        assert_eq!(unescape(&escape(script)).unwrap(), script);
        assert!(parse_hotkey("Ctrl+Alt+F12").is_ok());
        assert!(parse_hotkey("Ctrl+Ctrl+C").is_err());
    }
}
