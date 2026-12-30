use super::{control, set_text, text, wide, Result, HWND};
use crate::{devices, format_color, load_profile, parse_color, profile_path, Color};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    io,
};
use windows_sys::Win32::{
    System::{RemoteDesktop::ProcessIdToSessionId, Threading::GetCurrentProcessId},
    UI::WindowsAndMessaging::*,
};

pub const PAGE: usize = 199;
pub const LIST: usize = 201;
pub const PROGRAM: usize = 202;
const DPI: usize = 203;
const COLOR: usize = 204;
const MOUSE: usize = 205;
pub const SAVE: usize = 206;
pub const REMOVE: usize = 207;
pub const NEW: usize = 208;
pub const STATUS: usize = 209;
pub const BACK: usize = 210;
pub const TIMER: usize = 0x4741;
const FILE: &str = "game-profiles.txt";

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Rule {
    dpi: Option<u16>,
    color: Option<Color>,
    mouse: Option<usize>,
}

#[derive(Default)]
struct Runtime {
    rules: BTreeMap<String, Rule>,
    desired: Option<Rule>,
    applied: Option<Rule>,
    desktop_dpi: Option<[u16; 2]>,
    recovery: Option<bool>,
    retries: u8,
}

impl Runtime {
    fn select(&mut self, foreground: &str) -> bool {
        let desired = self.rules.get(foreground).copied();
        if self.desired == desired {
            return false;
        }
        self.desired = desired;
        self.retries = 0;
        true
    }

    fn retry_start(&mut self, refresh: Option<bool>) -> Option<u32> {
        self.recovery = refresh;
        let delay = [200, 500, 1000].get(usize::from(self.retries)).copied()?;
        self.retries += 1;
        Some(delay)
    }

    fn complete(&mut self, desired: Option<Rule>, result: Applied, generation: usize) -> Option<[u16; 2]> {
        self.applied = desired;
        self.desktop_dpi = result.baseline;
        result.written.filter(|_| self.desired == desired && result.generation == generation)
    }
}

thread_local! {
    static STATE: RefCell<Runtime> = RefCell::new(Runtime::default());
}

pub(super) fn executable(name: &str) -> Result<String> {
    let name = name.trim().to_lowercase();
    if name.len() <= 4
        || name.len() > 260
        || !name.ends_with(".exe")
        || name.chars().any(|ch| {
            ch.is_control() || matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\\' | '/' | ':' | '"' | '<' | '>' | '|' | '?' | '*')
        })
    {
        return Err("Invalid game or app executable name.".into());
    }
    Ok(name)
}

fn parse_rule(dpi: &str, color: &str, mouse: &str) -> Result<Rule> {
    let dpi = (!dpi.is_empty())
        .then(|| devices::parse_dpi(dpi))
        .transpose()?;
    let color = (!color.is_empty())
        .then(|| parse_color(color))
        .transpose()?;
    let mouse = if mouse.is_empty() {
        None
    } else {
        let slot = mouse.parse::<usize>()?;
        if !(1..=super::panels::naga::APP_PROFILES).contains(&slot) {
            return Err("Select a valid mouse profile.".into());
        }
        Some(slot - 1)
    };
    let rule = Rule { dpi, color, mouse };
    if rule == Rule::default() {
        return Err("Choose a DPI, lighting color, or mouse profile.".into());
    }
    Ok(rule)
}

fn decode(file: &str) -> Result<BTreeMap<String, Rule>> {
    let mut rules = BTreeMap::new();
    for line in file.lines() {
        let parts: Vec<_> = line.split('\t').collect();
        let [name, dpi, color, mouse] = parts.as_slice() else {
            return Err("Invalid game profile.".into());
        };
        if rules
            .insert(executable(name)?, parse_rule(dpi, color, mouse)?)
            .is_some()
        {
            return Err("Only one profile can be saved per executable.".into());
        }
    }
    Ok(rules)
}

pub(super) fn validate(file: &str) -> Result<()> {
    decode(file).map(|_| ())
}

