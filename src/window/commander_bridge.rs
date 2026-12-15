//! Bridge wiring the `hardware/commander` module's cooling page into the
//! dashboard, following the modular contract (`docs/modular/CONTRACT.md`).
//!
//! The module owns its own controls and paints the page body; the host keeps
//! ownership of detection, polling, plan storage and session cleanup. Every
//! call goes through the contract ABI — nothing about the module's layout is
//! mirrored here beyond the op table.
//!
//! Paint note: `dashboard_proc` already wraps `paint_dashboard` in
//! `panels::scale::paint`, so op 21 is called with `percent == 100` /
//! `origin == 0`; the module draws in logical coordinates under the active
//! transform and skips its own `ModifyWorldTransform`.

use super::cooling;
use crate::hardware::Module;
use crate::Result;
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Controls::DRAWITEMSTRUCT,
        WindowsAndMessaging::{MessageBoxW, SetTimer, MB_ICONQUESTION, MB_OKCANCEL},
    },
};

pub struct Bridge {
    module: Module,
    handle: u64,
    page_id: u32,
    timer_id: usize,
    imported: Cell<bool>,
}

impl Bridge {
    /// Creates the module page under `dashboard`; `None` when the DLL is
    /// missing, in which case the caller falls back to the native page.
    pub fn new(dashboard: HWND) -> Option<Self> {
        let dbg = |msg: &str| {
            use std::io::Write;
            let _ = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(std::env::temp_dir().join("hostbridge_dbg.log"))
                .and_then(|mut file| writeln!(file, "{msg}"));
        };
        dbg("bridge.new: start");
        let module = crate::hardware::Device::Cooling.module().ok()?;
        dbg("bridge.new: module loaded");
        // op 14 — module metadata: page id, device bit, button/timer ids.
        let mut meta = vec![0u8; 24];
        module.call(14, &4u32.to_le_bytes(), &mut meta).ok()?;
        let page_id = u32::from_le_bytes(meta[..4].try_into().ok()?);
        let timer_id = u32::from_le_bytes(meta[9..13].try_into().ok()?);
        // op 15 — create: parent HWND + NUL-terminated UTF-8 profile dir.
        let dir = crate::profile_path()
            .ok()
            .and_then(|path| path.to_str().map(str::to_owned));
        let mut input = (dashboard as u64).to_le_bytes().to_vec();
        let dir_bytes = dir.map(|dir| dir.as_bytes().to_vec()).unwrap_or_default();
        // The module requires a NUL-terminated string even when empty.
        let dir_len = dir_bytes.len() + 1;
        input.extend_from_slice(&u32::try_from(dir_len).ok()?.to_le_bytes());
        input.extend_from_slice(&dir_bytes);
        input.push(0);
        let mut output = vec![0u8; 8];
        module.call(15, &input, &mut output).ok()?;
        let handle = u64::from_le_bytes(output.try_into().ok()?);
        // The module owns its tick id (CONTRACT §8 module timer block); the
        // host arms it so op 17 fires like the native cooling timer.
        if unsafe { SetTimer(dashboard, timer_id as usize, 250, None) } == 0 {
            return None;
        }
        Some(Self {
            module,
            handle,
            page_id,
            timer_id: timer_id as usize,
            imported: Cell::new(false),
        })
    }

    fn call(&self, operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
        self.module.call(operation, input, output)
    }

    fn base(&self) -> Vec<u8> {
        self.handle.to_le_bytes().to_vec()
    }

    pub fn timer_id(&self) -> usize {
        self.timer_id
    }

    /// The module's RUN control id (`ui::RUN_BUTTON`), intercepted for
    /// start/stop (op 4 / op 5) instead of forwarding through op 18.
    pub fn run_control_id(&self) -> u16 {
        0x1031
    }

    pub fn owns_command(&self, id: u16) -> bool {
        // CONTRACT §7 module command block; RUN (0x1031) is intercepted by
        // the host for ops 23/4/5, everything else forwards through op 18.
        (0x1000..=0x103F).contains(&(id as u32))
    }

    /// op 17 — host tick: forward sensor samples and refresh the page.
    pub fn timer(&self) {
        let input = self.base();
        let _ = self.call(17, &input, &mut []);
    }

    /// op 19 — dashboard client size changed; the module relayouts its labels.
    pub fn resize(&self, width: i32, height: i32) {
        let mut input = self.base();
        input.extend_from_slice(&width.to_le_bytes());
        input.extend_from_slice(&height.to_le_bytes());
        let _ = self.call(19, &input, &mut []);
    }

