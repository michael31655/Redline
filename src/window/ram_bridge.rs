//! Bridge wiring the `hardware/ram` module's RAM Lighting page into the
//! dashboard, following the modular contract (`docs/modular/CONTRACT.md`,
//! decision D16). The page is fully siloed in the DLL; the bridge keeps the
//! shared host infrastructure the page rides on: the color picker, the apply
//! worker thread, the profile file and the SAVE_APPLY button.
//!
//! Paint note: `dashboard_proc` already wraps `paint_dashboard` in
//! `panels::scale::paint`, so op 21 is called with `percent == 100` /
//! `origin == 0`; the module draws in logical coordinates under the active
//! transform. The module never self-arms timers — the 180 ms apply poll is
//! the host's own `TIMER`.

use super::{color_picker, led_pages::{self, ram_hardware::{self, preview}}, profile_backup};
use crate::{
    hardware::{Device, Module},
    Color, Result,
};
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
    rc::Rc,
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_INVALIDATE},
    UI::{
        Controls::{DRAWITEMSTRUCT, ODT_BUTTON},
        WindowsAndMessaging::{GetDlgItem, GetParent, KillTimer, SetTimer, WM_APP},
    },
};

/// The hidden swatch EDIT the color picker anchors to (host-owned, mirrors
/// led_pages' private SWATCH_VALUE).
pub const TIMER: usize = 952;
const SWATCH: usize = 1302;
const RAM_FILE: &str = "ram-leds.txt";

/// The module's LED buttons subclass themselves and post this to the
/// dashboard with dashboard coordinates (CONTRACT §7, D16).
pub const POINTER_DOWN: u32 = WM_APP + 0x100;

pub struct Bridge {
    module: Module,
    handle: u64,
    page_id: u32,
    dashboard: HWND,
    swatch: HWND,
    dirty: Rc<Cell<bool>>,
    ram_apply: RefCell<Option<mpsc::Receiver<std::result::Result<usize, String>>>>,
    ram_preview: RefCell<Option<std::thread::JoinHandle<()>>>,
}

impl Bridge {
    /// Creates the module page under `dashboard` and seeds it from the saved
    /// preset; `None` when the DLL is missing, in which case the page stays
    /// inert (the RAM page has no native fallback — D16 silos it).
    pub fn new(dashboard: HWND) -> Option<Self> {
        let module = crate::hardware::Device::Ram.module().ok()?;
        // op 14 — module metadata: page id, device bit, button/timer ids.
        let mut meta = vec![0u8; 24];
        if module.call(14, &4u32.to_le_bytes(), &mut meta).ok()? != 17 {
            return None;
        }
        let page_id = u32::from_le_bytes(meta[..4].try_into().ok()?);
        let timer_id = u32::from_le_bytes(meta[9..13].try_into().ok()?) as usize;
        let version = u32::from_le_bytes(meta[13..17].try_into().ok()?);
        if page_id as usize != led_pages::RAM || version != 1
            || !(0x4910..=0x491f).contains(&timer_id)
        {
            return None;
        }
        // op 15 — create: parent HWND + NUL-terminated UTF-8 profile dir.
        // The RAM page never reads files; the empty dir keeps ABI symmetry.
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
        let bridge = Self {
            module,
            handle,
            page_id,
            dashboard,
            swatch: unsafe { GetDlgItem(dashboard, SWATCH as i32) },
            dirty: Rc::default(),
            ram_apply: RefCell::new(None),
            ram_preview: RefCell::new(None),
        };
        // Seed the saved preset through op 24 (the file format stays
        // host-owned; a missing or invalid file simply starts all-off).
        bridge.seed();
        Some(bridge)
    }

    fn call(&self, operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
        self.module.call(operation, input, output)
    }

    fn base(&self) -> Vec<u8> {
        self.handle.to_le_bytes().to_vec()
    }

    /// The module's command block (CONTRACT §7, D16): LED buttons, Choose
    /// color, Select all and the four DIMM group buttons.
    pub fn owns_command(&self, id: u16) -> bool {
        (0x1040..=0x105D).contains(&id)
    }

    fn seed(&self) {
        let Ok(path) = crate::profile_path() else { return };
        let Ok(value) = std::fs::read_to_string(path.with_file_name(RAM_FILE)) else { return };
        let Ok(colors) = led_pages::parse_colors(&value, true) else { return };
        let mut frame = [[0u8; 3]; 24];
        for (slot, color) in frame.iter_mut().zip(colors) {
            *slot = color;
        }
        let _ = self.import_frame(&frame);
    }

