use super::{appearance, button, caption, control, edit, label, set_text, text, wide};
use crate::{devices::put_file, profile_path, Result};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    io,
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

#[path = "recording.rs"]
mod recording;

pub const MACRO_TIMER: usize = 0x4d43;
pub const GAME_CHANGED: u32 = WM_APP + 16;
pub const RECORDING_DONE: u32 = WM_APP + 17;
pub const RECORDING_TIMER: usize = recording::TIMER;
pub const STOP_SHORTCUT: usize = 597;
pub const COMMANDS: std::ops::RangeInclusive<usize> = 430..=442;
pub(super) const PICK: usize = 430;
const NEW: usize = 431;
pub(crate) const SAVE: usize = 432;
pub(crate) const DELETE: usize = 433;
const ADD_KEY: usize = 434;
pub(super) const PICK_STEP: usize = 435;
const APPLY_STEP: usize = 436;
const MOVE_UP: usize = 437;
const MOVE_DOWN: usize = 438;
pub(crate) const REMOVE_STEP: usize = 439;
pub(super) const STEP_KIND: usize = 440;
const RECORD: usize = 441;
const STOP: usize = 442;
const FIRST_HOTKEY: i32 = 600;
const REPEAT: usize = 443;

pub(super) fn draft_edit(id: usize, code: usize) -> bool {
    (id == 0 && code == EN_CHANGE as usize) || (id == REPEAT && code == BN_CLICKED as usize)
}

pub(super) fn changes_sequence(id: usize) -> bool {
    matches!(id, PICK | NEW | DELETE | ADD_KEY | APPLY_STEP | MOVE_UP | MOVE_DOWN | REMOVE_STEP | RECORD)
}
const STOP_HOTKEY: Hotkey = Hotkey { modifiers: MOD_CONTROL | MOD_SHIFT, key: VK_F12 };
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
    steps: Rc<[Step]>,
    game: String,
    repeat: bool,
}

impl Definition {
    fn parse(name: &str, shortcut: &str, script: &str, game: &str) -> Result<Self> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(|c| c.is_control()
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
            || shortcut.contains('\0') || script.contains('\0')
        {
            return Err("Use a single-line macro name and valid text.".into());
        }
        let shortcut = shortcut.trim();
        let game = if game.trim().is_empty() {
            String::new()
        } else {
            super::super::game_profiles::executable(game)?
        };
        let hotkey = (!shortcut.is_empty())
            .then(|| parse_hotkey(shortcut))
            .transpose()?;
        if hotkey == Some(STOP_HOTKEY) {
            return Err("Ctrl+Shift+F12 is reserved for stopping macros".into());
        }
        Ok(Self {
            name: name.into(),
            shortcut: shortcut.into(),
            script: script.into(),
            hotkey,
            steps: sequence(script)?.into(),
            game,
            repeat: false,
        })
    }
}

struct Pending {
    steps: Rc<[Step]>,
    cursor: usize,
    trigger: Option<u16>,
    foreground: HWND,
    release_deadline: Instant,
    resume: Instant,
    held: Vec<(u32, u32, INPUT)>,
    repeat: Option<Hold>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        if !self.release_held() && self.repeat.is_none() {
            self.release_held();
        }
    }
}

impl Pending {
    fn release_held(&mut self) -> bool {
        release_tracked(&mut self.held, release_event)
    }
}

fn release_event(release: INPUT) -> bool {
    unsafe { SendInput(1, &release, size_of::<INPUT>() as i32) == 1 }
}

fn release_tracked(held: &mut Vec<(u32, u32, INPUT)>, mut release: impl FnMut(INPUT) -> bool) -> bool {
    held.reverse();
    held.retain(|&(_, _, event)| !release(event));
    held.reverse();
    held.is_empty()
}

fn target_ready(target: HWND, foreground: impl Fn() -> HWND, allowed: impl FnOnce() -> bool) -> bool {
    !target.is_null() && target == foreground() && allowed() && target == foreground()
}

fn send_inputs(target: HWND, events: &[INPUT]) -> usize {
    if !target_ready(target, || unsafe { GetForegroundWindow() }, crate::admin::allow_input) {
        return 0;
    }
    unsafe { SendInput(events.len() as u32, events.as_ptr(), size_of::<INPUT>() as i32) as usize }
}

pub(super) fn send_shortcut(events: &[INPUT]) -> Result<()> {
    let target = unsafe { GetForegroundWindow() };
    let sent = send_inputs(target, events);
    if sent == events.len() {
        return Ok(());
    }
    let mut held = Vec::new();
    for &event in events.iter().take(sent) {
        track_input(&mut held, event);
    }
    for _ in 0..2 {
        if release_tracked(&mut held, release_event) {
            break;
        }
    }
    Err("Windows did not send the full shortcut".into())
}

fn send_batch(
    held: &mut Vec<(u32, u32, INPUT)>,
    events: &[INPUT],
    send: impl FnOnce(&[INPUT]) -> usize,
) -> bool {
    let sent = send(events);
    for &event in events.iter().take(sent) {
        track_input(held, event);
    }
    sent == events.len()
}

