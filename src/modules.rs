//! Host-side module infrastructure for the modular plan
//! (`docs/modular/CONTRACT.md` §§7–9, decision D1/D3 in PROGRESS.md).
//!
//! Wired into the UI by task 4: `window.rs` nav, system pages and the system
//! tab row, and `appearance.rs` nav glyphs read these tables instead of local
//! literals. The id-reservation and theme mirrors below remain pinned by unit
//! tests for the upcoming module UI work.

use crate::hardware::Device;
use crate::window::appearance;
use std::ops::RangeInclusive;

/// Page id ↔ device gating mirroring `window::system_pages()` (window.rs:249-256).
pub(crate) const SYSTEM_PAGES: [(usize, Device); 4] = [
    (106, Device::Aura),    // LIGHTING
    (179, Device::Pump),    // led_pages::PUMP
    (178, Device::Ram),     // led_pages::RAM
    (173, Device::Cooling), // COOLING
];

/// Top-nav entries mirroring `window::navigation()` (window.rs:276-284):
/// label, page id, visibility gate.
pub(crate) const NAV: [(&str, usize, NavGate); 5] = [
    ("System", 106, NavGate::System),
    ("Keyboard", 103, NavGate::Keyboard),
    ("Mouse", 104, NavGate::MouseOrMousepad),
    ("Headset", 107, NavGate::Headset),
    ("Macros", 105, NavGate::Always),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NavGate {
    System,
    Keyboard,
    MouseOrMousepad,
    Headset,
    Always,
}

impl NavGate {
    pub(crate) fn visible(self) -> bool {
        match self {
            NavGate::System => SYSTEM_PAGES.iter().any(|&(_, device)| device.enabled()),
            NavGate::Keyboard => Device::Keyboard.enabled(),
            NavGate::MouseOrMousepad => Device::Mouse.enabled() || Device::Firefly.enabled(),
            NavGate::Headset => Device::Headset.enabled(),
            NavGate::Always => true,
        }
    }
}

/// System tab row mirroring window.rs:1112-1129: label, tab id, target page.
/// "Mobo Lighting" (176) redirects to the Lighting page (106); the other tabs
/// are their own pages.
pub(crate) const SYSTEM_TABS: [(&str, usize, usize); 4] = [
    ("Mobo Lighting", 176, 106),
    ("Pump lighting", 179, 179),
    ("RAM lighting", 178, 178),
    ("Cooling", 173, 173),
];

/// Tab-row geometry mirroring window.rs:1125-1128 and appearance::TAB_ROW_Y.
pub(crate) const SYSTEM_TAB_Y: i32 = 117;
pub(crate) const SYSTEM_TAB_WIDTH: i32 = 140;
pub(crate) const SYSTEM_TAB_GAP: i32 = 8;

/// Nav glyphs mirroring `appearance::nav_icon` (appearance.rs:484-489):
/// page id → Segoe Fluent Icons codepoint (MDL2 fallback at draw time).
/// Lighting (106) and Headset (107) draw custom icons instead.
pub(crate) const NAV_GLYPHS: [(usize, &str); 3] = [
    (103, "\u{e92e}"),
    (104, "\u{e962}"),
    (105, "\u{e945}"),
];

/// Reserved id ranges for modules (CONTRACT §7, decision D3). Host usage at
/// the time of writing is pinned by `HOST_WM_APP_USED` / `HOST_TIMERS_USED`.
pub(crate) const MODULE_WM_APP: RangeInclusive<u32> = 0x0100..=0x07FF;
pub(crate) const MODULE_TIMERS: RangeInclusive<usize> = 0x4900..=0x49FF;
pub(crate) const HOST_WM_APP_USED: [u32; 9] = [1, 8, 9, 10, 11, 18, 19, 20, 46];
pub(crate) const HOST_TIMERS_USED: [usize; 8] = [1, 944, 945, 949, 950, 0x4741, 0x4853, 0x5247];

/// Theme tokens re-exported for module UI work (CONTRACT §9). Values live in
/// `src/window/appearance.rs`; the tests below pin them against this export.
#[derive(Clone, Copy)]
pub(crate) struct Theme {
    pub background: u32,
    pub field: u32,
    pub text: u32,
    pub sidebar: u32,
    pub surface: u32,
    pub outline: u32,
    pub muted: u32,
    pub accent: u32,
    pub cut_button: i32,
    pub cut_nav: i32,
    pub cut_card: i32,
    pub button_edge_width: i32,
    pub tab_row_y: i32,
    pub tab_content_gap: i32,
}

pub(crate) fn theme() -> Theme {
    Theme {
        background: appearance::BACKGROUND,
        field: appearance::FIELD,
        text: appearance::TEXT,
        sidebar: appearance::SIDEBAR,
        surface: appearance::SURFACE,
        outline: appearance::OUTLINE,
        muted: appearance::MUTED,
        accent: appearance::ACCENT,
        cut_button: appearance::CUT_BUTTON,
        cut_nav: appearance::CUT_NAV,
        cut_card: appearance::CUT_CARD,
        button_edge_width: appearance::BUTTON_EDGE_WIDTH,
        tab_row_y: appearance::TAB_ROW_Y,
        tab_content_gap: appearance::TAB_CONTENT_GAP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Under `cargo test` no Hardware\catalog-v1 sits next to the test exe, so
    // every device is enabled (Selection::at, hardware.rs:102-118). The gates
    // must therefore all be visible, in nav order.
    #[test]
    fn nav_mirror_matches_window_order_labels_and_gates() {
        let labels: Vec<&str> = NAV.iter().map(|&(label, _, _)| label).collect();
        assert_eq!(labels, ["System", "Keyboard", "Mouse", "Headset", "Macros"]);
        let pages: Vec<usize> = NAV.iter().map(|&(_, page, _)| page).collect();
        assert_eq!(pages, [106, 103, 104, 107, 105]);
        for &(_, _, gate) in &NAV {
            assert!(gate.visible(), "{gate:?} must show while all devices are enabled");
        }
    }

    #[test]
    fn system_pages_mirror_window_gating() {
        assert_eq!(
            SYSTEM_PAGES,
            [(106, Device::Aura), (179, Device::Pump), (178, Device::Ram), (173, Device::Cooling)]
        );
        // Cross-check the two ids that live in another module's constants.
        assert_eq!(SYSTEM_PAGES[1].0, crate::window::led_pages::PUMP);
        assert_eq!(SYSTEM_PAGES[2].0, crate::window::led_pages::RAM);
    }

    #[test]
    fn system_tabs_mirror_row_geometry_and_targets() {
        assert_eq!(
            SYSTEM_TABS,
            [
                ("Mobo Lighting", 176, 106),
                ("Pump lighting", 179, 179),
                ("RAM lighting", 178, 178),
                ("Cooling", 173, 173),
            ]
        );
        assert_eq!(SYSTEM_TAB_Y, appearance::TAB_ROW_Y);
        assert_eq!((SYSTEM_TAB_WIDTH, SYSTEM_TAB_GAP), (140, 8));
    }

    #[test]
    fn nav_glyphs_mirror_appearance_nav_icon() {
        assert_eq!(NAV_GLYPHS, [(103, "\u{e92e}"), (104, "\u{e962}"), (105, "\u{e945}")]);
    }

    #[test]
    fn module_id_ranges_stay_disjoint_from_host_usage() {
        for id in HOST_WM_APP_USED {
            assert!(!MODULE_WM_APP.contains(&id), "WM_APP +{id} overlaps the module range");
        }
        for id in HOST_TIMERS_USED {
            assert!(!MODULE_TIMERS.contains(&id), "timer {id:#x} overlaps the module range");
        }
    }

    #[test]
    fn theme_export_matches_appearance_constants() {
        let theme = theme();
        assert_eq!(theme.background, appearance::rgb(0, 0, 0));
        assert_eq!(theme.field, appearance::rgb(24, 24, 24));
        assert_eq!(theme.text, appearance::rgb(245, 245, 245));
        assert_eq!(theme.sidebar, appearance::rgb(8, 8, 8));
        assert_eq!(theme.surface, appearance::rgb(13, 13, 13));
        assert_eq!(theme.outline, appearance::rgb(40, 40, 40));
        assert_eq!(theme.muted, appearance::rgb(169, 169, 169));
        assert_eq!(theme.accent, appearance::rgb(255, 83, 92));
        assert_eq!((theme.cut_button, theme.cut_nav, theme.cut_card), (7, 10, 12));
        assert_eq!(theme.button_edge_width, 2);
        assert_eq!((theme.tab_row_y, theme.tab_content_gap), (117, 24));
    }
}