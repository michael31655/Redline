# 04_FEATURE_BEHAVIOR.md

Astra adds an explicitly opt-in wireless mic LED test. Firmware owns the
button by default. Software control starts muted, uses only the matching
wireless capture endpoint and never starts from a saved profile. Follow
[the acceptance checklist](../audits/15-astra.md#wireless-microphone).
The security pass passed 140 enabled tests and the headset changes passed
143. Six opt-in checks stayed skipped. These are offline results.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

Feature behavior reference. The Cooling and Mobo Lighting sections reflect `qwen-modular`. The remaining file and line references come from the earlier `qwen-test` design sweep.

## Cooling

- The page selects the detected controller without a device dropdown.
- Commander owns the hardware session in `hardware/commander`. The host stores
  plans and can fall back to native controls. **Save and apply** starts or updates
  control in one click. **Use firmware** cancels automatic takeover for the current run.
- The saved, matching plan applies on launch without opening the editor. The 35%
  plan passed Windows Restart. The page refreshes telemetry while visible.
- The AIO DLL supplies model and LED layout. The shared Commander session sends
  pump frames for the current cooler. A missing module must keep its hardware path
  inactive. [Current evidence](../modular/PROGRESS.md#validation-log)

## Mobo Lighting

- The Aura DLL owns hardware operations. The host owns the editor and its normal
  profile lifecycle. The page edits runtime colors. The former firmware-logo
  save action was removed. Redline attempts dark-boot setup on verified
  firmware. [Observed behavior](../modular/MODULE_GUIDE.md#motherboard-module).
- Use **Connected** only when topology reports an attached device. Ambiguous
  occupancy shows **Unknown**. Physical header isolation remains a live test.

## RAM Lighting (D16 — the page lives in `RedlineRam.dll`)

- The DLL owns the whole page: 4 DIMM cards × 6 LEDs, marquee drag, Select all +
  DIMM group buttons, Choose color, the SMBIOS scan (op 3) and the SMBus write
  (op 1). The host bridge (`src/window/ram_bridge.rs`) keeps only shared
  infrastructure: color picker, apply worker thread, `ram-leds.txt` (format
  unchanged) and the SAVE_APPLY remap. `led_pages.rs` is now pump-only.
- **No native fallback**: a missing `RedlineRam.dll` leaves the page inert.
- The installed PawnIO driver rejects standard-session accesses. The
  current build runs RAM preview and apply in one process with direct calls and
  leaves the iCUE/Aura guard in the host. [RAM audit](../modular/RAM_MODULE_REPORT.md).

## Keyboard (`src/window/panels.rs`, `panels/macros.rs`, `led_pages/`)

- "Keyboard lighting" entry: REMOVED per user decision (KB-002, 2026-12-14) — button id 174
  and the `KEYBOARD_LIGHTING` page are gone; per-key editing stays on the keyboard page.
- Key color picker: `PICK_KEY_COLOR` = 412, canonical 140×46 at `[27,117,140,46]`
  (`panels.rs`; action row sits on `TAB_ROW_Y`); KB-001 geometry defect fixed (header
  stack shifted up 12px); key-grid card top 187 since UI-STD-004. Empty-state chip
  consistency per UI-STD-002 (spec: 01 §7).
- Macros: record/replay in `panels/macros.rs` (entry :835); repeat-flag validation :1150;
  backward compatibility pinned by test `repeat_flag_preserves_backward_compatibility`
  (MAC-001).

## Mouse (`src/window/panels/naga.rs`)

- Sub-tabs: DPI (420), Hot Keys (421), Lighting, Mousepad; mouse nav id 104 (page panel is
  created lazily — capture it with `-NavId 104` first).
- App profile combo (id 461): REMOVED per APP-001 (2026-12-14). Manual binding-profile
  switching is gone; game profiles still pin the active slot (`game_profiles.rs` validates
  1..=APP_PROFILES). Do not re-add a selector: the 710px content viewport
  (`panels::CONTENT_WIDTHS`) leaves no room right of the tab row.
- Layout contract after UI-STD-004 + follow-ups: cards at x=25 in viewport coords (the
  paint DC is already viewport-relative — never add `SIDEBAR_WIDTH`); card top 187;
  map-view combo + "Detected inputs" row 229..259; photo `MOUSE_TOP` 269 (269..521);
  five callout rows base 274 (274..488); card bottom 527.
- Bindings persist to `naga-buttons.txt`; raw input (mouse usage 2 / keyboard usage 6) is
  routed only to the Naga remap path (`is_naga`, VID_1532&PID_0067), never to the keyboard
  page (DEC-003).

## Headset / audio (`src/window/headset.rs`, `headset/{audio,spatial,eq}`)

- Windows Sonic toggle: `WINDOWS_SONIC` = 594 (~787); state handling ~1011–1026 (AUD-001).
  The button label carries the state ("Turn on/off Windows Sonic"); the adjacent status label
  stays empty for Off/Sonic (2026-12-14 user request) and only describes edge states (other
  format active, Windows Settings build, no device). AUDIO left card `[247, 187, 343, 301]`
  covers the Spatial section (was 245 — button stuck out 6px below the box).
- EQ and spatial sub-pages hang off `headset::AUDIO/LIGHTING/EQ` command IDs.

## Tray (`src/window/background.rs`)

- Close to Tray hides the editor only when enabled and icon registration succeeds.
- Icon: `Shell_NotifyIconW` (`TRAY_CALLBACK` = `WM_APP+8` carries the mouse message). Left
  click / double click → `show()` (restore + foreground). Right click → `show_menu()` at
  `GetCursorPos`, flipped inside `SPI_GETWORKAREA` so the menu never leaves the work area.
- The context menu is a **custom owner-drawn popup window**, not the system menu: class
  `RedlineTrayMenu`, `WS_POPUP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`, created lazily by
  `menu_window()` and reused; hidden on dismiss (`WM_KILLFOCUS`, `VK_ESCAPE`, item click)
  and by `show()`. `WM_ERASEBKGND` returns 1 (paint owns the background).
- Geometry contract (logical pixels; TRAY-004, shrunk ~30% 2026-12-14): `MENU_WIDTH` 129, `MENU_ITEM_HEIGHT` 22,
  `MENU_PADDING` 4 → window 129×52. Paint arrays are `[x, y, width, height]` for
  `appearance::rect` / `appearance::draw_text` — never LTRB (root cause of the 2026-12-14
  clipping bug). Card: `rounded(..., BACKGROUND, OUTLINE, 10)`; hover band:
  `rounded(rect(item), ACTION_SECONDARY, None, 8)`; text `DT_CENTER | DT_VCENTER |
  DT_SINGLELINE`. Font: embedded Oxanium-Bold TTF via `AddFontMemResourceEx`, fallback
  Bahnschrift, `CreateFontW(-11, ..., 700, ...)`.
- Items are exactly two (`MENU_ITEMS`): "Open Redline" (`OPEN` = 1) and "Exit Redline"
  (`QUIT` = 3) — TRAY-002. Hit test: y is the **signed HIWORD** of lParam — the LOWORD is x;
  reading it as y was the 2026-12-15 wrong-item/no-op click bug. `WM_MOUSEMOVE` sets hover and
  `WM_LBUTTONUP` dispatches from the click's own coordinates (never the last hover), hides the
  menu and runs the item; `TrackMouseEvent`/`WM_MOUSELEAVE` (constant defined locally; absent
  from `windows-sys`) clear hover on exit.

## Hardware backends (`hardware/`)

- `hardware/{aio,aura,commander,firefly,keyboard,ram}` + `hardware/backend.rs`. Loaded
  on demand by absolute path; missing DLL must degrade the page gracefully, never crash
  (RAM is the exception by design: D16 leaves its page inert).
