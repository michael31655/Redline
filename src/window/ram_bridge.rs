use super::{color_picker, led_pages, profile_backup};
use crate::{
    hardware::{ram, Module},
    Color, Result,
};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
    rc::Rc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    Graphics::Gdi::{RedrawWindow, RDW_ALLCHILDREN, RDW_INVALIDATE},
    System::SystemServices::MK_CONTROL,
    UI::{
        Controls::{DRAWITEMSTRUCT, ODT_BUTTON},
        WindowsAndMessaging::{GetDlgItem, GetParent, WM_APP},
    },
};

const RAM_FILE: &str = "ram-leds.txt";

mod live;
pub(super) use live::{poll, restore, TIMER};
use live::{enqueue, Request, STATUS};

pub const POINTER_DOWN: u32 = WM_APP + 0x100;

pub struct Bridge {
    module: Rc<Module>,
    handle: u64,
    page_id: u32,
    dashboard: HWND,
    dirty: Rc<Cell<bool>>,
}

impl Bridge {
    pub fn new(dashboard: HWND) -> Option<Self> {
        let bridge = Self::create(dashboard)?;
        bridge.seed();
        Some(bridge)
    }

    fn create(dashboard: HWND) -> Option<Self> {
        let module = Rc::new(ram::open().ok()?);
        let page_id = led_pages::RAM as u32;
        let mut input = (dashboard as u64).to_le_bytes().to_vec();
        input.extend_from_slice(&1u32.to_le_bytes());
        input.push(0);
        let mut output = [0u8; 8];
        if module.call(15, &input, &mut output).ok()? != 8 {
            return None;
        }
        let handle = u64::from_le_bytes(output);
        if handle == 0 {
            return None;
        }
        for id in 0x1040..=0x105D {
            super::fields::install(unsafe { GetDlgItem(dashboard, id) }, "BUTTON", 0);
        }
        Some(Self {
            module,
            handle,
            page_id,
            dashboard,
            dirty: Rc::default(),
        })
    }

    fn call(&self, operation: u32, input: &[u8], output: &mut [u8]) -> Result<usize> {
        self.module.call(operation, input, output)
    }

    fn base(&self) -> Vec<u8> {
        self.handle.to_le_bytes().to_vec()
    }

    pub fn owns_command(&self, id: u16) -> bool {
        (0x1040..=0x105D).contains(&id)
    }

    fn seed(&self) {
        let Ok(path) = crate::profile_path() else { return };
        let Ok(value) = crate::settings::read_setting(path.with_file_name(RAM_FILE)) else { return };
        let Ok(colors) = led_pages::parse_colors(&value, true) else { return };
        let mut frame = [[0u8; 3]; 24];
        for (slot, color) in frame.iter_mut().zip(colors) {
            *slot = color;
        }
        let _ = self.import_frame(&frame);
    }

    fn export_frame(&self) -> Result<(u32, Frame)> {
        read_frame(&self.module, 23, &self.handle.to_le_bytes())
    }

    fn import_frame(&self, frame: &Frame) -> Result<()> {
        import_with(&self.module, self.handle, frame)
    }

    pub fn update_inventory(&self) {
        if let Some(slots) = ram::inventory() {
            let _ = self.deliver_inventory(slots);
        }
    }

    fn deliver_inventory(&self, slots: Option<[u8; 4]>) -> Result<()> {
        let mut input = self.base();
        if let Some(slots) = slots {
            input.extend(slots);
        }
        self.call(17, &input, &mut [])?;
        Ok(())
    }

    pub fn show(&self, visible: bool) {
        let mut input = self.base();
        input.extend_from_slice(&self.page_id.to_le_bytes());
        input.push(u8::from(visible));
        let _ = self.call(16, &input, &mut []);
        if visible {
            self.update_inventory();
            if crate::admin::active() {
                STATUS.with_borrow(|text| self.set_text(1, text));
            } else {
                self.set_text(1, ram::PRESET_ONLY);
            }
        }
    }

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

    pub fn save_draft(&self) -> Result<()> {
        if self.dirty.get() {
            let (_, colors) = self.export_frame()?;
            crate::devices::put_file(RAM_FILE, &led_pages::encode(&colors))?;
            self.dirty.set(false);
        }
        Ok(())
    }