fn encode(rules: &BTreeMap<String, Rule>) -> String {
    use std::fmt::Write;
    let mut data = String::new();
    for (name, rule) in rules {
        writeln!(
            data,
            "{name}\t{}\t{}\t{}",
            rule.dpi.map_or_else(String::new, |dpi| dpi.to_string()),
            format_color(rule.color),
            rule.mouse
                .map_or_else(String::new, |slot| (slot + 1).to_string())
        )
        .expect("writing game profiles");
    }
    data
}

pub(super) fn reload() {
    let result =
        profile_path().and_then(|path| match crate::settings::read_setting(path.with_file_name(FILE)) {
            Ok(file) => decode(&file),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(error.into()),
        });
    match result {
        Ok(rules) => STATE.with(|state| state.borrow_mut().rules = rules),
        Err(error) => crate::settings::log("game-profiles", &error.to_string()),
    }
}

pub(super) fn enabled() -> bool {
    STATE.with(|state| !state.borrow().rules.is_empty())
}

pub(super) fn changed(window: HWND, foreground: &str) {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.select(foreground) {
            unsafe {
                SetTimer(window, TIMER, 200, None);
            }
        }
    });
}

fn report(result: Result<()>) {
    if let Err(error) = result {
        crate::settings::log("game-profile", &error.to_string());
    }
}

fn apply_lighting(color: Color) -> Result<()> {
    let (mut profile, counts) = load_profile()?;
    let key_override = crate::settings::read_setting(profile_path()?.with_file_name("keyboard-mode.txt"))
        .is_ok_and(|mode| mode == "keys")
        && devices::load_keys(0).is_ok();
    if key_override {
        profile[1] = Some(color);
    }
    for entry in profile.iter_mut().flatten() {
        *entry = color;
    }
    crate::apply(profile, counts)
        .map(|_| ())
        .map_err(|error| error.into())
}

#[derive(Default)]
struct Applied {
    baseline: Option<[u16; 2]>,
    written: Option<[u16; 2]>,
    generation: usize,
}

fn apply_devices(previous: Option<Rule>, desired: Option<Rule>, desktop_dpi: Option<[u16; 2]>,
                 recovery: bool, sign_in: bool, generation: usize) -> Applied {
    let before = previous.unwrap_or_default();
    let after = desired.unwrap_or_default();
    let mut written = None;
    let mut apply_dpi = |axes| -> Result<()> {
        if devices::apply_dpi_if(axes, || generation == super::dpi_toast::manual_change())? {
            written = Some(axes);
        }
        Ok(())
    };
    if recovery || before.color != after.color {
        super::color_picker::settle();
        if let Some(color) = after.color {
            report(apply_lighting(color));
        } else if let Ok((colors, counts)) = load_profile() {
            let result = crate::apply_saved_lighting(colors, counts);
            crate::settings::log(
                if sign_in {
                    "sign-in-lighting"
                } else {
                    "lighting"
                },
                result.as_ref().unwrap_or_else(|error| error),
            );
        }
    }
    let mut baseline = desktop_dpi;
    if (recovery || before.dpi != after.dpi) && crate::hardware::Device::Mouse.enabled() {
        if let Some(dpi) = after.dpi {
            if baseline.is_none() {
                baseline = devices::DpiProfiles::read()
                    .ok()
                    .flatten()
                    .and_then(|profiles| profiles.current().ok())
                    .map(|dpi| [dpi; 2])
                    .or_else(|| devices::read_dpi().ok());
            }
            if baseline.is_some() {
                report(apply_dpi([dpi; 2]));
            } else {
                crate::settings::log("game-profile", "Desktop DPI unavailable; game DPI skipped.");
            }
        } else if baseline.is_some() || recovery {
            let result = (|| -> Result<_> {
                if let Some(profiles) = devices::DpiProfiles::read()? {
                    if !sign_in || profiles.startup {
                        apply_dpi([profiles.current()?; 2])?;
                    }
                } else if let Some(dpi) = baseline {
                    apply_dpi(dpi)?;
                } else if sign_in {
                    if let Some(dpi) = crate::optional_setting(devices::load_dpi())? {
                        apply_dpi(dpi)?;
                    }
                }
                Ok(())
            })();
            if result.is_ok() {
                baseline = None;
            }
            report(result);
        }
    }
    Applied { baseline, written, generation }
}