    /// op 16 — show/hide. `flag` 2 tells the module a hub is present so the
    /// planner lights up before any module session samples.
    pub fn show(&self, visible: bool, controls: &cooling::Controls) {
        let flag = if !visible {
            0
        } else if controls.hub_present() {
            2
        } else {
            1
        };
        let mut input = self.base();
        input.extend_from_slice(&self.page_id.to_le_bytes());
        input.push(flag);
        let _ = self.call(16, &input, &mut []);
        // Seed the module's draft from the host's saved plan once.
        if visible && !self.imported.get() {
            if let Some(values) = controls.saved_plan_values() {
                let mut bytes = self.base();
                bytes.extend_from_slice(&self.page_id.to_le_bytes());
                bytes.extend_from_slice(&(values.len() as u32 * 2).to_le_bytes());
                for value in values {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
                if self.call(24, &bytes, &mut []).is_ok() {
                    self.imported.set(true);
                }
            }
        }
    }

    /// op 21 — paint the page body. The host transform is already active, so
    /// percent/origin stay at identity. Returns `handled`.
    pub fn paint(&self, dc: u64, rect: [i32; 4]) -> bool {
        let mut input = self.base();
        input.extend_from_slice(&dc.to_le_bytes());
        for value in rect {
            input.extend_from_slice(&value.to_le_bytes());
        }
        input.extend_from_slice(&100i32.to_le_bytes());
        input.extend_from_slice(&0i32.to_le_bytes());
        let mut output = [0u8; 1];
        self.call(21, &input, &mut output).is_ok() && output[0] != 0
    }

    /// op 22 — owner-draw one module control. Returns `handled`.
    pub fn paint_item(&self, item: &DRAWITEMSTRUCT) -> bool {
        let mut input = self.base();
        input.extend_from_slice(&(item.itemID as u32).to_le_bytes());
        let action: u32 = match item.CtlType {
            0 => 0,
            _ => 1,
        };
        input.extend_from_slice(&action.to_le_bytes());
        let state: u32 = item.itemState;
        input.extend_from_slice(&state.to_le_bytes());
        let rect = [
            item.rcItem.left,
            item.rcItem.top,
            item.rcItem.right,
            item.rcItem.bottom,
        ];
        for value in rect {
            input.extend_from_slice(&value.to_le_bytes());
        }
        input.extend_from_slice(&(item.hDC as u64).to_le_bytes());
        input.extend_from_slice(&(item.hwndItem as u64).to_le_bytes());
        let mut output = [0u8; 1];
        self.call(22, &input, &mut output).is_ok() && output[0] != 0
    }

    /// op 18 — a module control was clicked.
    pub fn command(&self, id: u16) -> Result<()> {
        let mut input = self.base();
        input.extend_from_slice(&u32::from(id).to_le_bytes());
        self.call(18, &input, &mut []).map(|_| ())
    }

    /// op 23 — export the module's draft plan (12 or 14 LE u16s).
    fn export(&self) -> Result<Vec<u16>> {
        let mut output = vec![0u8; 64];
        self.call(23, &self.base(), &mut output)?;
        let len = u32::from_le_bytes(output[..4].try_into()?) as usize;
        if len % 2 != 0 || len > 56 {
            return Err("Module plan export has an unexpected length".into());
        }
        Ok(output[4..4 + len]
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<u16>>())
    }

    /// Saves the module's draft into the host plan file (op 23 → plan file).
    pub fn save(&self, controls: &cooling::Controls) -> Result<()> {
        let values = self.export()?;
        let mut plan = [0u16; 14];
        for (index, value) in values.iter().take(14).enumerate() {
            plan[index] = *value;
        }
        if values.len() < 14 {
            // Short export: keep the plan's fixed defaults.
            plan[12] = 40;
            plan[13] = 1000;
        }
        controls.save_module_plan(plan)
    }

    /// op 11 — module session status: `u8 active`, `u8 finished`.
    fn session_active(&self) -> Result<bool> {
        let mut output = [0u8; 2];
        self.call(11, &[], &mut output)?;
        Ok(output[0] != 0)
    }

    /// RUN button: confirms and starts (op 4), or stops (op 5) an active
    /// module session. Mirrors the native `toggle_control` flow.
    pub fn toggle_run(&self, controls: &cooling::Controls) -> Result<()> {
        if self.session_active()? {
            self.stop_session();
            return Ok(());
        }
        let controller = controls.controller().ok_or("No supported controller detected.")?;
        let plan = self.export()?;
        let message = "Start fan control? The module takes over this controller until it is stopped here, the host closes, or Windows suspends.";
        let answer = unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                super::wide(message).as_ptr() as *mut _,
                super::wide("Fan Control").as_ptr() as *mut _,
                MB_OKCANCEL | MB_ICONQUESTION,
            )
        };
        if answer != 1 {
            return Ok(());
        }
        let pump_module = crate::hardware::Device::Pump.enabled();
        // op 4 takes no page handle: NUL path + pump flag + pump-module flag
        // + plan + frame (empty) + optional color (absent).
        let mut input = Vec::new();
        let path_bytes = controller.path.as_bytes();
        input.extend_from_slice(&u32::try_from(path_bytes.len())?.to_le_bytes());
        input.extend_from_slice(path_bytes);
        input.push(u8::from(controller.pump));
        input.push(u8::from(pump_module));
        input.extend_from_slice(&u32::try_from(plan.len() * 2)?.to_le_bytes());
        for value in &plan {
            input.extend_from_slice(&value.to_le_bytes());
        }
        input.extend_from_slice(&0u32.to_le_bytes());
        input.push(0);
        self.call(4, &input, &mut [])?;
        Ok(())
    }

    /// Stops a running module session (sleep / end-session cleanup). op 5
    /// requires empty input and output.
    pub fn stop_session(&self) {
        let _ = self.call(5, &[], &mut []);
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop_session();
        let _ = self.call(20, &self.base(), &mut []);
    }
}