    pub fn save(&self, root: HWND) {
        let Ok((_, frame)) = self.export_frame() else {
            self.set_text(1, "Could not read the LED editor.");
            return;
        };
        let saved = crate::devices::put_file(RAM_FILE, &led_pages::encode(&frame))
            .and_then(|()| profile_backup::save_section(profile_backup::Section::RamLighting));
        if let Err(error) = saved {
            crate::settings::log("ram", &format!("save: write failed: {error}"));
            self.set_text(1, &format!("Could not save lighting: {error}"));
            return;
        }
        self.dirty.set(false);
        if crate::admin::active() {
            enqueue(root, Request { colors: frame, slots: 15, save: Some(super::save_revision()) });
        } else {
            super::confirm_saved(root, led_pages::RAM);
            self.set_text(1, "Saved locally. RAM LEDs are unchanged.");
        }
    }

    fn open_picker(&self, root: HWND) {
        let Ok((selection, original)) = self.export_frame() else {
            self.set_text(1, "Could not read the RAM color selection.");
            return;
        };
        if selection == 0 {
            self.set_text(1, "Select one or more RAM LEDs first.");
            return;
        }
        let selected_color = original[selection.trailing_zeros() as usize];
        let dirty = Rc::clone(&self.dirty);
        let dashboard = self.dashboard;
        let handle = self.handle;
        let previewed = Rc::new(Cell::new(false));
        let replay = Rc::clone(&previewed);
        let preview_picker = Rc::clone(&self.module);
        let finish_picker = Rc::clone(&preview_picker);
        color_picker::open_color(root, selected_color, "LED color", color_picker::Callbacks {
            preview: Box::new(move |color| {
                let expected = picker_frame(original, selection, Some(color));
                if preview_with(&preview_picker, handle, color, selection, &expected).is_ok()
                    && crate::admin::active()
                {
                    previewed.set(true);
                    enqueue(root, Request::selection(expected, selection));
                }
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
                if crate::admin::active() && (replay.get() || frame != original) {
                    enqueue(root, Request::selection(frame, selection));
                }
                if frame != original {
                    dirty.set(true);
                    super::edited(root);
                }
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

    pub fn pointer_down(&self, w: WPARAM, l: LPARAM) -> bool {
        let percent = super::panels::scale::percent(self.dashboard);
        let mut input = self.base();
        input.extend_from_slice(&percent.to_le_bytes());
        input.push((w & MK_CONTROL as WPARAM) as u8);
        input.extend_from_slice(&(i32::from(l as i16)).to_le_bytes());
        input.extend_from_slice(&(i32::from((l >> 16) as i16)).to_le_bytes());
        let mut output = [0u8; 1];
        self.call(26, &input, &mut output).is_ok() && output[0] != 0
    }

    pub fn pointer_move(&self, l: LPARAM, finished: bool) -> bool {
        let percent = super::panels::scale::percent(self.dashboard);
        let mut input = self.base();
        input.extend_from_slice(&percent.to_le_bytes());
        input.extend_from_slice(&(i32::from(l as i16)).to_le_bytes());
        input.extend_from_slice(&(i32::from((l >> 16) as i16)).to_le_bytes());
        input.push(u8::from(finished));
        let mut output = [0u8; 1];
        self.call(27, &input, &mut output).is_ok() && output[0] != 0
    }

    pub fn cancel_drag(&self) {
        let _ = self.call(28, &self.base(), &mut []);
    }

    pub fn paint_marquee(&self, dc: u64) {
        let mut input = self.base();
        input.extend_from_slice(&dc.to_le_bytes());
        let _ = self.call(30, &input, &mut []);
    }

    pub fn resize(&self, width: i32, height: i32) {
        let mut input = self.base();
        input.extend_from_slice(&width.to_le_bytes());
        input.extend_from_slice(&height.to_le_bytes());
        let _ = self.call(19, &input, &mut []);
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


type Frame = [Color; 24];

fn reply_frame(output: &[u8]) -> Result<(u32, Frame)> {
    let [a, b, c, 0, data @ ..] = output else {
        return Err("The RAM module returned an invalid LED selection.".into());
    };
    let colors = data.as_chunks::<3>();
    let frame = <&Frame>::try_from(colors.0).ok().filter(|_| colors.1.is_empty())
        .ok_or("The RAM module returned an unexpected frame.")?;
    Ok((u32::from_le_bytes([*a, *b, *c, 0]), *frame))
}

fn read_frame(module: &Module, op: u32, input: &[u8]) -> Result<(u32, Frame)> {
    let mut output = [0u8; 76];
    if module.call(op, input, &mut output)? != output.len() {
        return Err("The RAM module returned an unexpected frame.".into());
    }
    reply_frame(&output)
}

fn import_with(module: &Module, handle: u64, frame: &Frame) -> Result<()> {
    let mut input = [0; 80];
    input[..8].copy_from_slice(&handle.to_le_bytes());
    input[8..].copy_from_slice(frame.as_flattened());
    if read_frame(module, 24, &input)?.1 != *frame {
        return Err("RAM editor did not confirm the requested colors.".into());
    }
    Ok(())
}

fn preview_with(module: &Module, handle: u64, color: Color, selection: u32, expected: &Frame) -> Result<()> {
    let mut input = [0; 12];
    input[..8].copy_from_slice(&handle.to_le_bytes());
    input[8] = 1;
    input[9..].copy_from_slice(&color);
    if read_frame(module, 29, &input)? != (selection, *expected) {
        return Err("RAM preview changed the selection or colors.".into());
    }
    Ok(())
}

#[test]
fn ram_frames_require_exact_length_and_only_24_selection_bits() {
    let mut bytes = [0u8; 79];
    bytes[..4].copy_from_slice(&0x0080_0001u32.to_le_bytes());
    bytes[4..7].copy_from_slice(&[1, 2, 3]);
    bytes[73..76].copy_from_slice(&[4, 5, 6]);
    for size in 0..=bytes.len() {
        assert_eq!(reply_frame(&bytes[..size]).is_ok(), size == 76);
    }
    let (mask, frame) = reply_frame(&bytes[..76]).unwrap();
    assert_eq!(mask, 0x0080_0001);
    assert_eq!((frame[0], frame[23]), ([1, 2, 3], [4, 5, 6]));
    for high in 1..=255 {
        bytes[3] = high;
        assert!(reply_frame(&bytes[..76]).is_err());
    }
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

#[cfg(test)]
pub(crate) fn check_ram_only() {
    use super::panels::{scale, SIDEBAR_WIDTH};
    use windows_sys::Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::MapWindowPoints,
        System::SystemServices::{MK_LBUTTON, MK_SHIFT},
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GetWindowRect, WS_POPUP},
    };

    struct TestPage(HWND);
    impl Drop for TestPage {
        fn drop(&mut self) {
            scale::forget(self.0);
            unsafe { DestroyWindow(self.0) };
            scale::release_fonts();
        }
    }

    let dashboard = unsafe {
        CreateWindowExW(
            0, windows_sys::core::w!("STATIC"), null(), WS_POPUP, 0, 0, 1400, 900,
            null_mut(), null_mut(), null_mut(), null(),
        )
    };
    assert!(!dashboard.is_null());
    let _page = TestPage(dashboard);
    let loaded = || unsafe {
        !windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(
            windows_sys::core::w!("RedlineRam.dll"),
        ).is_null()
    };
    let slot_text = || unsafe {
        let mut text = [0; 64];
        let slot = GetDlgItem(dashboard, 904);
        let length = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(
            slot, text.as_mut_ptr(), text.len() as i32,
        );
        String::from_utf16(&text[..length as usize]).unwrap()
    };
    assert!(!loaded());
    let bridge = Bridge::create(dashboard).unwrap();
    assert!(loaded());
    scale::capture_children(dashboard);
    let center = |index: i32| {
        let mut rect = RECT::default();
        unsafe {
            let led = GetDlgItem(dashboard, 0x1040 + index);
            assert_ne!(GetWindowRect(led, &mut rect), 0);
            let mut point = POINT {
                x: (rect.left + rect.right) / 2,
                y: (rect.top + rect.bottom) / 2,
            };
            MapWindowPoints(null_mut(), dashboard, &mut point, 1);
            ((point.y << 16) | point.x) as LPARAM
        }
    };
    let selected = || bridge.export_frame().unwrap().0;
    assert_eq!(selected(), 0x00ff_ffff);
    let original = std::array::from_fn(|i| [i as u8, 36, 49]);
    bridge.import_frame(&original).unwrap();
    bridge.show(true);
    assert_eq!(slot_text(), "Editable");
    ram::simulate_inventory([2, 1, 3, 0]);
    bridge.update_inventory();
    assert_eq!(slot_text(), "Installed");
    assert_eq!(bridge.export_frame().unwrap().1, original);
    assert!(bridge.deliver_inventory(Some([2, 1, 3, 9])).is_err());
    let plain = MK_LBUTTON as WPARAM;
    let ctrl = (MK_LBUTTON | MK_CONTROL) as WPARAM;
    for percent in [100, 67, 125] {
        scale::layout(dashboard, percent, SIDEBAR_WIDTH, &[]);
        assert_eq!(scale::percent(dashboard), percent);

        assert!(bridge.pointer_down(plain, center(0)));
        assert!(bridge.pointer_move(center(1), true));
        assert_eq!(selected(), 0b11);
        bridge.deliver_inventory(None).unwrap();
        assert_eq!(slot_text(), "Editable");
        bridge.update_inventory();
        assert_eq!(slot_text(), "Installed");
        assert_eq!(selected(), 0b11);
        let mut preview = bridge.base();
        preview.extend([1, 7, 8, 9]);
        let mut result = [0; 76];
        assert_eq!(bridge.call(29, &preview, &mut result).unwrap(), 76);
        let expected = picker_frame(original, 3, Some([7, 8, 9]));
        assert_eq!(reply_frame(&result).unwrap(), (3, expected));
        assert!(preview_with(&bridge.module, bridge.handle, [7, 8, 9], 1, &expected).is_err());
        assert!(preview_with(&bridge.module, bridge.handle, [7, 8, 9], 3, &original).is_err());
        preview_with(&bridge.module, bridge.handle, [7, 8, 9], 3, &expected).unwrap();
        assert_eq!(bridge.export_frame().unwrap().1, original);
        let mut short = [0; 75];
        let mut update = bridge.base();
        update.extend([0; 72]);
        assert!(bridge.call(24, &update, &mut short).is_err());
        assert_eq!(bridge.export_frame().unwrap().1, original);
        bridge.import_frame(&original).unwrap();

        assert!(bridge.pointer_down(ctrl, center(23)));
        assert!(bridge.pointer_move(center(20), false));
        assert_eq!(selected(), 0b11 | (0b1111 << 20), "Ctrl-drag at {percent}%");
        assert!(bridge.pointer_move(center(22), true));
        assert_eq!(selected(), 0b11 | (0b11 << 22));

        assert!(bridge.pointer_down(ctrl, center(0)));
        assert!(bridge.pointer_move(center(0), true));
        assert_eq!(selected(), 0b10 | (0b11 << 22));

        assert!(bridge.pointer_down(ctrl, center(6)));
        assert!(bridge.pointer_move(center(7), false));
        bridge.cancel_drag();
        let at_cancel = selected();
        assert!(!bridge.pointer_move(center(13), true));
        assert_eq!(selected(), at_cancel);

        assert!(bridge.pointer_down(plain | MK_SHIFT as WPARAM, center(12)));
        assert!(bridge.pointer_move(center(14), true));
        assert_eq!(selected(), 0b111 << 12);
    }
    let handle = bridge.handle;
    let retained = Rc::clone(&bridge.module);
    drop(bridge);
    assert!(unsafe { GetDlgItem(dashboard, 0x1040) }.is_null());
    assert!(preview_with(&retained, handle, [1, 2, 3], 1, &original).is_err());
    assert!(loaded());
    drop(retained);
    assert!(!loaded());
    let reopened = Bridge::create(dashboard).unwrap();
    reopened.show(true);
    assert_eq!(slot_text(), "Installed");
    assert_eq!(reopened.export_frame().unwrap().0, 0x00ff_ffff);
    drop(reopened);
    assert!(!loaded());
}