fn record(desired: Option<Rule>, result: Applied) {
    let generation = super::dpi_toast::manual_change();
    if let Some(axes) = STATE.with_borrow_mut(|state| state.complete(desired, result, generation)) {
        super::dpi_toast::record_applied(axes);
        super::panels::naga::refresh_dpi_view(None);
    }
}

pub(super) fn apply_pending(window: HWND) {
    unsafe { KillTimer(window, TIMER) };
    if super::work::busy() {
        unsafe { SetTimer(window, TIMER, 100, None) };
        return;
    }
    let (previous, desired, baseline, refresh) = STATE.with_borrow_mut(|state| {
        (state.applied, state.desired, state.desktop_dpi, state.recovery.take())
    });
    let recovery = refresh.is_some();
    if !recovery && previous == desired { return; }
    let after = desired.unwrap_or_default();
    let generation = super::dpi_toast::manual_change();
    let task = super::work::game(window,
        move || Ok(apply_devices(previous, desired, baseline, recovery, refresh.unwrap_or(false), generation)),
        move |_, result| match result {
            Ok(outcome) => record(desired, outcome),
            Err(error) => crate::settings::log("game-profile", &error.to_string()),
        });
    if let Err(error) = task {
        crate::settings::log("game-profile", &error.to_string());
        if let Some(delay) = STATE.with_borrow_mut(|state| state.retry_start(refresh)) {
            unsafe { SetTimer(window, TIMER, delay, None) };
        }
        return;
    }
    STATE.with_borrow_mut(|state| state.retries = 0);
    if crate::hardware::Device::Mouse.enabled() {
        report(super::panels::naga::select_game_slot(window, after.mouse));
    }
    if recovery || previous.unwrap_or_default().color != after.color {
        super::cooling::refresh_color(after.color);
    }
}

pub(super) fn recover(window: HWND, sign_in: bool) {
    STATE.with_borrow_mut(|state| {
        state.retries = 0;
        state.recovery = Some(sign_in || state.recovery == Some(true));
    });
    apply_pending(window);
}

pub(super) fn restore_on_exit(window: HWND) {
    unsafe { KillTimer(window, TIMER) };
    let (previous, baseline) = STATE.with_borrow(|state| (state.applied, state.desktop_dpi));
    if previous.is_some() {
        report(super::panels::naga::select_game_slot(window, None));
        record(None, apply_devices(previous, None, baseline, false, false, super::dpi_toast::manual_change()));
    }
}

pub(super) fn controls(window: HWND) -> Vec<HWND> {
    use super::appearance::{LABEL_CARD_HEADING, LABEL_CARD_MUTED};
    let mut widgets = vec![
        control(
            window,
            "STATIC",
            "Linked games and apps",
            0,
            [269, 176, 247, 25],
            LABEL_CARD_HEADING,
        ),
        control(
            window,
            "LISTBOX",
            "",
            WS_TABSTOP | LBS_NOTIFY as u32,
            [269, 209, 241, 219],
            LIST,
        ),
        control(
            window,
            "STATIC",
            "Running program",
            0,
            [533, 176, 386, 24],
            LABEL_CARD_MUTED,
        ),
        control(
            window,
            "COMBOBOX",
            "",
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            [530, 202, 399, 234],
            PROGRAM,
        ),
        control(
            window,
            "STATIC",
            "DPI (optional)",
            0,
            [533, 250, 132, 24],
            LABEL_CARD_MUTED,
        ),
        control(
            window,
            "EDIT",
            "",
            WS_TABSTOP | ES_NUMBER as u32,
            [533, 278, 114, 27],
            DPI,
        ),
        control(
            window,
            "STATIC",
            "Hex color (optional)",
            0,
            [668, 250, 247, 24],
            LABEL_CARD_MUTED,
        ),
        control(
            window,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            [668, 278, 258, 27],
            COLOR,
        ),
        control(
            window,
            "STATIC",
            "Mouse hot keys",
            0,
            [533, 320, 240, 24],
            LABEL_CARD_MUTED,
        ),
        control(window, "STATIC", "", 0, [270, 478, 657, 36], STATUS),
    ];
    let mouse = control(
        window,
        "COMBOBOX",
        "",
        WS_TABSTOP | CBS_DROPDOWNLIST as u32,
        [533, 348, 393, 144],
        MOUSE,
    );
    unsafe {
        for option in [
            "Use desktop profile",
            "Mouse profile 1",
            "Mouse profile 2",
            "Mouse profile 3",
            "Mouse profile 4",
        ] {
            SendMessageW(mouse, CB_ADDSTRING, 0, wide(option).as_ptr() as isize);
        }
        SendMessageW(mouse, CB_SETCURSEL, 0, 0);
    }
    widgets.push(mouse);
    fill_programs(item(window, PROGRAM), BTreeSet::new(), None);
    for (label, x, width, id) in [
        ("New", 269, 107, NEW),
        ("Remove", 403, 107, REMOVE),
        ("Save game profile", 741, 185, SAVE),
    ] {
        widgets.push(control(
            window,
            "BUTTON",
            label,
            WS_TABSTOP,
            [x, 436, width, 33],
            id,
        ));
    }
    widgets
}