    fn export_frame(&self) -> Result<(u32, Vec<Color>)> {
        let mut output = vec![0u8; 76];
        if self.call(23, &self.base(), &mut output)? != 76 {
            return Err("The RAM module returned an unexpected frame.".into());
        }
        Ok(reply_frame(&output))
    }

    fn import_frame(&self, frame: &[[u8; 3]; 24]) -> Result<(u32, Vec<Color>)> {
        let mut input = self.base();
        input.extend_from_slice(frame.as_flattened());
        let mut output = vec![0u8; 76];
        if self.call(24, &input, &mut output)? != 76 {
            return Err("The RAM module returned an unexpected frame.".into());
        }
        Ok(reply_frame(&output))
    }

    /// op 16 — show/hide. The module refreshes its SMBIOS slot states on
    /// show; the host re-arms the apply poll when a request is in flight.
    pub fn show(&self, visible: bool) {
        let mut input = self.base();
        input.extend_from_slice(&self.page_id.to_le_bytes());
        input.push(u8::from(visible));
        let _ = self.call(16, &input, &mut []);
        if visible && self.ram_apply.borrow().is_some() {
            unsafe { SetTimer(self.dashboard, TIMER, 180, None) };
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

    /// op 22 — owner-draw one module control. Returns `handled`; Select all
    /// and the DIMM groups answer not-handled so the host keeps its generic
    /// button paint.
    pub fn paint_item(&self, item: &DRAWITEMSTRUCT) -> bool {
        if item.CtlType != ODT_BUTTON
            || !(0x1040..=0x105D).contains(&item.CtlID)
            || unsafe { GetParent(item.hwndItem) } != self.dashboard
        {
            return false;
        }
        let mut input = self.base();
        input.extend_from_slice(&item.CtlID.to_le_bytes());
        input.extend_from_slice(&item.itemAction.to_le_bytes());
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

    /// op 18 — a module control was clicked. Choose color with a selection
    /// opens the host picker; everything else stays inside the module.
    pub fn command(&self, root: HWND, id: u16) -> Result<()> {
        let mut input = self.base();
        input.extend_from_slice(&u32::from(id).to_le_bytes());
        let mut output = [0u8; 1];
        self.call(18, &input, &mut output)?;
        if output[0] != 0 {
            self.open_picker(root);
        }
        Ok(())
    }

    // Never replace an unreadable or unvisited preset with the all-off fallback.
    pub fn save_draft(&self) -> Result<()> {
        if self.dirty.get() {
            let (_, colors) = self.export_frame()?;
            crate::devices::put_file(RAM_FILE, &led_pages::encode(&colors))?;
            self.dirty.set(false);
        }
        Ok(())
    }

    /// The SAVE_APPLY remap (led_pages::SAVE): write the preset, back it up,
    /// then run the guarded apply worker exactly like the pre-port page.
    pub fn save(&self, root: HWND) {
        if self.ram_apply.borrow().is_some() {
            self.set_text(1, "The previous RAM lighting request is still running.");
            return;
        }
        let Ok((selection, colors)) = self.export_frame() else {
            self.set_text(1, "Could not read the LED editor.");
            return;
        };
        let previous = crate::profile_path().ok()
            .and_then(|path| std::fs::read_to_string(path.with_file_name(RAM_FILE)).ok())
            .and_then(|value| led_pages::parse_colors(&value, true).ok());
        let requested = slots_to_apply(previous.as_deref(), &colors, selection);
        let frame = colors;
        let saved = crate::devices::put_file(RAM_FILE, &led_pages::encode(&frame))
            .and_then(|()| profile_backup::save_section(profile_backup::Section::RamLighting));
        if let Err(error) = saved {
            crate::settings::log("ram", &format!("save: write failed: {error}"));
            self.set_text(1, &format!("Could not save lighting: {error}"));
            return;
        }
        self.dirty.set(false);
        super::confirm_saved(root, led_pages::RAM);
        let preview_worker = self.ram_preview.take();
        let (send, receive) = mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("redline-ram-lighting".into())
            .spawn(move || {
                if let Some(worker) = preview_worker {
                    let _ = worker.join();
                }
                let _ = send.send(
                    ram_hardware::apply(&frame, requested)
                        .map_err(|error| error.to_string()),
                );
            });
        if worker.is_ok() {
            self.ram_apply.replace(Some(receive));
            self.set_text(1, "RAM preset saved. Applying lighting…");
            unsafe { SetTimer(self.dashboard, TIMER, 180, None) };
        } else {
            self.set_text(1, "RAM preset saved. Could not start the lighting task.");
        }
    }

    /// The picker lives in the host; its callbacks keep their own module
    /// handle so they never borrow the bridge (which outlives them anyway).
    fn open_picker(&self, root: HWND) {
        self.tick();
        if self.ram_apply.borrow().is_some() {
            self.set_text(1, "Applying RAM lighting. Choose a color when it finishes.");
            return;
        }
        let Ok((selection, colors)) = self.export_frame() else {
            self.set_text(1, "Could not read the RAM color selection.");
            return;
        };
        let Ok(original) = <[Color; 24]>::try_from(colors) else { return };
        if selection == 0 {
            self.set_text(1, "Select one or more RAM LEDs first.");
            return;
        }
        let selected_color = original[selection.trailing_zeros() as usize];
        super::set_text(self.swatch, &crate::format_color(Some(selected_color)));
        let send = {
            match preview::start(self.ram_preview.take(), self.dashboard) {
                Ok((send, worker)) => {
                    self.ram_preview.replace(Some(worker));
                    Some(send)
                }
                Err(error) => {
                    crate::settings::log("ram", &format!("Could not start live preview. {error}"));
                    self.preview_unavailable();
                    None
                }
            }
        };
        let dirty = Rc::clone(&self.dirty);
        let live = send.clone();
        let dashboard = self.dashboard;
        let swatch = self.swatch;
        let handle = self.handle;
        // Both callbacks need the module handle; Rc is not Copy.
        let Ok(picker) = Device::Ram.module() else { return };
        let preview_picker = Rc::new(picker);
        let finish_picker = Rc::clone(&preview_picker);
        color_picker::open(root, swatch, "LED color", color_picker::Callbacks {
            preview: Box::new(move |color| {
                let _ = preview_with(&preview_picker, handle, color);
                preview_ram(live.as_ref(), &picker_frame(original, selection, Some(color)), selection);
                unsafe {
                    RedrawWindow(
                        dashboard,
                        null(),
                        null_mut(),
                        RDW_INVALIDATE | RDW_ALLCHILDREN,
                    )
                };
            }),
            finish: Box::new(move |choice| {
                let frame = picker_frame(original, selection, choice);
                if let Err(error) = import_with(&finish_picker, handle, &frame) {
                    crate::settings::log("ram", &format!("Could not commit the RAM color selection. {error}"));
                    return;
                }
                if frame != original { dirty.set(true); }
                preview_ram(send.as_ref(), &frame, selection);
                unsafe {
                    RedrawWindow(
                        dashboard,
                        null(),
                        null_mut(),
                        RDW_INVALIDATE | RDW_ALLCHILDREN,
                    )
                };
            }),
        });
    }

    /// op 26 — begin a marquee drag at dashboard coordinates.
    pub fn pointer_down(&self, w: WPARAM, l: LPARAM) -> bool {
        let percent = super::panels::scale::percent(self.dashboard);
        let mut input = self.base();
        input.extend_from_slice(&(percent as i32).to_le_bytes());
        input.push(u8::from(w & 8 != 0)); // MK_CONTROL
        input.extend_from_slice(&(i32::from(l as i16)).to_le_bytes());
        input.extend_from_slice(&(i32::from((l >> 16) as i16)).to_le_bytes());
        let mut output = [0u8; 1];
        self.call(26, &input, &mut output).is_ok() && output[0] != 0
    }

    /// op 27 — update/finish the drag; 1 while a drag is active.
    pub fn pointer_move(&self, l: LPARAM, finished: bool) -> bool {
        let percent = super::panels::scale::percent(self.dashboard);
        let mut input = self.base();
        input.extend_from_slice(&(percent as i32).to_le_bytes());
        input.extend_from_slice(&(i32::from(l as i16)).to_le_bytes());
        input.extend_from_slice(&(i32::from((l >> 16) as i16)).to_le_bytes());
        input.push(u8::from(finished));
        let mut output = [0u8; 1];
        self.call(27, &input, &mut output).is_ok() && output[0] != 0
    }

    /// op 28 — drop the marquee (capture lost or page hidden).
    pub fn cancel_drag(&self) {
        let _ = self.call(28, &self.base(), &mut []);
    }

    /// op 30 — paint the active marquee after the host page paint.
    pub fn paint_marquee(&self, dc: u64) {
        let mut input = self.base();
        input.extend_from_slice(&dc.to_le_bytes());
        let _ = self.call(30, &input, &mut []);
    }

    /// op 19 — dashboard client size changed (panels::scale relayouts the
    /// captured page children; the module keeps no resize work).
    pub fn resize(&self, width: i32, height: i32) {
        let mut input = self.base();
        input.extend_from_slice(&width.to_le_bytes());
        input.extend_from_slice(&height.to_le_bytes());
        let _ = self.call(19, &input, &mut []);
    }

    /// Poll the apply worker (host-owned 180 ms timer) exactly like the
    /// pre-port page tick did.
    pub fn tick(&self) {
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
                Ok(count) => self.set_text(1, &format!("RAM lighting applied to {count} DIMMs.")),
                Err(error) => self.set_text(1, &format!("RAM preset saved. {error}")),
            }
        }
    }

    pub fn preview_unavailable(&self) {
        self.set_text(1, "Live RAM preview unavailable. Check the RAM driver or see Logs.");
    }

    pub fn set_text(&self, slot: u8, text: &str) {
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
        let _ = self.call(20, &self.base(), &mut []);
    }
}

// ---------------------------------------------------------------------------
// Picker-callback helpers (own module handle, no bridge borrow).
// ---------------------------------------------------------------------------

fn slots_to_apply(previous: Option<&[Color]>, frame: &[Color], selection: u32) -> [bool; 4] {
    if let Some(previous) = previous {
        let changed = std::array::from_fn(|slot| {
            let range = slot * 6..slot * 6 + 6;
            previous.get(range.clone()) != frame.get(range)
        });
        if changed.contains(&true) {
            return changed;
        }
    }
    if selection == 0 {
        [true; 4]
    } else {
        std::array::from_fn(|slot| selection & (0x3f << (slot * 6)) != 0)
    }
}

#[test]
fn ram_saves_apply_changed_slots_and_can_retry_the_selection() {
    let before = [[0; 3]; 24];
    let mut edited = before;
    edited[12] = [1, 2, 3];
    assert_eq!(slots_to_apply(Some(&before), &edited, 0x00ff_ffff), [false, false, true, false]);
    assert_eq!(slots_to_apply(Some(&edited), &edited, 1 << 18), [false, false, false, true]);
    assert_eq!(slots_to_apply(Some(&edited), &edited, 0), [true; 4]);
    assert_eq!(slots_to_apply(None, &edited, 1 << 12), [false, false, true, false]);
}

fn reply_frame(output: &[u8]) -> (u32, Vec<Color>) {
    let mask = u32::from_le_bytes(output[..4].try_into().unwrap()) & 0x00ff_ffff;
    let colors = output[4..]
        .chunks_exact(3)
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    (mask, colors)
}

fn import_with(module: &Module, handle: u64, frame: &[[u8; 3]; 24]) -> Result<(u32, Vec<Color>)> {
    let mut input = handle.to_le_bytes().to_vec();
    input.extend_from_slice(frame.as_flattened());
    let mut output = vec![0u8; 76];
    if module.call(24, &input, &mut output)? != 76 {
        return Err("The RAM module returned an unexpected frame.".into());
    }
    Ok(reply_frame(&output))
}

fn preview_with(module: &Module, handle: u64, color: Color) -> Result<()> {
    let mut input = handle.to_le_bytes().to_vec();
    input.push(1);
    input.extend_from_slice(&color);
    let mut output = [0u8; 76];
    module.call(29, &input, &mut output)?;
    Ok(())
}

fn picker_frame(mut original: [Color; 24], selection: u32, choice: Option<Color>) -> [Color; 24] {
    if let Some(color) = choice {
        for (index, pixel) in original.iter_mut().enumerate() {
            if selection & (1 << index) != 0 {
                *pixel = color;
            }
        }
    }
    original
}

#[test]
fn picker_preview_and_cancel_preserve_leds_outside_the_selection() {
    let original = [[255, 0, 0]; 24];
    let selected = 0x3f;
    let preview = picker_frame(original, selected, Some([0, 0, 255]));
    assert_eq!(preview[..6], [[0, 0, 255]; 6]);
    assert_eq!(preview[6..], original[6..]);
    assert_eq!(picker_frame(original, selected, None), original);
}

fn preview_ram(send: Option<&mpsc::Sender<preview::Frame>>, frame: &[[u8; 3]; 24], mask: u32) {
    let Some(send) = send else { return };
    let slots = std::array::from_fn(|slot| mask & (0x3f << (slot * 6)) != 0);
    if slots.contains(&true) {
        let _ = send.send(preview::Frame { slots, colors: *frame });
    }
}