#[derive(Clone, Copy)]
enum Hold {
    Key(u16),
    Mouse(u32),
}

impl Hold {
    fn is_down(self) -> bool {
        match self {
            Self::Key(key) => unsafe { GetAsyncKeyState(i32::from(key)) < 0 },
            Self::Mouse(code) => super::naga::button_is_down(code),
        }
    }
}

fn track_input(held: &mut Vec<(u32, u32, INPUT)>, input: INPUT) {
    let (id, down, release) = unsafe {
        match input.r#type {
            INPUT_KEYBOARD => {
                let key = input.Anonymous.ki;
                let id = if key.dwFlags & KEYEVENTF_UNICODE != 0 { 0x10000 + u32::from(key.wScan) } else { u32::from(key.wVk) };
                (id, key.dwFlags & KEYEVENTF_KEYUP == 0, event(key.wVk, key.wScan, key.dwFlags | KEYEVENTF_KEYUP))
            }
            INPUT_MOUSE => {
                let mouse = input.Anonymous.mi;
                let Some(&(down, up, data)) = MOUSE_BUTTONS.iter().find(|&&(down, up, data)|
                    (mouse.dwFlags == down || mouse.dwFlags == up) && mouse.mouseData == data
                ) else { return };
                (up | data << 16, mouse.dwFlags == down, mouse_event(up, data))
            }
            _ => return,
        }
    };
    if down {
        if !held.iter().any(|&(kind, key, _)| kind == input.r#type && key == id) {
            held.push((input.r#type, id, release));
        }
    } else {
        held.retain(|&(kind, key, _)| kind != input.r#type || key != id);
    }
}

#[derive(Default)]
struct State {
    definitions: Vec<Definition>,
    registered: HashMap<Hotkey, i32>,
    editing_dpi: bool,
    registration_pending: bool,
    pending: Option<Pending>,
}

thread_local! {
    static ACTIVE: RefCell<State> = RefCell::new(State::default());
    static GAME_HOOK: Cell<HWINEVENTHOOK> = const { Cell::new(null_mut()) };
    static ROOT: Cell<HWND> = const { Cell::new(null_mut()) };
    static STOP_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

fn foreground_game() -> String {
    game_for(unsafe { GetForegroundWindow() })
}

fn game_for(target: HWND) -> String {
    unsafe {
        let mut pid = 0;
        if target.is_null() || GetWindowThreadProcessId(target, &mut pid) == 0 {
            return String::new();
        }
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
    recording::cancel();
    stop_playback(window);
    if STOP_REGISTERED.replace(false) {
        unsafe { UnregisterHotKey(window, STOP_SHORTCUT as i32); }
    }
}

pub fn recording_done() -> Option<(HWND, Vec<String>)> {
    recording::finish()
}

pub fn recording_active() -> bool {
    recording::active()
}

pub fn stop_playback(window: HWND) {
    ACTIVE.with(|state| { state.borrow_mut().pending = None; });
    unsafe { KillTimer(window, MACRO_TIMER) };
}

fn available_ids(registered: &HashMap<Hotkey, i32>) -> impl Iterator<Item = i32> {
    let used: HashSet<_> = registered.values().copied().collect();
    (FIRST_HOTKEY..0xc000).filter(move |id| !used.contains(id))
}

fn dpi_edit_key(hotkey: Hotkey) -> bool {
    let key = hotkey.key;
    let navigation = matches!(key, VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_BACK | VK_DELETE);
    match hotkey.modifiers {
        0 => navigation || (VK_0..=VK_9).contains(&key)
            || (VK_NUMPAD0..=VK_NUMPAD9).contains(&key) || key == VK_TAB,
        MOD_CONTROL => navigation || matches!(key, VK_A | VK_C | VK_V | VK_X | VK_Z | VK_INSERT),
        MOD_SHIFT => navigation || matches!(key, VK_TAB | VK_INSERT)
            || (VK_0..=VK_9).contains(&key),
        mods => mods == (MOD_CONTROL | MOD_SHIFT) && navigation,
    }
}

impl State {
    fn desired(&self, game: &str) -> HashSet<Hotkey> {
        self.definitions.iter()
            .filter(|entry| entry.game.is_empty() || entry.game == game)
            .filter_map(|entry| entry.hotkey)
            .filter(|key| !self.editing_dpi || !dpi_edit_key(*key))
            .collect()
    }

    fn reconcile(&mut self, game: &str, mut add: impl FnMut(i32, Hotkey) -> bool, mut remove: impl FnMut(i32)) {
        let desired = self.desired(game);
        self.registered.retain(|hotkey, id| {
            if desired.contains(hotkey) { return true; }
            remove(*id);
            false
        });
        let mut ids = available_ids(&self.registered);
        self.registration_pending = false;
        for hotkey in desired {
            if self.registered.contains_key(&hotkey) { continue; }
            if let Some(id) = ids.next().filter(|id| add(*id, hotkey)) {
                self.registered.insert(hotkey, id);
            } else {
                self.registration_pending = true;
            }
        }
    }
}

pub(super) fn dpi_focus(window: HWND, focused: bool) {
    let changed = ACTIVE.with_borrow_mut(|state| {
        if state.editing_dpi == focused { return false; }
        state.editing_dpi = focused;
        state.definitions.iter().any(|d| d.hotkey.is_some_and(dpi_edit_key))
    });
    if changed {
        sync_registrations(window, &foreground_game());
    }
}

pub fn game_changed(window: HWND) {
    let game = foreground_game();
    super::super::game_profiles::changed(window, &game);
    sync_registrations(window, &game);
}

fn sync_registrations(window: HWND, game: &str) {
    let failed = ACTIVE.with_borrow_mut(|state| {
        let pending = state.registration_pending;
        state.reconcile(game, |id, key| register(window, id, key),
            |id| unsafe { UnregisterHotKey(window, id); });
        state.registration_pending && !pending
    });
    if failed {
        crate::settings::log("macro", "A keyboard shortcut is unavailable. Retrying when Redline regains focus.");
    }
}

pub(crate) fn retry_shortcuts(window: HWND) {
    if ACTIVE.with_borrow(|state| state.registration_pending) {
        sync_registrations(window, &foreground_game());
    }
}

fn read_definitions() -> Result<Vec<Definition>> {
    let path = profile_path()?;
    match crate::settings::read_setting(path.with_file_name(FILE)) {
        Ok(content) => {
            let mut triggers = Triggers::default();
            content.lines().map(|line| {
                let entry = parse_definition(line)?;
                triggers.check(&entry)?;
                Ok(entry)
            }).collect()
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let old = match crate::settings::read_setting(path.with_file_name("macros.txt")) {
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
    let fields: Vec<_> = line.splitn(6, '\t').collect();
    match fields.as_slice() {
        [name, shortcut, script] => Definition::parse(name, shortcut, &unescape(script)?, ""),
        [name, shortcut, game, script] => {
            Definition::parse(name, shortcut, &unescape(script)?, game)
        }
        [name, shortcut, game, script, "repeat"] => {
            let mut definition = Definition::parse(name, shortcut, &unescape(script)?, game)?;
            configure_repeat(&mut definition, true)?;
            Ok(definition)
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

#[derive(Default)]
struct Triggers {
    names: HashSet<(String, String)>,
    chords: HashSet<(Hotkey, String)>,
}

impl Triggers {
    fn check(&mut self, entry: &Definition) -> Result<()> {
        if !self.names.insert((entry.name.to_ascii_lowercase(), entry.game.clone())) {
            return Err("Macro names must be unique within each game".into());
        }
        if entry.hotkey.is_some_and(|hotkey| !self.chords.insert((hotkey, entry.game.clone()))) {
            return Err("A shortcut can trigger one macro per game".into());
        }
        Ok(())
    }
}

pub(crate) fn validate_macros(file: &str, legacy: bool) -> Result<()> {
    let mut triggers = Triggers::default();
    for (index, line) in file.lines().enumerate() {
        if !legacy {
            triggers.check(&parse_definition(line)?)?;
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
        super::super::game_profiles::enabled() || definitions
            .iter()
            .any(|entry| entry.hotkey.is_some() && !entry.game.is_empty()),
    );
    ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        active.definitions = definitions;
        active.pending = None;
    });
    unsafe { KillTimer(window, MACRO_TIMER) };
    update_stop_shortcut(window);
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

fn update_stop_shortcut(window: HWND) {
    let needed = ACTIVE.with(|active| !active.borrow().definitions.is_empty());
    if needed && !STOP_REGISTERED.get() {
        STOP_REGISTERED.set(register(window, STOP_SHORTCUT as i32, STOP_HOTKEY));
    } else if !needed && STOP_REGISTERED.replace(false) {
        unsafe { UnregisterHotKey(window, STOP_SHORTCUT as i32); }
    }
}

fn persist(window: HWND, definitions: Vec<Definition>) -> Result<()> {
    let mut triggers = Triggers::default();
    for entry in &definitions {
        triggers.check(entry)?;
    }
    let game = foreground_game();
    let needs_hook = super::super::game_profiles::enabled() || definitions
        .iter()
        .any(|entry| entry.hotkey.is_some() && !entry.game.is_empty());
    ACTIVE.with(|active| -> Result<()> {
        let mut active = active.borrow_mut();
        let mut registrations = HashMap::new();
        let mut added = Vec::new();
        let mut ids = available_ids(&active.registered);
        let result = (|| {
            for entry in &definitions {
                let Some(hotkey) = entry.hotkey else { continue };
                if (!entry.game.is_empty() && entry.game != game)
                    || (active.editing_dpi && dpi_edit_key(hotkey))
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
                        "{}\t{}\t{}\t{}{}",
                        entry.name,
                        entry.shortcut,
                        entry.game,
                        escape(&entry.script),
                        if entry.repeat { "\trepeat" } else { "" },
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");
            if file.len() > crate::settings::MAX_PROFILE_BYTES {
                return Err("Macros exceed the profile size limit.".into());
            }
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
        active.registration_pending = false;
        active.registered = registrations;
        active.definitions = definitions;
        Ok(())
    })?;
    stop_playback(window);
    watch_games(window, needs_hook);
    update_stop_shortcut(window);
    Ok(())
}

fn matches_chord(hotkey: Hotkey, chord: isize) -> bool {
    let modifiers = (chord as u32 & 0xffff) & !MOD_NOREPEAT;
    hotkey.key == (chord >> 16) as u16 && hotkey.modifiers == modifiers
}

pub fn queue_macro(window: HWND, id: usize, chord: isize) {
    if recording::active() { return; }
    ACTIVE.with(|state| {
        let mut state = state.borrow_mut();
        let hotkey = state
            .registered
            .iter()
            .find_map(|(&hotkey, &registered)| (registered as usize == id).then_some(hotkey));
        if let Some(hotkey) = hotkey {
            if !matches_chord(hotkey, chord) || (state.editing_dpi && dpi_edit_key(hotkey)) {
                return;
            }
            let target = unsafe { GetForegroundWindow() };
            let game = if state
                .definitions
                .iter()
                .any(|entry| entry.hotkey == Some(hotkey) && !entry.game.is_empty())
            {
                game_for(target)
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
                let hold = entry.repeat.then_some(Hold::Key(hotkey.key));
                let next = pending(&entry.steps, Some(hotkey.key), hold, target);
                if let Err(error) = schedule(window, &mut state.pending, next) {
                    crate::settings::log("macro", &error.to_string());
                }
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

pub fn trigger_named(window: HWND, name: &str, held_button: Option<u32>) -> Result<()> {
    if recording::active() { return Ok(()); }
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
        let target = unsafe { GetForegroundWindow() };
        let game = if matching().any(|entry| !entry.game.is_empty()) {
            game_for(target)
        } else {
            String::new()
        };
        let Some(entry) = matching()
            .filter(|entry| entry.game.is_empty() || entry.game == game)
            .max_by_key(|entry| !entry.game.is_empty())
        else {
            return Ok(());
        };
        if entry.repeat != held_button.is_some() {
            return Ok(());
        }
        let next = pending(&entry.steps, None, held_button.map(Hold::Mouse), target);
        schedule(window, &mut state.pending, next)
    })
}

fn schedule(window: HWND, slot: &mut Option<Pending>, next: Pending) -> Result<()> {
    let armed = !next.foreground.is_null() && next.foreground == unsafe { GetForegroundWindow() }
        && unsafe { SetTimer(window, MACRO_TIMER, 10, None) } != 0;
    if !armed {
        unsafe { KillTimer(window, MACRO_TIMER) };
    }
    replace_pending(slot, next, armed)
}

fn replace_pending(slot: &mut Option<Pending>, next: Pending, armed: bool) -> Result<()> {
    *slot = armed.then_some(next);
    if !armed {
        return Err("Macro cancelled. Focus changed or playback could not start.".into());
    }
    Ok(())
}

fn pending(steps: &Rc<[Step]>, trigger: Option<u16>, hold: Option<Hold>, foreground: HWND) -> Pending {
    let now = Instant::now();
    Pending {
        steps: Rc::clone(steps),
        cursor: 0,
        trigger: if hold.is_some() { None } else { trigger },
        foreground,
        release_deadline: now + Duration::from_secs(2),
        resume: now,
        held: Vec::new(),
        repeat: hold,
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
    if pending.repeat.as_ref().is_some_and(|hold| !hold.is_down()) {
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
    for _ in 0..32 {
        let Some(step) = pending.steps.get(pending.cursor) else { break };
        pending.cursor += 1;
        match step {
            Step::Delay(delay) if !delay.is_zero() => {
                pending.resume = Instant::now() + *delay;
                return true;
            }
            Step::Delay(_) => {}
            Step::Input(events) => {
                let target = pending.foreground;
                if pending.repeat.is_some_and(|hold| !hold.is_down())
                    || !send_batch(&mut pending.held, events, |batch| send_inputs(target, batch))
                {
                    return false;
                }
            }
        }
    }
    if pending.cursor < pending.steps.len() { return true; }
    if pending.repeat.is_some() {
        if !pending.release_held() { return false; }
        pending.cursor = 0;
        pending.resume = Instant::now() + Duration::from_millis(25);
        return true;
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
                let value = if command == "key" { argument.trim() } else { argument };
                if value.is_empty() {
                    return Err(format!("Line {} needs an input", index + 1).into());
                }
                Step::Input(if command == "key" {
                    compile_shortcut(value)?
                } else {
                    compile_text(value)?
                })
            }
            "mouse" => Step::Input(mouse_click(argument.trim())?),
            "key-down" | "key-up" => {
                let key = virtual_key(&argument.trim().to_ascii_uppercase())?;
                let edge = if command == "key-up" { KEYEVENTF_KEYUP } else { 0 };
                Step::Input(vec![event(key, 0, extended_key(key) | edge)])
            }
            "mouse-down" | "mouse-up" => {
                let (down, up, data) = mouse_button(argument.trim())?;
                Step::Input(vec![mouse_event(if command == "mouse-up" { up } else { down }, data)])
            }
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

const MOUSE_BUTTONS: [(u32, u32, u32); 5] = [
    (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
    (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
    (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
    (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
    (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
];

fn mouse_button(button: &str) -> Result<(u32, u32, u32)> {
    Ok(match button {
        "left" => MOUSE_BUTTONS[0],
        "right" => MOUSE_BUTTONS[1],
        "middle" => MOUSE_BUTTONS[2],
        "back" => MOUSE_BUTTONS[3],
        "forward" => MOUSE_BUTTONS[4],
        _ => return Err("Mouse step must be left, right, middle, back, or forward".into()),
    })
}

fn mouse_click(button: &str) -> Result<Vec<INPUT>> {
    let (down, up, data) = mouse_button(button)?;
    Ok(vec![mouse_event(down, data), mouse_event(up, data)])
}

fn mouse_event(flag: u32, data: u32) -> INPUT {
    INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flag,
                    mouseData: data,
                    ..Default::default()
                },
            },
    }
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
    repeat: HWND,
    steps: HWND,
    step_type: HWND,
    value: HWND,
    draft: RefCell<Vec<String>>,
    status: HWND,
}

impl MacroPage {
    pub fn new(window: HWND) -> Self {
        appearance::title(label(window, "MACROS", [super::HEADER_X, super::HEADER_Y, 625, 48]));
        caption(
            window,
            "Build a sequence and trigger it with one shortcut or a mouse button.",
            [super::HEADER_X, super::CAPTION_Y, 655, 21],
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
            "Game .exe (optional)",
            [261, 195, 224, 22],
            appearance::LABEL_CARD_MUTED,
        );
        let game = edit(window, "", [267, 224, 204, 24]);
        let repeat = control(window, "BUTTON", "Hold to repeat",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32, [487, 219, 160, 34], REPEAT);
        caption(
            window,
            "Sequence",
            [261, 264, 120, 23],
            appearance::LABEL_CARD_HEADING,
        );
        button(window, "Record", [445, 257, 89, 30], RECORD);
        button(window, "Stop", [542, 257, 103, 30], STOP);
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
        for kind in STEP_LABELS {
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
        let status = caption(window, "", [28, 610, 640, 34], appearance::LABEL_MUTED);
        let page = Self {
            window,
            list,
            name,
            shortcut,
            game,
            repeat,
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
        unsafe { SendMessageW(self.repeat, BM_SETCHECK, usize::from(entry.as_ref().is_some_and(|entry| entry.repeat)), 0); }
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
            let title = STEP_LABELS[kind];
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
            .filter(|&index| index < STEP_COMMANDS.len())
            .unwrap_or(0);
        let entered = text(self.value);
        let value = if default && entered.is_empty() {
            ["Ctrl+C", "left", "250", "Text", "A", "A", "left", "left"][kind]
        } else {
            &entered
        };
        let step = format!("{} {value}", STEP_COMMANDS[kind]);
        sequence(&step)?;
        Ok(step)
    }

    pub fn save_draft(&self) -> Result<()> {
        if !self.draft.borrow().is_empty() || !text(self.name).is_empty() {
            self.edit(SAVE)?;
        }
        Ok(())
    }

    pub fn handle(&self, id: usize) -> Result<()> {
        let result = if id == SAVE {
            use super::super::profile_backup::{save_section, Section};
            self.save_draft().and_then(|()| save_section(Section::Macros)).map(|()| {
                set_text(self.status, "Macro settings saved.");
            })
        } else {
            self.edit(id)
        };
        result.inspect_err(|error| set_text(self.status, &error.to_string()))
    }

    fn edit(&self, id: usize) -> Result<()> {
        let root = unsafe { GetAncestor(self.window, GA_ROOT) };
        match id {
            RECORD => {
                recording::start(root, self.window)?;
                stop_playback(root);
                set_text(self.status, "Recording other windows. Press Esc or Stop when finished.");
            }
            STOP => {
                if let Some((_, steps)) = recording::finish() {
                    self.append_recording(steps);
                } else {
                    stop_playback(root);
                    set_text(self.status, "Playback stopped.");
                }
            }
            PICK => self.load_selected(),
            NEW => self.refresh(None),
            SAVE => {
                let selected = self.selection();
                let mut entries = ACTIVE.with(|state| state.borrow().definitions.clone());
                let mut item = Definition::parse(
                    &text(self.name),
                    &text(self.shortcut),
                    &self.draft.borrow().join("\n"),
                    &text(self.game),
                )?;
                configure_repeat(&mut item, unsafe { SendMessageW(self.repeat, BM_GETCHECK, 0, 0) } == 1)?;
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
                use super::super::profile_backup::{save_section, Section};
                save_section(Section::Macros).map_err(|error| {
                    format!("Macro deleted, but the saved preset could not be updated. {error}")
                })?;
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

    pub(super) fn append_recording(&self, steps: Vec<String>) {
        if steps.is_empty() {
            set_text(self.status, "Recording stopped. No input was captured.");
            return;
        }
        let mut draft = self.draft.borrow_mut();
        let first = draft.len();
        draft.extend(steps);
        drop(draft);
        self.refresh_steps(Some(first));
        set_text(self.status, "Recording added. Save and apply to make it active.");
    }
}

fn configure_repeat(entry: &mut Definition, repeat: bool) -> Result<()> {
    if repeat && entry.hotkey.is_some_and(|key| key.modifiers != 0) {
        return Err("Hold to repeat needs a single key or a mouse button.".into());
    }
    entry.repeat = repeat;
    Ok(())
}

const STEP_COMMANDS: [&str; 8] = ["key", "mouse", "wait", "text", "key-down", "key-up", "mouse-down", "mouse-up"];
const STEP_LABELS: [&str; 8] = ["Keyboard", "Mouse", "Delay (ms)", "Text", "Key down", "Key up", "Button down", "Button up"];

fn split_step(line: &str) -> (usize, &str) {
    let (kind, value) = line.trim_start().split_once(' ').unwrap_or((line, ""));
    (STEP_COMMANDS.iter().position(|&command| command == kind).unwrap_or(0), value)
}

pub fn paint(dc: HDC) {
    appearance::card(dc, [25, 112, 640, 427]);
    appearance::block(dc, [249, 129, 1, 389], appearance::OUTLINE);
    for bounds in [
        [40, 157, 201, 319],
        [261, 153, 178, 34],
        [447, 153, 199, 34],
        [261, 219, 216, 34],
        [261, 289, 385, 144],
        [399, 447, 160, 34],
    ] {
        appearance::beveled(dc, bounds, appearance::FIELD, appearance::OUTLINE, 5);
    }
}

fn validate_input(value: &str) -> Result<()> {
    if value.is_empty() || value.contains(['\r', '\n']) || value.encode_utf16().count() > 512 {
        return Err("Enter 1 to 512 characters on one line".into());
    }
    Ok(())
}

fn compile_text(value: &str) -> Result<Vec<INPUT>> {
    validate_input(value)?;
    let mut inputs = Vec::with_capacity(value.len() * 2);
    for unit in value.encode_utf16() {
        inputs.push(event(0, unit, KEYEVENTF_UNICODE));
        inputs.push(event(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
    }
    Ok(inputs)
}

pub(super) fn compile_shortcut(sequence: &str) -> Result<Vec<INPUT>> {
    validate_input(sequence)?;
    let mut inputs = Vec::new();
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
        let extended = extended_key(key);
        inputs.push(event(key, 0, extended));
        inputs.push(event(key, 0, extended | KEYEVENTF_KEYUP));
        for modifier in pressed.into_iter().rev() {
            inputs.push(event(modifier, 0, KEYEVENTF_KEYUP));
        }
    }
    Ok(inputs)
}

fn virtual_key(key: &str) -> Result<u16> {
    if let Some(hex) = key.strip_prefix("VK:") {
        let value = u16::from_str_radix(hex, 16)?;
        if (1..=254).contains(&value) { return Ok(value); }
        return Err("Invalid virtual key".into());
    }
    match key.as_bytes() {
        [letter] if letter.is_ascii_uppercase() || letter.is_ascii_digit() => {
            return Ok(u16::from(*letter))
        }
        [b'F', ..] => {
            if let Ok(index) = key[1..].parse::<u16>() {
                if (1..=24).contains(&index) {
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

fn extended_key(key: u16) -> u32 {
    if matches!(key, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_INSERT | VK_DELETE | VK_HOME |
        VK_END | VK_PRIOR | VK_NEXT | VK_RCONTROL | VK_RMENU | VK_DIVIDE | VK_LWIN | VK_RWIN) {
        KEYEVENTF_EXTENDEDKEY
    } else {
        0
    }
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
    use super::*;
    use std::time::Duration;

    #[test]
    fn macro_input_requires_the_same_foreground_through_permission_checks() {
        let first = std::ptr::dangling_mut::<std::ffi::c_void>();
        let second = std::ptr::dangling_mut::<u16>().cast();
        let current = Cell::new(first);
        assert!(target_ready(first, || current.get(), || true));
        assert!(!target_ready(first, || current.get(), || false));
        assert!(!target_ready(first, || current.get(), || {
            current.set(second);
            true
        }));
        assert!(!target_ready(first, || current.get(), || panic!()));
        assert!(!target_ready(null_mut(), || panic!(), || panic!()));
    }

    #[test]
    fn failed_macro_schedule_discards_old_and_new_playback() {
        let steps: Rc<[Step]> = sequence("wait 100").unwrap().into();
        let next = || pending(&steps, None, None, std::ptr::dangling_mut::<std::ffi::c_void>());
        let mut slot = None;
        replace_pending(&mut slot, next(), true).unwrap();
        assert_eq!(Rc::strong_count(&steps), 2);
        assert!(replace_pending(&mut slot, next(), false).is_err());
        assert!(slot.is_none());
        assert_eq!(Rc::strong_count(&steps), 1);
    }

    #[test]
    fn interrupted_shortcuts_release_only_delivered_inputs_in_reverse_order() {
        let chord = compile_shortcut("Ctrl+Shift+A").unwrap();
        for sent in 0..=chord.len() {
            let mut held = Vec::new();
            assert_eq!(send_batch(&mut held, &chord, |_| sent), sent == chord.len());
            let mut keys = Vec::new();
            assert!(release_tracked(&mut held, |e| {
                let key = unsafe { e.Anonymous.ki };
                assert_ne!(key.dwFlags & KEYEVENTF_KEYUP, 0);
                keys.push(key.wVk);
                true
            }));
            let pressed = sent.min(chord.len() - sent);
            let expected = [VK_CONTROL, VK_SHIFT, u16::from(b'A')];
            assert_eq!(keys, expected[..pressed].iter().rev().copied().collect::<Vec<_>>());
            assert!(held.is_empty());
        }
    }

    #[test]
    fn failed_mouse_release_does_not_skip_modifiers_or_retry_successful_releases() {
        let mut held = Vec::new();
        let (down, up, data) = MOUSE_BUTTONS[4];
        let batch = [event(VK_CONTROL, 0, 0), mouse_event(down, data)];
        assert!(send_batch(&mut held, &batch, <[INPUT]>::len));
        let mut calls = Vec::new();
        assert!(!release_tracked(&mut held, |e| {
            calls.push(e.r#type);
            e.r#type != INPUT_MOUSE
        }));
        assert_eq!(calls, [INPUT_MOUSE, INPUT_KEYBOARD]);
        assert_eq!(held.len(), 1);
        assert!(release_tracked(&mut held, |e| {
            let mouse = unsafe { e.Anonymous.mi };
            assert_eq!((mouse.dwFlags, mouse.mouseData), (up, data));
            true
        }));
    }

    #[test]
    fn macro_draft_changes_clear_feedback_without_consuming_actions() {
        use super::*;
        assert!(draft_edit(0, EN_CHANGE as usize));
        assert!(draft_edit(REPEAT, BN_CLICKED as usize));
        assert!(!draft_edit(0, EN_SETFOCUS as usize));
        assert!(!draft_edit(SAVE, BN_CLICKED as usize));
        assert!(changes_sequence(ADD_KEY));
        assert!(!changes_sequence(PICK_STEP));
        assert!(!changes_sequence(SAVE));
    }

    #[test]
    fn focused_dpi_editor_owns_digits_and_edit_keys_only_until_blur() {
        let mut state = super::State::default();
        for key in ["0", "9", "Shift+1", "VK:61", "Ctrl+A", "Ctrl+V", "Delete", "Shift+Left", "F8", "Ctrl+Alt+3"] {
            let line = format!("{key}\t{key}\t\tkey A");
            state.definitions.push(super::parse_definition(&line).unwrap());
        }
        state.definitions.push(super::parse_definition("Scoped\t7\tgame.exe\tkey B").unwrap());
        let before = state.desired("game.exe");
        assert_eq!(before.len(), 11);
        state.editing_dpi = true;
        let during = state.desired("game.exe");
        assert_eq!(during.len(), 2);
        assert!(during.contains(&parse_hotkey("F8").unwrap()));
        assert!(during.contains(&parse_hotkey("Ctrl+Alt+3").unwrap()));
        state.editing_dpi = false;
        assert_eq!(state.desired("game.exe").len(), before.len());
        assert!(!state.desired("another.exe").contains(&parse_hotkey("7").unwrap()));
    }

    #[test]
    fn dpi_focus_releases_only_conflicting_chords_and_retries_a_failed_restore() {
        let mut state = super::State::default();
        for key in ["Ctrl+A", "F8"] {
            state.definitions.push(super::parse_definition(&format!("{key}\t{key}\t\tkey A")).unwrap());
        }
        state.reconcile("", |_, _| true, |_| panic!());
        let ctrl_a = parse_hotkey("Ctrl+A").unwrap();
        let f8 = parse_hotkey("F8").unwrap();
        let id = state.registered[&ctrl_a];
        let other = state.registered[&f8];
        state.editing_dpi = true;
        state.reconcile("", |_, _| panic!(), |removed| assert_eq!(removed, id));
        assert!(!state.registered.contains_key(&ctrl_a));
        state.editing_dpi = false;
        state.reconcile("", |_, _| false, |_| panic!());
        assert!(state.registration_pending);
        state.reconcile("", |_, key| key == ctrl_a, |_| panic!());
        assert!(!state.registration_pending);
        assert!(state.registered.contains_key(&ctrl_a));
        assert_eq!(state.registered[&f8], other);
    }

    #[test]
    fn stale_hotkey_message_cannot_trigger_another_binding_with_the_same_id() {
        let key = parse_hotkey("Ctrl+A").unwrap();
        let chord = ((key.key as isize) << 16) | key.modifiers as isize;
        assert!(super::matches_chord(key, chord));
        assert!(super::matches_chord(key, chord | super::MOD_NOREPEAT as isize));
        assert!(!super::matches_chord(parse_hotkey("A").unwrap(), chord));
        assert!(!super::matches_chord(parse_hotkey("Ctrl+B").unwrap(), chord));
    }

    #[test]
    fn imported_macros_reject_hidden_labels_and_invalid_programs() {
        for file in [
            "a\0b\tF5\t\tkey A", "a\u{202e}b\tF5\t\tkey A",
            "a\tF5\t*.exe\tkey A", "a\tF5\t.exe\tkey A", "a\tF5\t\ttext a\0b",
        ] {
            assert!(super::parse_definition(file).is_err());
        }
        assert_eq!(super::parse_definition("a\tF5\tMy Game.EXE\tkey A").unwrap().game, "my game.exe");
    }

    #[test]
    fn imports_reject_duplicate_triggers_per_game_and_reserved_stop() {
        let validate = |file| super::validate_macros(file, false);
        assert!(validate("A\tF1\t\tkey A\na\tF2\t\tkey B").is_err());
        assert!(validate("A\tF1\tgame.exe\tkey A\nB\tf1\tGAME.exe\tkey B").is_err());
        assert!(validate("A\tF1\t\tkey A\nA\tF1\tgame.exe\tkey B").is_ok());
        assert!(validate("A\tShift+Ctrl+F12\t\tkey A").is_err());
    }

    #[test]
    fn new_registrations_skip_existing_ids_and_fill_gaps() {
        let first = super::FIRST_HOTKEY;
        let existing = [(parse_hotkey("F1").unwrap(), first), (parse_hotkey("F3").unwrap(), first+2)].into();
        let ids: Vec<_> = super::available_ids(&existing).take(3).collect();
        assert_eq!(ids, [first+1, first+3, first+4]);
    }

    #[test]
    fn text_never_executes_a_shortcut_prefix() {
        for value in ["keys:Ctrl+C", "keys:not a shortcut", "keys:  🦀  ", "  hello "] {
            let steps = sequence(&format!("text {value}")).unwrap();
            let [Step::Input(events)] = steps.as_slice() else { panic!("expected one text step") };
            assert_eq!(events.len(), value.encode_utf16().count() * 2);
            for (pair, unit) in events.as_chunks::<2>().0.iter().zip(value.encode_utf16()) {
                for (i, event) in pair.iter().enumerate() {
                    assert_eq!(event.r#type, super::INPUT_KEYBOARD);
                    let key = unsafe { event.Anonymous.ki };
                    assert_eq!((key.wVk, key.wScan), (0, unit));
                    let up = if i == 0 { 0 } else { super::KEYEVENTF_KEYUP };
                    assert_eq!(key.dwFlags, super::KEYEVENTF_UNICODE | up);
                }
            }
        }
        assert!(sequence(&format!("text {}", "a".repeat(513))).is_err());
    }

    #[test]
    fn legacy_and_explicit_shortcuts_keep_their_key_events() {
        for steps in [sequence("key Ctrl+C").unwrap(), super::parse_legacy(0, "keys:Ctrl+C").unwrap().steps.to_vec()] {
            let [Step::Input(events)] = steps.as_slice() else { panic!("expected one chord") };
            let keys: Vec<_> = events.iter().map(|e| unsafe {e.Anonymous.ki.wVk}).collect();
            assert_eq!(keys, [super::VK_CONTROL, 67, 67, super::VK_CONTROL]);
        }
        assert!(super::compile_shortcut("").is_err());
    }

    #[test]
    fn editing_a_macro_list_shares_compiled_inputs_and_releases_them_on_drop() {
        let entry = super::parse_definition("Hold\tF8\t\tkey A\\nwait 15\trepeat").unwrap();
        let steps = super::Rc::downgrade(&entry.steps);
        let draft = entry.clone();
        assert!(super::Rc::ptr_eq(&entry.steps, &draft.steps));
        drop(entry);
        assert_eq!(steps.strong_count(), 1);
        drop(draft);
        assert!(steps.upgrade().is_none());
    }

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

    #[test]
    fn recorded_steps_keep_separate_press_release_and_delay() {
        let steps = sequence("key-down VK:A2\nwait 127\nmouse-down left\nwait 20\nmouse-up left\nkey-up VK:A2").unwrap();
        let mut held = Vec::new();
        for step in &steps[..4] {
            if let Step::Input(events) = step {
                assert_eq!(events.len(), 1);
                super::track_input(&mut held, events[0]);
            }
        }
        assert_eq!(held.len(), 2);
        assert!(matches!(steps[1], Step::Delay(delay) if delay == Duration::from_millis(127)));
        for step in &steps[4..] {
            if let Step::Input(events) = step {
                super::track_input(&mut held, events[0]);
            }
        }
        assert!(held.is_empty());
    }

    #[test]
    fn repeat_flag_preserves_backward_compatibility() {
        assert!(!super::parse_definition("A\tF9\t\tkey A").unwrap().repeat);
        assert!(super::parse_definition("A\tF9\tgame.exe\tkey A\trepeat").unwrap().repeat);
        assert!(super::parse_definition("A\tCtrl+F9\t\tkey A\trepeat").is_err());
    }
}