fn item(window: HWND, id: usize) -> HWND {
    unsafe { GetDlgItem(window, id as i32) }
}

fn selected(window: HWND) -> Option<String> {
    let index = unsafe { SendMessageW(item(window, LIST), LB_GETCURSEL, 0, 0) };
    let index = usize::try_from(index).ok()?;
    STATE.with(|state| state.borrow().rules.keys().nth(index).cloned())
}

fn current_program(picker: HWND) -> Option<String> {
    let index = unsafe { SendMessageW(picker, CB_GETCURSEL, 0, 0) };
    (index > 0)
        .then(|| super::fields::combo_text(picker, index as usize))
        .and_then(|name| executable(&name).ok())
}

fn choose_program(picker: HWND, name: Option<&str>) {
    let index = name.map_or(0, |name| unsafe {
        let name = wide(name);
        let index = SendMessageW(
            picker,
            CB_FINDSTRINGEXACT,
            usize::MAX,
            name.as_ptr() as isize,
        );
        if index == CB_ERR as isize {
            SendMessageW(picker, CB_ADDSTRING, 0, name.as_ptr() as isize)
        } else {
            index
        }
    });
    unsafe { SendMessageW(picker, CB_SETCURSEL, index.max(0) as usize, 0) };
}

fn fill_programs(picker: HWND, mut programs: BTreeSet<String>, selected: Option<&str>) {
    if let Some(selected) = selected {
        programs.insert(selected.to_owned());
    }
    unsafe {
        SendMessageW(picker, CB_RESETCONTENT, 0, 0);
        SendMessageW(
            picker,
            CB_ADDSTRING,
            0,
            windows_sys::core::w!("Choose a running program") as isize,
        );
        for program in programs {
            SendMessageW(picker, CB_ADDSTRING, 0, wide(&program).as_ptr() as isize);
        }
    }
    choose_program(picker, selected);
}

