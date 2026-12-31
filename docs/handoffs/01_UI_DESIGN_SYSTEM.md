# 01_UI_DESIGN_SYSTEM.md

**Save feedback and control copy.** Keep the shared footer visible for two
seconds after success. Clear it on a new edit and discard completion from
an older revision. Focus alone must never count as an edit. Apply this
rule to accepted picker changes and keep preview separate. In Macros use
**Hold to repeat** beside the game field. In Audio show **Windows Sonic**
as the heading, a short action on the button and the detected state below.
The five display states are tested with supplied values. Keep the 140 by
46 logical color button and existing OLED palette across modules.

**Cooling ownership.** Draw fan cards, presets, field labels and history
in `hardware/commander/src/ui.rs` only. Keep the shared Save footer,
scale transform and resize snapshot in the host. With a missing module
show one unavailable card and disable Save. Exercise the actual Fixed %
edit in the [resize fixture](05_TEST_AND_VALIDATION.md#modular-cleanup-checks).

Read headset headings, the wireless label, gauge name and AutoEq choices
from the [selected model](../modular/CONTRACT.md#offline-headset-operations).
Keep generic fallback labels. Disable the preset list if the module supplies
no choices. Selecting a correction edits the draft. Preserve Save and apply
as the deliberate action. Never probe HID while drawing these controls.

See [Astra UI changes](../audits/15-astra.md#editor-pass). Use a separate white
focus ring on selected LED controls. Label every individual LED for assistive
technology. Missing modules must explain the failure and disable their footer.
Global profile export persists accepted drafts without applying hardware.

This is the design baseline. RAM and Commander own some page drawing and
mirror host tokens. Dated geometry and captures describe the builds tested.
Verify current controls and sizes in the source. Defer visual capture until the owner approves desktop testing.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

## Current Astra editor

Keep canvas areas pure black, the navigation rail near black and the current
destination bright crimson with dark text. Use clipped corners, aligned red
header marks and restrained contrast on card edges. Reserve circular geometry
for controls with physical meaning such as LED targets and the color wheel.
Hover follows native mouse enter and leave events. No animation loop or polling.
The prior capture pass predates Astra. Validate this build on a desktop before
signing off. Use the named symbols when dated line references drift.

### Component rules for all new pages

| Element | Rule |
| --- | --- |
| Canvas and header | Start in workspace coordinates. Use the shared title and caption origins and the same 117 px tab line. Keep red accents clear of the title. |
| Diagonal details | Use `accent_strip`, `stripe_coverage` and the actual background color. Preserve solid centers, clean gaps and sharp cut corners. |
| Navigation | Show the active destination immediately. Use a visible focus treatment distinct from hover, pressed, disabled and selected states. |
| Type and descriptions | Use the existing title, section, body, data and muted fonts. Measure the final font. Leave space for dropdown arrows. Keep help in themed hover tips. |
| Cards and iconography | Share logical bounds between paint, controls and hit testing. Draw glyphs in card coordinates. Do not offset the physical GDI origin inside a scaled card. |
| Pickers and edits | Use the common color control below. Numeric entries support a visible caret, first-click replacement, Ctrl+A, paste and keyboard steps. Keep unsaved drafts on refresh. |
| Primary actions | One red Save and apply in the common footer. Show Saved! for two seconds after success only. Keep errors inline. Do not cover feedback with the footer. |
| Device previews | Reflect the current draft and restore on Cancel. Never poll a device from paint. Keep decorative art distinct from clickable mapping controls. |
| Resizing | Work from unscaled design bounds every time. Apply one transform, round dimensions consistently and verify native control bounds against drawn surfaces. |
| Release review | Exercise 704×510, 1204×772, tall and wide layouts, then shrink and grow repeatedly. Check text, focus, keyboard navigation, hover, disabled states and a tray reopen. |

Keep the Naga maps, photo, masks, and pixel rendering in the mouse module.
Both pages use one editor-owned bitmap. No USB calls or DLL loading during
paint. Update the [module contract](../modular/CONTRACT.md#12-naga) when
changing the preview canvas or wire format.

Use the [mouse descriptor](../modular/CONTRACT.md#offline-mouse-operations)
for model captions, DPI range, count choices and initial values. Keep the
slider, text validation and fine drag on the same range. Render only the
chosen rows. The hidden editor fixture also checks a three-stage model.
On missing mouse metadata, route to the pad if installed or show the
unavailable lighting page without a swatch or enabled Save button.

The Naga lighting preview keeps a top-down view. The photographed thumb
legends belong on the grip with wheel and palm logo tinted by the same draft.
Do not add a floating keypad or flat screen-space digits. Hot Keys → Top
controls uses the exact same cached bitmap, 2:3 aspect ratio and live draft
as Lighting, including the molded right rest. Keep the button callouts in
image coordinates. The other three maps use a common
282×232 stage below the selector and recenter when Assignment opens.

## 1. Palette (dark-only — confirmed)

Scope decision: **dark-only**. Evidence: DWM immersive dark mode is forced for every
window (`appearance.rs:330`); every color in the app is dark; the spec's tray requirement
(TRAY-001) mandates a dark background. No light-theme assets or code paths exist.

Semantic roles (all defined in `src/window/appearance.rs`):

| Role | Value | Token | Source |
|------|-------|-------|--------|
| Background.Window | `rgb(0,0,0)` | `BACKGROUND` | appearance.rs:17 |
| Background.Navigation | `rgb(5,5,6)` | `SIDEBAR` | appearance.rs:513 |
| Background.Section (card) | `rgb(13,13,13)` | `SURFACE` | appearance.rs:514 |
| Background.Field / Popup / Tooltip | `rgb(24,24,24)` | `FIELD` | appearance.rs:18 |
| Border.Default | `rgb(40,40,40)` | `OUTLINE` | appearance.rs:515 |
| Text.Primary | `rgb(245,245,245)` | `TEXT` | appearance.rs:19 |
| Text.Secondary | `rgb(169,169,169)` | `MUTED` | appearance.rs:516 |
| Action.Primary (fill) | `rgb(200,30,43)` | `ACTION_PRIMARY` | appearance.rs:406 |
| Action.Primary (hover) | `rgb(219,37,51)` | `ACTION_PRIMARY_HOVER` | appearance.rs |
| Action.Secondary (hover fill / edge) | `rgb(37,29,32)` / `rgb(139,63,72)` | `ACTION_HOVER_*` | appearance.rs |
| Navigation.Selected (ink) | `rgb(14,2,5)` | `NAV_INK` | appearance.rs |
| Action.Primary (pressed) | `rgb(157,17,28)` | `ACTION_PRIMARY_PRESSED` | appearance.rs:407 |
| Action.Secondary (fill) | `rgb(23,23,23)` | `ACTION_SECONDARY` | appearance.rs:413 |
| Action.Secondary (pressed) | `rgb(45,45,45)` | `ACTION_SECONDARY_PRESSED` | appearance.rs:414 |
| Action.Selected (fill / edge / text) | `rgb(52,19,22)` / `rgb(93,42,46)` / `rgb(255,165,172)` | `ACTION_SELECTED_*` | appearance.rs:411,432,444 |
| Action.Destructive (edge) | `rgb(203,34,49)` | `DESTRUCTIVE` | appearance.rs (token block) |
| Navigation.Selected (fill / edge) | `rgb(255,58,74)` / `rgb(255,92,103)` | `NAV_SELECTED_*` | appearance.rs:354,358 |
| Focus.Visible / Accent | `rgb(255,83,92)` | `ACCENT` | appearance.rs:517 |
| Status.Connected (fill / ink) | `rgb(54,16,20)` / `rgb(255,140,148)` | `STATUS_CONNECTED_*` | appearance.rs:764 |
| Status.Neutral (fill / ink) | `rgb(38,38,38)` / `rgb(214,214,214)` | `STATUS_NEUTRAL_*` | appearance.rs:766 |
| ColorButton pressed fill | `rgb(46,27,28)` | `COLOR_PRESSED` | appearance.rs:736 |
| Swatch empty fill / slash / chip edge | `rgb(30,30,30)` / `rgb(113,113,113)` / `rgb(67,67,67)` | `SWATCH_*`, `CHIP_EDGE` | appearance.rs:683,688,745 |

Status.Warning / Status.Error / Status.Success are **not yet consolidated**: cooling sensor
traces use `rgb(255,181,90)` (warn) and `rgb(103,205,255)` (cool) at `hardware/commander/src/ui.rs` in `sensor_color`;
`fields.rs:230` uses `rgb(203,34,49)`. These stay page-local until Phase D documents their
semantic role per usage (do not promote a one-off color to a global token without review).
## 2. Typography

Fonts are created once per thread in `appearance.rs:47 resources()` with embedded private
faces (Oxanium-Bold, Space Grotesk) and Bahnschrift fallbacks.

| Role | Family | Size | Weight | Token (resource field) |
|------|--------|------|--------|------------------------|
| Page title | Oxanium (fallback Bahnschrift) | 37 | 700 | `title` |
| Sidebar brand | Oxanium | 18 | 700 | `brand` |
| Section / card heading, nav label | Oxanium | 15 | 700 | `section` |
| Body, button labels, standard labels | Space Grotesk (fallback Bahnschrift) | 15 | 400 | `body` |
| Muted captions, status text | Space Grotesk | 14 | 400 | `small` |
| Hex / data fields | Consolas | 15 | 500 | `data` |
| Nav glyphs | Segoe Fluent Icons | 19 | 400 | `fluent` |
| System glyphs (gear, device icons) | Segoe MDL2 Assets | 16 | 400 | `symbol` |
| Keycap text (auto-fit) | Bahnschrift SemiCondensed | 10 / 12 | 500 | `key_small` / `key_medium` via `key_font()` |
| Tray menu items | Oxanium (fallback Bahnschrift) | 11 | 700 | embedded separately in `background.rs:menu_font`; popup shrunk ~30% overall (width 129, row 22, pad 4) |

Label style ids: `LABEL_MUTED` (901), `LABEL_CARD` (902), `LABEL_SIDEBAR` (903),
`LABEL_CARD_MUTED` (904), `LABEL_SECTION` (905), `LABEL_STATUS` (906),
`LABEL_CARD_HEADING` (907) — mapped to the fonts above by `font_for()` (appearance.rs:526).

## 3. Cut-corner geometry (single source of truth)

`appearance::bevel_points` (appearance.rs:564) is the host cut-corner reference. Module-owned painters mirror the geometry: top-left and bottom-right corners cut, clamped to `min(width,height)/2`, drawn by
`beveled()` as a 6-point `Polygon` with a 1px pen (buttons use `beveled_width()` at
`BUTTON_EDGE_WIDTH` = 2 — see §4 "Edge width"). The battery-icon test
`battery_icon_uses_charge_colors_and_redline_corners` validates this construction renders
correctly at 16px and remains the geometry regression test.

Cut scale by component role (observed values → tokens in `appearance.rs`):

| Role | Cut | Token | Current users |
|------|-----|-------|---------------|
| Micro (checkbox ticks) | 4 | `CUT_MICRO` | fields.rs:239 |
| Small (fan cards) | 5 | `CUT_SMALL` | `hardware/commander/src/ui.rs` fan cards |
| Field / input chrome | 6 | `CUT_FIELD` | fields.rs:200 |
| Standard button | 7 | `CUT_BUTTON` | appearance.rs:438 (draw_button) |
| Nav / settings button | 8–10 | `CUT_NAV` (10) | appearance.rs:362 (nav), :394 (gear, observed 8 — normalize to 10 during Phase D) |
| Card / panel | 11–12 | `CUT_CARD` (12) | appearance.rs:561 (`card`), led_pages.rs:869 (observed 11 — normalize during Phase D), dpi_toast.rs:272 (12, DPI-scaled) |

Use cut corners for keycaps, stacked swatches, status badges, slider grips and
field frames. Keep the selected LED outline distinct from its keyboard focus ring.

## 4. Buttons (DS-002 / DS-005)

**Settings report.** Export report is a secondary Settings action. Keep feedback beside it. An export must not confirm a pending import, submit a device edit, or include any private payload.

The current UI review tracks keyboard focus on selected RAM LEDs, accessible
names for LED controls, missing-module feedback, and a keyboard path through
the tray menu. Use the [UI review](../audits/14-security-ui-performance-review.md#ui)
when extending module-owned controls.

- **Primary actions:** use the red primary fill, the darker pressed fill, cut corners,
  and a centered body-font label. Draw the shared footer through the shell's normal
  owner-draw button handler.
- **Save and apply:** one shell button for every editor that uses this action, including
  Mouse Lighting and Mousepad. The button is 151 × 37 logical pixels with a 24-pixel
  inset from the bottom and right. Keep its position, width, fill, and text alignment
  stable when the caption changes. Cooling saves and starts or updates Redline fan
  control directly. Report controller problems in the page status.
- **Mobo Lighting:** show the logo and ARGB header controls in a single
  Windows lighting editor. Use the shared **Save and apply** button. Use
  **Unknown** for headers without reliable occupancy data.
- **Save feedback:** change the caption to **Saved!** for two seconds after the page
  successfully saves. Restore the page caption when the timer expires, a new save is
  attempted, or navigation changes the page or subpage. A validation or save error uses
  the existing status text. Pages that save a preset locally and apply it to hardware
  separately can show **Saved!** and report the hardware result in their status text.
  Confirm an asynchronous headset save only after completion on the originating page.
- **Standard RAM mode** uses **Save preset** in the same footer position. Show
  **Saved!** only after the local settings and preset writes succeed. Retain
  the visible message that physical output is unavailable. Reset to the
  correct caption on timeout and navigation, including RAM as the first tab.
  In administrator mode use **Save and apply**. Wait for successful device
  completion on the same revision before showing **Saved!**. Keep errors
  inline. Disable the ordinary startup box during scheduled use. Place **Enable RAM
  startup** or **Disable RAM startup** alongside the preferences only
  on eligible installed builds. Explain the one-time copy and show the
  outcome in the existing Settings feedback area.
- Full Setup offers **Enable RAM startup** unchecked below the hardware
  choices. Require RAM selection and explain administrator sign-in,
  automatic PawnIO installation when missing and the trusted settings copy.
  Disable the checkbox for non-AMD systems and incomplete registrations. Direct enrolled users to sign out and
  back in. Hide ordinary launch after enrollment. Omit this choice entirely
  when building without the verified RAM assets.
- **Secondary:** fill `ACTION_SECONDARY`, pressed `ACTION_SECONDARY_PRESSED`, edge
  `OUTLINE` (or `ACCENT` when focused).
- **Selected toggle/tab:** fill `ACTION_SELECTED_FILL`, edge `ACTION_SELECTED_EDGE`, text
  `ACTION_SELECTED_TEXT`.
- **Heights:** standard 34–35; primary bottom actions 37; compact (Record/Stop) 30.
- **Focus:** `ACCENT` outline whenever `itemState & 0x10` (keyboard focus) — focus is
  always a visible edge change, never color-only.
- **Disabled (DS-002, 2026-12-14):** `FIELD` fill, `MUTED` ink, `OUTLINE` edge, no accent
  ring. The host button painter uses this style. Device-dependent pages such as
  Headset disable unavailable controls.
- **Destructive (DS-002, 2026-12-14):** `ACTION_SECONDARY` fill + `DESTRUCTIVE`
  (`rgb(203,34,49)`) outline and `ACCENT` ink on game-profile `REMOVE`, macro `Delete`,
  step `Remove`. Focus edge stays `ACCENT`. Use the Save feedback rules for asynchronous actions.
- **Edge width (DS-008, 2026-12-14):** every control button strokes its outline at
  `appearance::BUTTON_EDGE_WIDTH` = 2px (`draw_button` via `beveled_width`, Choose-color
  button via `beveled_width`) — one thickness app-wide, adopted after the small Macros
  Remove/Delete edges read as "thin" at 1px. Cards, nav, fields, swatches and chips keep
  the 1px edge; do not mix widths inside one component.

- **Editable numeric fields:** preserve the native Windows insertion caret and text
  selection in Cooling, including the Fixed % field. Use the full edit client area
  and an accent outline when focused. The outline stays visible between caret blinks.

## 5. Navigation (DS-004)

- Sidebar width 217 (`panels::SIDEBAR_WIDTH`, panels.rs:291), responsive:
  `(72 + (client-790).max(0)/2).min(217)` (panels.rs:302).
- Use shell IDs 103–107 for primary navigation, 170 for Settings, 1450 for
  the footer and 1451 for the viewport. Never reuse a sibling ID. The sidebar
  switches to icon-only below 196 px. Expanded Settings has a text label.
- The current page gets dark ink on red and the current tab gets a red underline.
  Game Profiles keeps Settings selected. Enter activates the focused enabled button
  once per press. Hover must never change a selection or replace a draft.

## 6. Page layout (DS-007)

- The red header rail and three angled marks extend six pixels below the top.
  Match control backgrounds to their containing cards, including checkbox labels.
- Use separate Local profiles and Onboard presets cards below the keyboard.
  Feedback and Save and apply have a dedicated row clear of the card actions.
- Save feedback stays on the page. Review imported changes inline in Settings.
  Do not introduce blocking confirmation boxes. Keep explicit action labels.
- Rebuild assets/app.ico from the repository root with cargo run --offline
  --locked --release --manifest-path scripts/icon/Cargo.toml using an isolated
  CARGO_TARGET_DIR. The Rust generator renders 16 independent sizes from
  16 through 256 pixels. The runtime uses the same artwork in the window,
  picker, sidebar and tray. Setup and MSI share that file. Do not hand-edit
  the size list in the host. build.rs generates it from the ICO directory.

- The shared header starts at x 30 relative to the workspace. Title y 13,
  height 48. Caption y 64, height 21. Keyboard selection help y 86.
- Keyboard toolbar y 117, grid y 187. Keep the 28 px horizontal and 18 px
  vertical selection gutters. Show the selection count on the right.
  Keep 12 px between the scaled swatch, Paint selection and Fill. Center
  them on the same line at y=140. Check 50 through 100 percent scale.
- Headset EQ shows playback configuration to the right of the graph title
  at [456, 487, 479, 17]. Keep it right-aligned, on the card background and
  independent of the footer. Check both transport labels together at the
  smallest window. Reserve the footer for actions, errors and save feedback.
- DPI shows 1–5 profiles. Remove 43 px of body and footer offset for each
  hidden row. Preserve the values of hidden profiles. The painted frame is
  part of each field's click target. Never recenter the slider after typing.
  Map the pointer to the thumb's center, accounting for its width. Shift
  switches to relative adjustments of 1 DPI per pixel during a drag.
  Select the full value on first focus. Allow normal caret movement on
  later clicks. Clicking the rail jumps directly to the pointer. Starting
  a Shift drag anywhere on the rail must preserve the current value.
  The active DPI label uses the same clipped red fill and dark ink as the
  selected navigation item. Repaint both the old and new child labels.
  Keep the active row marker independent of the accent outline on the
  focused number box. A hardware switch must leave the caret in place.
  If the reported DPI is ambiguous, show the reading without guessing a row.
  Use the DPI status line for Saving DPI… and any partial failure. Keep
  the editor interactive. Only show the two-second Saved! caption after
  both file saves and device verification succeed. Invalidate the caption
  on edits, profile or count changes, sign-in checkbox changes and tab switches.
- Card headings: `LABEL_CARD_HEADING` (`section` font); field labels: `LABEL_CARD_MUTED`
  (`small` font) — e.g. Macros (panels/macros.rs:800–834).
- Input fields: height 24 (Macros edits at y=158/224/452); Macros content left margin 28;
  section rhythm follows the 30px header offset.
- Resize safety: `panels::resize_tests` (`every_page_fits_in_tall_wide_and_compact_windows`,
  `cooling_cards_fit_above_the_chart`, `lighting_widgets_fit_the_resized_dashboard`,
  `headset_controls_stay_aligned_across_resizes`) must stay green after every step.
- Content width: the viewport content area is 710 px wide (`panels::CONTENT_WIDTHS`,
  panels.rs:291); controls extending past x≈707 clip. This width — not the tab row — is
  what bounded the failed App profile combo placements (APP-001): right of the tab row
  there is no room for another 164px selector.

## 7. Choose Color buttons (DS-003 / KB-001)

The host uses `appearance::color_button` for its **Choose color** controls.
The RAM DLL mirrors the **140×46** size and visual states in its own painter.
The old startup/firmware color picker has been removed.

Layout contract (values shared by both states; geometry never differs between
assigned and empty):

- Backdrop block `SURFACE`; body fill `FIELD` (`COLOR_PRESSED` while pressed);
  edge `OUTLINE`, `ACCENT` when focused (`itemState & 0x10`); 7 px cut.
- `margin = (height / 12).clamp(3, 8)`; `caption_y = height - line - margin`
  (`line` = measured caption line height for the button font).
- Chip rect = `[margin, margin, width - 2*margin, caption_y - margin - 2]`,
  4 px cut, edge `CHIP_EDGE` — identical in both states.
- **Assigned:** chip filled with the color, `CHIP_EDGE` outline.
- **Empty:** chip filled `SWATCH_EMPTY` with the same `CHIP_EDGE` outline and
  the literal text "No color" centered in `MUTED` using the button font. The
  chip slot must always read as a chip (outline + fill present); the text is
  the empty marker. Bare swatches (`swatch()`, `color_preview()`) instead use
  a diagonal `SWATCH_SLASH` line because they have no room for a caption —
  do not copy the slash into `color_button`, and do not drop the empty chip's
  outline or fill.
- Caption "Choose color" bottom-centered: button font, `TEXT` ink,
  `DT_CENTER | DT_VCENTER | DT_SINGLELINE`.

Every Choose color control is **140×46 logical pixels**, including motherboard
logo and headers, keyboard, pump, RAM, mouse, pad and both headset views.
Use `hardware/color_control.rs` for `color_rect` and `chip_layout`. Scale width
and height once using the common page percentage, independent of position.
Center the keyboard's adjacent 34 px buttons at y 123. At compact sizes use a
short centered dash if the empty chip cannot fit the measured No color line.
Never stretch the button to fill a wide card.
The picker compares Current and New with a numeric brightness percentage.
Use color commits the draft. Cancel restores the prior preview. A mixed LED
selection has no single chip color. Never use a shared hidden edit for Pump or RAM.
Mouse and Mousepad render the draft without querying the device.
For Mousepad keep the shared 140 by 46 color swatch. Draw the selected
[module layers](../modular/CONTRACT.md#mousepad-editor) around (604, 452)
in logical units. Use the draft for both bright and dim lighting. With
missing or invalid metadata show the unavailable caption, omit the swatch
and preview and disable Save and apply. Never substitute the mouse image.

Mobo Lighting builds cards from the [board description](../modular/CONTRACT.md#motherboard-editor).
Place the logo first if present. Center one to three header cards in the
module's order. Omit the heading when there are no headers. Preserve the
140×46 swatches and move the header group up when no logo is present.
Discovery updates status in place. Never rearrange cards when a strip reports
Unknown. Without a valid description, show the inline explanation and disable
the shared Save button only on this page.

Page-top tab/nav rows (UI-STD-003, commit `18e1aad`): the system row (Mobo
Lighting, Pump lighting, RAM lighting, Cooling), the mouse tabs (DPI, Hot Keys,
Lighting, Mousepad), and the headset tabs (Device, Audio, Lighting, EQ) all use
the canonical 140×46 with 8px gaps. Single source of truth for the mouse row is
`panels::naga::MOUSE_TABS`; the system row uses `modules::SYSTEM_TABS` and the headset row lives in `headset.rs`. All three rows render through the generic tab painter in
`appearance.rs`, so resizing the control rect is sufficient — no painter change.

Page-top gutter (UI-STD-004, commit `1904a17`): the standard top button/tab row
sits at `appearance::TAB_ROW_Y` (117) and the standard body starts at
`TAB_ROW_Y + 46 + TAB_CONTENT_GAP` = 187 — a canonical 24px vertical gutter
(`TAB_CONTENT_GAP` = 24, both tokens in `appearance.rs`). Applied by shifting page
content only, never a painter: mouse +28 (`panels/naga.rs`), headset +21
(`headset.rs`), system tiles and their layout offsets (`window.rs`), keyboard
grid band 187..460 with design key rows `193 + 37·row` (`panels.rs`).

## 8. Tooltips (HELP-002 baseline)

Shared via `appearance::hover_tips` (appearance.rs:141): common-controls tooltip, delay
550ms, max width 295, background `FIELD`, text `TEXT`, body font, theme stripped
(`SetWindowTheme` empty). Test: `settings_help_uses_delayed_theme_colors`
(appearance.rs:176). System-drawn; full custom styling would need an owner-drawn popup —
not justified unless the HELP-002 migration proves this insufficient.

## 9. Dialogs, status, toast

- Status pill: `appearance::status` (appearance.rs:760) — connected = `STATUS_CONNECTED_*`,
  else `STATUS_NEUTRAL_*`; dot + label, pill radius = height/2.
- Toast: `dpi_toast.rs` popup, cut-cornered via `bevel_points` at 12·scale, `section` font.
- Standard dialogs: none custom yet; Win32 common dialogs are unstyled. A Redline-styled
  dialog is only needed if a defect requires one (e.g. the MAC-002 executable picker).

## 10. Migration rules (Phase D — all top-level pages verified 2026-12-14)

1. Tokens + helpers live in `appearance.rs` only — never duplicate a value in a page.
2. Migrate one page at a time; resize tests are the safety net; behavior (command ids,
   handlers, persistence) is frozen.
3. Normalize observed one-off variants during migration (gear cut 8→10, pump panel 11→12)
   and record each in 06_DECISIONS_AND_CHANGELOG.
4. Do not promote page-local semantic colors (sensor warn/cool) to global tokens without review.

## 11. Consistency protocol (any agent editing UI)

1. Read this file before touching UI. Every visual value comes from
   `appearance.rs` tokens/helpers — never duplicate a color, size, font, or
   corner value as a literal in a page.
2. Reuse the shared painters (`color_button`, `swatch`, `color_preview`,
   `status`, `draw_button`, `card`, `beveled`, `rounded`) instead of drawing
   page-local equivalents. If a component needs a new look, change the painter
   once and let every page inherit it.
3. Canonical sizes: Choose color baseline 140×46 (exceptions in §7), page-top tab/nav rows 140×46 (8px
   gaps) at y=117 (`TAB_ROW_Y`) with a 24px gutter (`TAB_CONTENT_GAP`) to the
   first content element at y=187; standard buttons 34–35 high; primary
   bottom actions 37; compact 30; toolbar siblings top-flush at the picker's y;
   input fields 24 high. Cut corners are the primary language for buttons/cards
   (roles in §3); keep the swatch and status geometry from §7.
4. Run the [offline checks](05_TEST_AND_VALIDATION.md#offline-validation).
   Test layout bounds, focus visibility, keyboard access, selected and disabled
   states, save errors and stale callbacks. During approved desktop testing,
   compare the same page at minimum, normal and maximized sizes, including
   Windows scaling and font fallback. Check for clipping and flicker while
   resizing. Leave visual sign-off pending until observed.
5. Record every UI decision in `06_DECISIONS_AND_CHANGELOG.md` and update this
   file in the same commit; `file:line` refs drift, symbol names are the
   source of truth.

## Component conventions to preserve

- Page tabs: integer command IDs in `window.rs` (~lines 59–68). Tab highlight on entry
  is an existing accepted behavior (official checklist, Interface section).
- Color selection: the shared color picker (`src/window/color_picker.rs`,
  `PICK_COLOR` tiles in `window.rs:1061`, "Choose color" buttons per page).
- Battery gauge: charge-colored fill, red outline/terminal (`headset.rs`), unit-tested
  (`battery_icon_uses_charge_colors_and_redline_corners`).
- Battery artwork lives in src/window/battery_art.rs. Render at the tray pixel
  size. Keep the red terminal, charge-dependent fill and charging bolt.
- DPI toast uses #FF0000 on #000000 with clipped corners. Keep the two-second timeout.

## Drawing and input

- `src/window/panels/scale.rs` uses design coordinates relative to the sidebar.
  Reuse the published transform when registering a lazy module. Batch sibling
  moves. Scale width and height independently of the rounded position. Cache
  fonts for one layout pass, then publish the scale and release borrows before
  messages can trigger paint. Lift the transform for text drawn at final
  pixel size. A shifted device origin can displace a tile icon.
- The keyboard grid and background cards must use the same bounds and keep
  the corner drag gutter even at minimum size. Transparent key buttons retain
  accessible names, focus order and keyboard activation. Reserve the footer
  in every layout. The footer is a shell child. Only the active page owns its
  command. Keep viewport and navigation IDs distinct.
- In `fields.rs` preserve native caret, clipboard, selection and IME handling
  when centering an edit. Forward Enter to the focused button. Use the real
  thumb center for both vertical and horizontal tracks. Repaint hover changes
  on boundary crossings. Keep the DPI field frame clickable at fractional
  scales. The first click selects the value, later clicks place the caret.
- Each picker owns its draft. Update the backing value before repainting the
  swatch. Cancel restores the original frame. Use a stretched 32-bit scanline
  for a continuous slider ramp. Keep the empty chip the same size as a filled
  one. For accents, blend only diagonal edges and keep stroke centers sharp.
- `build.rs` uses distinct resource names for each icon size because
  `LR_SHARED` caches by name. Zero in an ICO width or height means 256.
  Draw the battery at actual taskbar scale. Reserve the wordmark through
  x=161 and use the same breakpoint in layout and paint.
- `hardware/naga/src/art.rs` projects glowing number engravings onto the
  existing keycaps. Preserve the right ring-finger rest, taper only the
  thumb side, and skip antialiased shell edges. Rebuild tint from the
  original top-down premultiplied BGRA pixels. Initialize the entire bitmap
  before passing strips across the ABI. The coverage mask uses the
  [Simple Icons 13.0.0 Razer mark](https://github.com/simple-icons/simple-icons/blob/13.0.0/icons/razer.svg).
  The reference image checks use FNV-1a values from the full-frame renderer.

## Shared static headset color

Show both earcups in a single preview below the two control cards. Reuse
the common color picker footprint. Both logos use the same draft and
brightness. Cancel restores the previous color. Keep the physical mic
control disclosure visible. Release raster data on tray close.

### Headset resize gate

Run `headset_controls_stay_aligned_across_resizes` after editing a headset tab. Check all four tabs at 704 by 510, 860 by 540, 960 by 720, 1280 by 720, 1920 by 1080, 1440 by 510, 704 by 940 and return to minimum. Preserve the shared 140 by 46 design size and Choose color caption. Each visible child must stay inside the page, fit its measured text and avoid overlap beyond one pixel of rounding. Allocate extra width to longer EQ names. The test uses hidden controls and simulated audio. Still check actual display scaling, open dropdowns and painted previews by eye before release.
