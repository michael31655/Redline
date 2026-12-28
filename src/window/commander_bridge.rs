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
use std::{cell::{Cell, RefCell}, time::Instant};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::HDC,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODT_BUTTON},
        WindowsAndMessaging::{GetDlgItem, GetParent, KillTimer, SetTimer},
    },
};

pub struct Bridge {
    module: Module,
    handle: u64,
    page_id: u32,
    timer_id: usize,
    dashboard: HWND,
    imported: Cell<bool>,
    last_sample: Cell<Option<Instant>>,
    last_detail: RefCell<String>,
}

impl Bridge {
    /// Creates the module page under `dashboard`; `None` when the DLL is
    /// missing, in which case the caller falls back to the native page.
    pub fn new(dashboard: HWND) -> Option<Self> {
        let module = crate::hardware::Device::Cooling.module().ok()?;
        // op 14 — module metadata: page id, device bit, button/timer ids.
        let mut meta = vec![0u8; 24];
        if module.call(14, &4u32.to_le_bytes(), &mut meta).ok()? != 17 {
            return None;
        }
        let page_id = u32::from_le_bytes(meta[..4].try_into().ok()?);
        let timer_id = u32::from_le_bytes(meta[9..13].try_into().ok()?) as usize;
        let version = u32::from_le_bytes(meta[13..17].try_into().ok()?);
        if page_id as usize != super::COOLING || version != 1
            || !(0x4900..=0x490f).contains(&timer_id)
        {
            return None;
        }
        // op 15 — create: parent HWND + NUL-terminated UTF-8 profile dir.
        let dir = crate::profile_path()
            .ok()
            .and_then(|path| path.parent()?.to_str().map(str::to_owned));
        let mut input = (dashboard as u64).to_le_bytes().to_vec();
        let dir_bytes = dir.map(|dir| dir.as_bytes().to_vec()).unwrap_or_default();
        // The module requires a NUL-terminated string even when empty.
        let dir_len = dir_bytes.len() + 1;
        input.extend_from_slice(&u32::try_from(dir_len).ok()?.to_le_bytes());
        input.extend_from_slice(&dir_bytes);
        input.push(0);
        let mut output = vec![0u8; 8];
        if module.call(15, &input, &mut output).ok()? != 8 {
            return None;
        }
        let handle = u64::from_le_bytes(output.try_into().ok()?);
        if handle == 0 {
            return None;
        }
        // Module-created controls bypass the shell's usual button setup.
        for id in (0x1010..=0x1017).chain(0x1020..=0x1028).chain([0x1031]) {
            super::fields::install(unsafe { GetDlgItem(dashboard, id) }, "BUTTON", 0);
        }
        for id in 0x1029..=0x1030 {
            let field = unsafe { GetDlgItem(dashboard, id) };
            if !field.is_null() {
                super::fields::install_native_edit(field);
            }
        }
        Some(Self {
            module,
            handle,
            page_id,
            timer_id,
            dashboard,
            imported: Cell::new(false),
            last_sample: Cell::new(None),
            last_detail: RefCell::new(String::new()),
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

    /// The module's Use firmware button returns control through the host's
    /// shared Pump Lighting / Cooling session until the transport migrates.
    pub fn run_control_id(&self) -> u16 {
        0x1031
    }

    pub fn owns_command(&self, id: u16) -> bool {
        // CONTRACT §7 module command block.
        (0x1010..=0x1028).contains(&id) || id == self.run_control_id()
    }

    /// Forward each cached reading once. The host still owns the shared
    /// controller while Pump Lighting depends on the same session.
    pub fn timer(&self, controls: &cooling::Controls) {
        let (pump, active, reading) = controls.module_reading();
        let reading = reading.filter(|(time, _)| Some(*time) != self.last_sample.get());
        let mut input = self.base();
        let flags = u8::from(pump)
            | (u8::from(active) << 1)
            | (u8::from(reading.is_some()) << 2);
        input.push(flags);
        if let Some((_, sample)) = reading {
            for value in sample {
                input.extend_from_slice(&value.unwrap_or(u16::MAX).to_le_bytes());
            }
        }
        if self.call(17, &input, &mut []).is_ok() {
            if let Some((time, _)) = reading {
                self.last_sample.set(Some(time));
            }
            let detail = controls.sensor_status();
            if !detail.is_empty() && (reading.is_some() || *self.last_detail.borrow() != detail) {
                self.set_text(0, &detail);
                self.last_detail.replace(detail);
            }
        }
    }

    pub fn paint_resize_inputs(&self, dc: HDC) {
        for id in 0x1029..=0x1030 {
            cooling::paint_resize_field(self.dashboard, dc, unsafe { GetDlgItem(self.dashboard, id) });
        }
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
        if flag == 2 && !self.imported.get() {
            self.imported.set(controls.saved_plan_values().is_none_or(|values| self.import_plan(values).is_ok()));
        }
        let _ = self.show_with_flag(flag);
        self.last_detail.borrow_mut().clear();
        if visible && controls.hub_present() {
            self.timer(controls);
        } else if visible {
            if let Some(error) = controls.scan_error() {
                self.set_text(0, &error);
            }
        }
    }

    pub(super) fn import_plan(&self, values: [u16; 14]) -> Result<()> {
        let mut bytes = self.base();
        bytes.extend_from_slice(&(values.len() as u32 * 2).to_le_bytes());
        for value in values {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        self.call(24, &bytes, &mut []).map(|_| ())
    }

    pub(super) fn show_with_flag(&self, flag: u8) -> Result<()> {
        let mut input = self.base();
        input.extend_from_slice(&self.page_id.to_le_bytes());
        input.push(flag);
        self.call(16, &input, &mut [])?;
        unsafe {
            if flag == 0 {
                KillTimer(self.dashboard, self.timer_id);
            } else {
                SetTimer(self.dashboard, self.timer_id, 250, None);
            }
        }
        Ok(())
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
        if item.CtlType != ODT_BUTTON
            || !(matches!(item.CtlID, 0x1031 | 0x1037) || (0x1010..=0x1028).contains(&item.CtlID))
            || unsafe { GetParent(item.hwndItem) } != self.dashboard
        {
            return false;
        }
        let mut input = self.base();
        input.extend_from_slice(&item.CtlID.to_le_bytes());
        input.extend_from_slice(&item.itemAction.to_le_bytes());
        let state = item.itemState | if super::fields::hovered(item.hwndItem) {
            windows_sys::Win32::UI::Controls::ODS_HOTLIGHT
        } else { 0 };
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
        let count = self.call(23, &self.base(), &mut output)?;
        let len = u32::from_le_bytes(output[..4].try_into()?) as usize;
        if !matches!(len, 24 | 28) || count != len + 4 {
            return Err("Module plan export has an unexpected length".into());
        }
        Ok(output[4..4 + len]
            .chunks(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect::<Vec<u16>>())
    }

    pub(super) fn plan(&self) -> Result<[u16; 14]> {
        let values = self.export()?;
        let mut plan = [0u16; 14];
        plan[12] = 40;
        plan[13] = 1000;
        plan[..values.len()].copy_from_slice(&values);
        Ok(plan)
    }

    pub fn save(&self, controls: &cooling::Controls) -> Result<()> {
        if controls.hub_present() {
            controls.save_module_plan(self.plan()?)?;
        }
        Ok(())
    }

    pub fn save_and_apply(&self, controls: &cooling::Controls) -> Result<()> {
        if !controls.hub_present() {
            return Err("No supported controller detected.".into());
        }
        let values = self.plan()?;
        controls.save_module_plan(values)?;
        use super::profile_backup::{save_section, Section};
        save_section(Section::Cooling)?;
        let applied = controls.apply_module_plan(values);
        self.timer(controls);
        match applied {
            Ok(true) => self.set_status(cooling::plan_message()),
            Ok(false) => self.set_status("Cooling plan saved. Firmware is controlling the fans."),
            Err(error) => self.set_status(&format!("Plan saved. Apply failed: {error}")),
        }
        Ok(())
    }

    pub fn set_status(&self, text: &str) {
        self.set_text(1, text);
    }

    fn set_text(&self, slot: u8, text: &str) {
        let mut input = self.base();
        input.push(slot);
        input.extend_from_slice(&((text.len() + 1) as u32).to_le_bytes());
        input.extend_from_slice(text.as_bytes());
        input.push(0);
        let _ = self.call(25, &input, &mut []);
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        unsafe { KillTimer(self.dashboard, self.timer_id) };
        let _ = self.call(20, &self.base(), &mut []);
    }
}