fn running_programs() -> io::Result<BTreeSet<String>> {
    let own_pid = unsafe { GetCurrentProcessId() };
    let mut session = 0;
    if unsafe { ProcessIdToSessionId(own_pid, &mut session) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut programs = BTreeSet::new();
    super::background::visit_processes(|pid, name| {
        let mut app_session = 0;
        if pid != own_pid
            && unsafe { ProcessIdToSessionId(pid, &mut app_session) } != 0
            && app_session == session
        {
            if let Ok(name) = executable(name) {
                programs.insert(name);
            }
        }
    })?;
    Ok(programs)
}

pub(super) fn refresh_programs(window: HWND) {
    let picker = item(window, PROGRAM);
    match running_programs() {
        Ok(programs) => {
            let note = if programs.is_empty() {
                "Open your game, then reopen this list."
            } else {
                ""
            };
            let selected = current_program(picker);
            fill_programs(picker, programs, selected.as_deref());
            set_text(item(window, STATUS), note);
        }
        Err(error) => {
            crate::settings::log("game-profile", &error.to_string());
            set_text(
                item(window, STATUS),
                "Could not list running programs. Reopen the list to retry.",
            );
        }
    }
}

fn fill(window: HWND, name: Option<&str>) {
    let name = name.unwrap_or_default();
    let rule = STATE
        .with(|state| state.borrow().rules.get(name).copied())
        .unwrap_or_default();
    choose_program(item(window, PROGRAM), (!name.is_empty()).then_some(name));
    set_text(
        item(window, DPI),
        &rule.dpi.map_or_else(String::new, |dpi| dpi.to_string()),
    );
    set_text(item(window, COLOR), &format_color(rule.color));
    unsafe {
        SendMessageW(
            item(window, MOUSE),
            CB_SETCURSEL,
            rule.mouse.map_or(0, |slot| slot + 1),
            0,
        );
    }
}

pub(super) fn refresh(window: HWND, name: Option<&str>) {
    let list = item(window, LIST);
    unsafe {
        SendMessageW(list, LB_RESETCONTENT, 0, 0);
    }
    STATE.with(|state| {
        for (index, game) in state.borrow().rules.keys().enumerate() {
            unsafe {
                SendMessageW(list, LB_ADDSTRING, 0, wide(game).as_ptr() as isize);
                if name == Some(game) {
                    SendMessageW(list, LB_SETCURSEL, index, 0);
                }
            }
        }
    });
    fill(window, name);
}

pub(super) fn handle(window: HWND, command: usize) {
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    let result = (|| -> Result<_> {
        let selected = selected(window);
        match command {
            LIST => {
                fill(window, selected.as_deref());
                return Ok("");
            }
            NEW => {
                refresh(window, None);
                return Ok("");
            }
            _ => {}
        }
        let mut rules = STATE.with(|state| state.borrow().rules.clone());
        let name = if command == SAVE {
            let exe = current_program(item(window, PROGRAM))
                .ok_or("Choose a running program first. Open your game if it is not listed.")?;
            let slot = unsafe { SendMessageW(item(window, MOUSE), CB_GETCURSEL, 0, 0) };
            let rule = parse_rule(
                &text(item(window, DPI)),
                &text(item(window, COLOR)),
                &if slot > 0 {
                    slot.to_string()
                } else {
                    String::new()
                },
            )?;
            if rule.color.is_some() && load_profile().is_err() {
                return Err("Save your desktop lighting before linking a game color.".into());
            }
            if rules.contains_key(&exe) && selected.as_deref() != Some(exe.as_str()) {
                return Err("Select the existing profile to change this executable.".into());
            }
            if let Some(old) = selected {
                rules.remove(&old);
            }
            rules.insert(exe.clone(), rule);
            Some(exe)
        } else {
            rules.remove(&selected.ok_or("Select a game profile first.")?);
            None
        };
        devices::put_file(FILE, &encode(&rules))?;
        STATE.with(|state| state.borrow_mut().rules = rules);
        super::panels::install_saved_macros(root);
        refresh(window, name.as_deref());
        use super::profile_backup::{save_section, Section};
        save_section(Section::GameProfiles)
            .map_err(|error| format!("Game settings changed, but preset export failed. {error}"))?;
        Ok(if command == SAVE {
            "Game profile saved."
        } else {
            "Game profile removed."
        })
    })();
    set_text(
        item(window, STATUS),
        &result.map_or_else(|error| error.to_string(), str::to_owned),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_during_a_game_update_keeps_the_baseline_and_hides_stale_dpi() {
        let mut state = Runtime {
            rules: decode("A.exe\t1200\t\t1\nB.exe\t900\t\t2\n").unwrap(),
            ..Runtime::default()
        };
        let outcome = |dpi| Applied { baseline: Some([800; 2]), written: Some([dpi; 2]), generation: 5 };
        assert!(state.select("a.exe"));
        let a = state.desired;
        assert!(!state.select("a.exe"));
        assert!(state.select("b.exe"));
        let b = state.desired;
        assert_eq!(state.complete(a, outcome(1200), 5), None);
        assert_eq!(state.applied, a);
        assert_eq!(state.desktop_dpi, Some([800; 2]));
        assert_eq!(state.complete(b, outcome(900), 6), None);
        assert_eq!(state.complete(b, outcome(900), 5), Some([900; 2]));
        assert!(state.select("desktop.exe"));
        assert_eq!(state.complete(b, outcome(900), 5), None);
        assert_eq!(state.desired, None);
        assert_ne!(state.applied, state.desired);
    }

    #[test]
    fn stress_fast_switches_ignore_old_dpi_completions() {
        let mut state = Runtime::default();
        for i in 0..10_000 {
            let dpi = 100 + (i % 15_901) as u16;
            let rule = Some(Rule { dpi: Some(dpi), ..Default::default() });
            state.desired = rule;
            let result = || Applied { baseline: Some([800; 2]), written: Some([dpi; 2]), generation: i };
            assert_eq!(state.complete(rule, result(), i + 1), None);
            state.desired = None;
            assert_eq!(state.complete(rule, result(), i), None);
            state.desired = rule;
            assert_eq!(state.complete(rule, result(), i), Some([dpi; 2]));
            assert_eq!(state.desktop_dpi, Some([800; 2]));
        }
    }

    #[test]
    fn worker_start_failures_preserve_recovery_and_stop_retrying() {
        let mut state = Runtime::default();
        for expected in [Some(200), Some(500), Some(1000), None, None] {
            assert_eq!(state.retry_start(Some(true)), expected);
            assert_eq!(state.recovery.take(), Some(true));
        }
        state.rules.insert("next.exe".into(), Rule::default());
        assert!(state.select("next.exe"));
        assert_eq!(state.retry_start(None), Some(200));
        assert_eq!(state.recovery, None);
    }

    #[test]
    fn mouse_only_switch_does_not_change_the_dpi_baseline() {
        let rule = Rule { mouse: Some(2), ..Rule::default() };
        let outcome = apply_devices(None, Some(rule), Some([900; 2]), false, false, 0);
        assert_eq!(outcome.baseline, Some([900; 2]));
        assert_eq!(outcome.written, None);
    }

    #[test]
    fn game_profiles_round_trip_with_independent_overrides() {
        let file = "Shooter.EXE\t1600\t#FF1020\t2\nBuilder.exe\t\t\t4\n";
        let rules = decode(file).unwrap();
        assert_eq!(
            rules["shooter.exe"],
            Rule {
                dpi: Some(1600),
                color: Some([255, 16, 32]),
                mouse: Some(1)
            }
        );
        assert_eq!(
            rules["builder.exe"],
            Rule {
                mouse: Some(3),
                ..Rule::default()
            }
        );
        assert_eq!(decode(&encode(&rules)).unwrap(), rules);
    }

    #[test]
    fn game_profiles_reject_paths_duplicates_and_invalid_settings() {
        for file in [
            "C:\\game.exe\t800\t\t",
            "GAME.exe\t800\t\t\ngame.exe\t1600\t\t",
            "game.exe\t\t\t5",
            "game.exe\t9\t#ff0000\t",
            "game.exe\t\t\t",
        ] {
            assert!(decode(file).is_err(), "{file}");
        }
    }

    #[test]
    fn program_picker_keeps_a_saved_entry_when_the_game_is_closed() {
        unsafe {
            let parent = CreateWindowExW(
                0,
                windows_sys::core::w!("STATIC"),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                700,
                600,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            assert!(!parent.is_null());
            controls(parent);
            let picker = item(parent, PROGRAM);
            assert_eq!(current_program(picker), None);
            let running = ["running.exe", "secondary.exe"]
                .map(str::to_owned)
                .into_iter()
                .collect();
            fill_programs(picker, running, Some("closed-game.exe"));
            assert_eq!(current_program(picker).as_deref(), Some("closed-game.exe"));
            assert_eq!(SendMessageW(picker, CB_GETCOUNT, 0, 0), 4);
            choose_program(picker, Some("running.exe"));
            assert_eq!(current_program(picker).as_deref(), Some("running.exe"));
            DestroyWindow(parent);
        }
    }
}
