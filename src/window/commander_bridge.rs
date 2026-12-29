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
    last_flags: Cell<Option<u8>>,
    last_detail: RefCell<String>,
}

impl Bridge {
    pub fn new(dashboard: HWND) -> Option<Self> {
        let module = crate::hardware::Device::Cooling.module().ok()?;
        let mut meta = vec![0u8; 24];
        if module.call(14, &4u32.to_le_bytes(), &mut meta).ok()? != 17 {
            return None;
        }
        let page_id = u32::from_le_bytes(meta[..4].try_into().ok()?);
        let timer_id = u32::from_le_bytes(meta[9..13].try_into().ok()?) as usize;
        let version = u32::from_le_bytes(meta[13..17].try_into().ok()?);
        let base = u32::from_le_bytes(meta[5..9].try_into().ok()?);
        if page_id as usize != super::COOLING || version != 1
            || meta[4] != 3 || base != 0x1000 || timer_id != 0x4900
        {
            return None;
        }
        let mut input = (dashboard as u64).to_le_bytes().to_vec();
        input.extend_from_slice(&1u32.to_le_bytes());
        input.push(0);
        let mut output = vec![0u8; 8];
        if module.call(15, &input, &mut output).ok()? != 8 {
            return None;
        }
        let handle = u64::from_le_bytes(output.try_into().ok()?);
        if handle == 0 {
            return None;
        }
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
            last_flags: Cell::new(None),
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

    pub fn run_control_id(&self) -> u16 {
        0x1031
    }

    pub fn owns_command(&self, id: u16) -> bool {
        matches!(id, 0x1010..=0x1017 | 0x1020..=0x1028) || id == self.run_control_id()
    }

    pub fn timer(&self, controls: &cooling::Controls) {
        let (pump, active, reading) = controls.module_reading();
        let reading = reading.filter(|(time, _)| Some(*time) != self.last_sample.get());
        let flags = u8::from(pump) | (u8::from(active) << 1);
        let changed = self.last_flags.get() != Some(flags);
        if changed || reading.is_some() {
            let mut input = [0u8; 25];
            input[..8].copy_from_slice(&self.handle.to_le_bytes());
            input[8] = flags;
            let len = if let Some((_, sample)) = reading {
                input[8] |= 4;
                for (target, value) in input[9..].as_chunks_mut::<2>().0.iter_mut().zip(sample) {
                    target.copy_from_slice(&value.unwrap_or(u16::MAX).to_le_bytes());
                }
                25
            } else {
                9
            };
            if self.call(17, &input[..len], &mut []).is_err() {
                return;
            }
            self.last_flags.set(Some(flags));
            if let Some((time, _)) = reading {
                self.last_sample.set(Some(time));
            }
        }
        let detail = if changed || reading.is_some() {
            controls.changed_status("")
        } else {
            controls.changed_status(&self.last_detail.borrow())
        };
        if let Some(detail) = detail {
            if self.set_text(0, &detail) {
                self.last_detail.replace(detail);
            }
        }
    }

    pub fn paint_resize_inputs(&self, dc: HDC) {
        for id in 0x1029..=0x1030 {
            cooling::paint_resize_field(self.dashboard, dc, unsafe { GetDlgItem(self.dashboard, id) });
        }
    }

    pub fn resize(&self, width: i32, height: i32) {
        let mut input = self.base();
        input.extend_from_slice(&width.to_le_bytes());
        input.extend_from_slice(&height.to_le_bytes());
        let _ = self.call(19, &input, &mut []);
    }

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
        self.last_flags.set(None);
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

    pub fn paint(&self, dc: u64, rect: [i32; 4]) -> bool {
        let mut input = [0u8; 40];
        input[..8].copy_from_slice(&self.handle.to_le_bytes());
        input[8..16].copy_from_slice(&dc.to_le_bytes());
        for (slot, value) in input[16..32].as_chunks_mut::<4>().0.iter_mut().zip(rect) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
        input[32..36].copy_from_slice(&100i32.to_le_bytes());
        let mut output = [0u8; 1];
        self.call(21, &input, &mut output).is_ok() && output[0] != 0
    }

    pub fn paint_item(&self, item: &DRAWITEMSTRUCT) -> bool {
        if item.CtlType != ODT_BUTTON
            || !(matches!(item.CtlID, 0x1031 | 0x1037) || (0x1010..=0x1028).contains(&item.CtlID))
            || unsafe { GetParent(item.hwndItem) } != self.dashboard
        {
            return false;
        }
        let mut input = [0u8; 52];
        input[..8].copy_from_slice(&self.handle.to_le_bytes());
        input[8..12].copy_from_slice(&item.CtlID.to_le_bytes());
        input[12..16].copy_from_slice(&item.itemAction.to_le_bytes());
        let state = item.itemState | if super::fields::hovered(item.hwndItem) {
            windows_sys::Win32::UI::Controls::ODS_HOTLIGHT
        } else { 0 };
        input[16..20].copy_from_slice(&state.to_le_bytes());
        let rect = [
            item.rcItem.left,
            item.rcItem.top,
            item.rcItem.right,
            item.rcItem.bottom,
        ];
        for (slot, value) in input[20..36].as_chunks_mut::<4>().0.iter_mut().zip(rect) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
        input[36..44].copy_from_slice(&(item.hDC as u64).to_le_bytes());
        input[44..52].copy_from_slice(&(item.hwndItem as u64).to_le_bytes());
        let mut output = [0u8; 1];
        self.call(22, &input, &mut output).is_ok() && output[0] != 0
    }

    pub fn command(&self, id: u16) -> Result<()> {
        let mut input = self.base();
        input.extend_from_slice(&u32::from(id).to_le_bytes());
        self.call(18, &input, &mut []).map(|_| ())
    }

    pub(super) fn plan(&self) -> Result<[u16; 14]> {
        let mut output = [0u8; 32];
        let count = self.call(23, &self.base(), &mut output)?;
        let len = u32::from_le_bytes(output[..4].try_into()?) as usize;
        if !matches!(len, 24 | 28) || count != len + 4 {
            return Err("Module plan export has an unexpected length".into());
        }
        cooling::exported_plan(&output[4..count])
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

    fn set_text(&self, slot: u8, text: &str) -> bool {
        let mut input = self.base();
        input.push(slot);
        input.extend_from_slice(&((text.len() + 1) as u32).to_le_bytes());
        input.extend_from_slice(text.as_bytes());
        input.push(0);
        self.call(25, &input, &mut []).is_ok()
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        unsafe { KillTimer(self.dashboard, self.timer_id) };
        let _ = self.call(20, &self.base(), &mut []);
    }
}
