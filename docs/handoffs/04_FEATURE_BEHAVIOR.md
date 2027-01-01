# 04_FEATURE_BEHAVIOR.md

## Cooling profiles

A missing Commander editor disables Cooling saves. The open draft keeps
its original controller key during a disconnect. Reopen the editor to switch
to a different key. Both launch and save check the whole `cooling-plans.txt`
file. Duplicate or malformed rows block automatic use and prevent overwriting
the file. Recover with a valid preset. Existing 12-value plans use 40 percent
and 1000 RPM as the defaults for the two omitted fields. New saves use all
14 values. One key represents a model and enumeration suffix. It contains no serial number.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

Current Astra behavior is described below. Prior observations and layout coordinates are historical baselines. Recheck them before marking desktop acceptance complete.

## Profiles and automation

- Store 18 preset categories. The 23-entry v10 backup separates local logo
  control from the four-field headset preferences. Never import a grant of
  mic control or logo ownership. Reject incompatible or partial files.
- History rotates up to three validated prior versions per changed category,
  excluding the logo control grant. A backup copy that cannot be updated is
  logged and never blocks the preset save. See [recovery](../USER_GUIDE.md#recover-a-previous-version).
  The interrupted transaction journal has a different purpose. Never discard
  unresolved state. See [the recovery protocol](05_TEST_AND_VALIDATION.md#interrupted-profile-saves).
- [Export report](../USER_GUIDE.md#local-diagnostics) uses fixed labels and
  health states. Keep raw data, error messages, paths and profile values out.

- A full save checks runtime settings before writing editor drafts and
  checks them again before replacing presets. Repeating an unchanged restore
  preserves the recovery copy. Lighting saves reject stale same-page drafts.
  Cooling refuses to discard malformed neighbor entries. Deleting a macro
  updates the saved preset as well as the active definition.
  Recover a corrupt active lighting file only from a complete set of lighting
  presets. A partial import must preserve unrelated colors or stop.
- Import review covers changed triggers. Declining the review or detecting
  changed local settings before commit must leave active settings intact.
- Preserve literal macro text and distinguish key chords. Reject duplicate
  names or shortcuts in the same game and reserved stop shortcuts. Long
  sequences yield to the editor and recheck focus.
- Passive mouse discovery preserves unsaved assignments. Identify needs
  foreground focus. Reject duplicate assignments and unsupported buttons.
  [Input evidence](../audits/15-astra.md#automation-consistency)

## Cooling

- The page selects the detected controller without a device dropdown.
- Commander owns the hardware session in `hardware/commander`. The host stores
  plans and can fall back to native controls. **Save and apply** starts or updates
  control in one click. **Use firmware** cancels automatic takeover for the current run.
- The saved, matching plan applies on launch without opening the editor. The 35%
  plan passed Windows Restart in an earlier build. Astra transitions still need live verification. The page refreshes telemetry while visible.
  The controller returns a sample only once. Share the first successful
  reading with the graph and supervisor. Newer samples supersede the
  cached reading, which expires after two seconds. Display only the
  matching controller. A cancelled startup scan cannot schedule a retry
  after its wait is interrupted. A scan already in progress can finish.
- The AIO DLL supplies model and LED layout. The shared Commander session sends
  pump frames for the current cooler. A missing module must keep its hardware path
  inactive. [Current evidence](../modular/PROGRESS.md#validation-log)

## Mobo Lighting

- The Aura DLL owns hardware operations and describes the available controls.
  Redline draws them and saves only the advertised board slots (0 for the logo,
  4–6 for headers). Hidden colors and LED counts survive a page save. A missing
  or incompatible description disables the board editor and its Save button.
  The page edits runtime colors. The former firmware-logo save action was
  removed. Login replay is volatile. The [boot color trial](05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial) is separate from normal preview and save. [Observed behavior](../modular/MODULE_GUIDE.md#motherboard-module).
- A responding controller alone cannot make the logo **Ready**. Require onboard
  LEDs. Show **Unavailable** for unsupported outputs. Use **Connected** only on
  positive Gen 2 detection. Ambiguous occupancy shows **Unknown**. Physical
  checks for headers 1 and 2 remain open.

## LED selection and saved settings

Pump and RAM start with all known LEDs selected. Show every channel in the
active pump layout. Retain a deliberate subset while editing. Leave the
stored mapping and hardware count unchanged. Settings displays the exact
profile or import review inline. Commit checks the snapshot again. Leaving
the page discards the proposal.

## RAM Lighting (Astra)

Standard RAM mode saves presets only. The [administrator RAM handoff](../audits/19-admin-ram-startup.md) covers the separate sign-in profile, volatile preview, Cancel and saved-color restore.

- The optional `RedlineRam.dll` owns four six-LED cards, drag selection,
  slot groups, the color preview and the SMBIOS inventory.
- Plain drag replaces the LED selection. Hold Ctrl when starting a drag to
  add to the selection present at mouse-down. Shrinking the rectangle drops
  newly covered LEDs that leave it while keeping the original selection.
  Clicking one LED toggles it.
- The bridge owns the shared picker and the unchanged ram-leds.txt format.
  Require 76 bytes, a 24-bit selection and 24 complete RGB triples. Validate
  the returned preview against the selection and proposed colors. Confirm
  imports match the requested frame. Reject an inconsistent reply.
- Standard and portable sessions save RAM presets locally. Only the installed
  administrator startup session can enqueue a transfer. The separate dedicated
  RGB driver design remains simulation-only. See the
  [current safeguards](../audits/19-admin-ram-startup.md) and
  [RAM report](../modular/RAM_MODULE_REPORT.md).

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

Mouse lighting pages display the draft even if the hardware is offline.

- **Current source.** The mouse DLL supplies the DPI range, stage defaults,
  supported source IDs, default DPI pair, reserved key capacity and packet
  validation. Preserve hidden slots and the existing profile file names.
  Validate all stored values before saving. With Mouse omitted, parse
  stored values within the slider capacity for profile portability. Do
  not activate them without a matching module. Validate recovery and
  rollback bindings before attempting writes. Host file storage, physical
  serial matching, software assignments and rollback remain shared duties.

- In beta, DPI Save and apply checks for external profile edits, saves the
  profile and DPI preset, then applies on a worker. A failure stops the
  remaining steps. The local file can succeed while the preset or device
  fails. Report the failed step and withhold Saved! in that case. Preserve
  later edits even if the original save succeeds. See
  [Naga operations](../modular/CONTRACT.md#12-naga).
- Verified onboard DPI readback drives the popup and active row. The initial
  sample sets the highlight silently. Match both axes to a unique enabled
  saved slot, ignoring blanks. A change updates the runtime slot and selector
  without a device write or a profile save. Never change numeric drafts,
  expand the user's draft count or create an editor just to show a switch.
- While editing a DPI value, release conflicting Redline macro shortcuts.
  Reconcile them on focus loss. Do not reload a device profile on focus,
  and keep non-editing shortcuts and the emergency stop available.
  Play a queued shortcut only if both the ID and chord still match.
- The owner reported intermittent typing failure on 2810bba. See the
  [open desktop check](05_TEST_AND_VALIDATION.md#dpi-typing-regression).
  DPI numbers should select on first click, including the painted frame. Keep all
  sliders on a fixed 100–16,000 scale when typing. The thumb follows the
  pointer normally. Shift-drag adjusts 1 DPI per pixel. Onboard writes
  and Restore all are dedicated direct actions with recovery and readback.
- Sub-tabs: DPI (420), Hot Keys (421), Lighting, Mousepad; mouse nav id 104 (page panel is
  created lazily — capture it with `-NavId 104` first).
- With only the mousepad selected, Mouse opens page 108 directly. Mousepad
  edits use slot 3 and `Mousepad lighting.redpreset`. Preserve mouse slot 2,
  other colors and header counts. A missing descriptor blocks editing.
  A disconnected physical mat can still have a valid editor layout.

- App profile combo (id 461): REMOVED per APP-001 (2026-12-14). Manual binding-profile
  switching is gone; game profiles still pin the active slot (`game_profiles.rs` validates
  1..=APP_PROFILES). Do not re-add a selector: the 710px content viewport
  (`panels::CONTENT_WIDTHS`) leaves no room right of the tab row.
- Layout contract after UI-STD-004 + follow-ups: cards at x=25 in viewport coords (the
  paint DC is already viewport-relative — never add `SIDEBAR_WIDTH`); card top 187;
  map-view combo + "Detected inputs" row 229..259; photo `MOUSE_TOP` 269 (269..521);
  five callout rows base 274 (274..488); card bottom 527.
- The Trinity DLL supplies physical target IDs and DPI picker order from
  `hardware/naga/src/button_map.rs`. The 2-, 7- and 12-key views share a
  centered stage in both drawer states. Lighting and Hot Keys share
  the RGB wheel, actual grip engravings and palm logo as one preview.
- Bindings persist to `naga-buttons.txt`; raw input (mouse usage 2 / keyboard usage 6) is
  routed only to the Naga remap path (`is_naga`, VID_1532&PID_0067), never to the keyboard
  page (DEC-003).

## Headset session and consent

Playback and capture use the same [headset identification rules](../modular/CONTRACT.md#offline-headset-operations).
Conflicting USB identities disqualify the endpoint. A generic receiver name
alone cannot enable EQ or mic takeover. Firmware owns mute by default.
Keep local opt-in, crash recovery and the physical button checks. The
gentle AutoEq choice scales the parametric preamp and gains to 65 percent.

The Device and Lighting tabs share one headset logo draft and two brightness controls.
A Lighting save keeps the on-disk battery and voice choices. Live logo color
requires an opted-in software session on the active link. Editing or saving a
color alone never transfers mic ownership.

The saved mic LED preference covers wireless and USB in development. The Device switch
is the consent action. It can queue or cancel a request during a status read.
Match the SE receiver by USB identity even with the Slipstream display name.
Do not treat a generic receiver name by itself as a match. Firmware owns the
button by default. During software ownership the DLL reads the button
separately on FF42:2. Commands and their replies remain on FF42:1.
The headset module probes wireless before USB, opens the lighting buffer directly,
and on open rejection 0x03 releases RGB handle zero and retries once.
Other failures abort. If Redline was killed, the next launch can return
its interrupted session to firmware. It cannot enable the switch by itself.
Recheck mute after recovery.
The worker preserves the existing Windows mute, uses only the matching
capture endpoint and can resume the owner's saved Device opt-in
after a verified reconnect. Saving or importing EQ never grants that opt-in. Follow
[the acceptance checklist](../audits/15-astra.md#wireless-microphone).
Use the [Astra audit](../audits/15-astra.md) for current verification and deferred tests.

## Headset / audio (`src/window/headset.rs`, `headset/{audio,spatial,eq}`)

- When the connection is unchanged, a status reply preserves pending brightness,
  sleep, volume and mute edits separately. Edited fields compare against the
  submitted value if the user changes them again before the save completes.
  Losing a reading disables the field. Changing USB/wireless mode resets drafts.
- A pending headset save cannot confirm a later edit. Voice prompts and
  battery gauge choices initialize with the editor. The active session's
  latest mute reading takes precedence over a stale worker response.
- Windows Sonic uses an action button and a separate state line. Keep both in
  sync in `update_spatial` for Off, Sonic, another format, Windows Settings
  and missing audio. The last state disables the action.
- Voice prompts use Windows speech for wireless connection and low battery
  transitions. They do not alter firmware. Receiver status only verifies
  identity and the link. A positive link requires a verified receiver.
  Pairing writes remain unavailable.
- In beta, playback EQ can cover one active Virtuoso SE receiver and one
  USB output together. The receiver comes first, independent of plug order
  or charging. Setup and explicit save target render devices only for EQ.
  Capture boost still uses a separate path. Never change Windows defaults,
  mute state or the physical button session when changing EQ.
- The EQ configuration line and `check-headset-eq` compare the saved preset
  with each identified playback route. Native parametric settings take
  precedence over graphic bands. Check only Redline's marked block for
  Equalizer APO. Missing bindings, stale curves, bypass and setup failures
  have distinct messages. Never infer audible playback from a match.
- Native playback restores a saved curve or bypass on startup, profile
  reload and device changes when the matching engine is already linked to
  an active output. Skip missing presets and unchanged state. Read the bands
  and parametric filters together. Ignore incomplete updates during streaming.
  Native restore may repair an interrupted revision only for a linked
  playback output. Re-read the saved profile, require an exclusive
  writer lock and compare the observed revision before publishing.
  A busy writer, changed revision or missing file prevents the restore.
  Active microphone gain silences nonfinite samples. Unity bypass stays
  transparent. Neither path controls the mute button.
  Never start an installer, change Windows enhancements or request elevation
  from automatic restore. Private and external engines retain their own
  configuration and require an explicit save for a new preset.
- An installed helper must identify the same active outputs again before
  attaching the effect. A previous helper may require an installer update.
  Private and external Equalizer APO filters use one shared curve. External
  installations must already be linked. Keep playback IDs out of presets.
- EQ and spatial sub-pages hang off `headset::AUDIO/LIGHTING/EQ` command IDs.

## Tray (`src/window/background.rs`)

- Close to Tray hides the editor only when enabled and icon registration succeeds.
  A failed icon registration keeps the editor and active sessions running.
  Explicit Exit remains independent of that preference.
- Icon: `Shell_NotifyIconW` (`TRAY_CALLBACK` = `WM_APP+8` carries the mouse message). Left
  click / double click → `show()` (restore + foreground). Right click → `show_menu()` at
  `GetCursorPos`, constrained to the nearest monitor's work area when available.
- On Explorer recreation, refresh the battery indicator from its cached value.
  While hidden, retry a missing app icon up to four times at 750 ms intervals,
  then reopen the editor if registration still fails. Reopening cancels retries.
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

- AIO, Aura, Commander, Firefly, Headset, Naga, RAM and Keyboard use eight DLLs. Keep missing
  hardware paths inactive, surface actionable failures, and preserve unrelated
  modules. RAM runs in process and requires its DLL. Mouse recovery file handling, raw input,
  Windows audio and explicit mic consent remain host-side. Both Naga and
  Virtuoso HID require their matching DLLs even in portable mode. Firmware
  owns mute by default. Headset → Device → Hide active mic LED changes the
  current choice immediately. Save and apply remembers it for startup and
  wireless or USB reconnect. A checked box represents the choice. The separate
  status row reports whether control is active, waiting or paused.
  A saved choice never restores a mute or unmute value. In development
  the Lighting tab can also opt into software control while keeping green
  visible. Turn off both switches to return the button to firmware. Save
  each switch on its own tab. Picking a color alone cannot grant control.

## State and recovery

### Files, preferences and keyboard shortcuts

- `settings.rs` keeps one authoritative storage location even after a
  redirected Documents folder returns. Diagnostics honor the fallback marker
  without creating files, testing writes or migrating data. A legacy
  `RgbTool` Run entry still counts as enabled. Only the owning instance
  after successful window creation may repair an enabled, stale command.
  `.no-startup-sync` suppresses automatic repair. Explicit settings writes
  still remove the legacy entry.
- `profile_backup.rs` keeps `PROFILE_FILES` in legacy backup order. Preserve
  older whole-profile entries when splitting files. Validate all missing
  sections before publishing any starter preset. Read only the inputs the
  missing sections use, including shared colors for the four lighting
  sections. Keep damaged presets in place. Load Profile and setup transfer
  identify a broken preset by filename. Ignore a trailing legacy
  shutdown color. Full lighting restores supply all colors and counts.
  Partial restores must first read and merge the existing data. Never save
  an unreadable draft's fallback values or replace the last useful recovery
  copy with a repeated restore. Retry a failed export when the primary file
  already matches the draft.
- Bind consent to the exact bytes displayed. Discard pending review on
  navigation or close. Never reopen a file after review to apply new bytes.
  Importing a headset preset preserves local microphone consent.
- `panels/macros.rs` validates the same names and chords on save, import and
  startup. Snapshot occupied hotkey IDs once per registration. Temporarily
  release only editing chords while a native DPI field has focus, including
  Shift for layouts that require it on the number row. A queued hotkey must
  never invoke a new assignment that reused its ID. Yield during long
  zero-delay runs so Stop and foreground changes take effect. Only legacy
  parsing treats `keys:` specially. Text steps send literal UTF-16.
  Capture one foreground window before game lookup. Require it again
  at timer setup and on both sides of the input permission check.
  A focus change can still occur during a Windows input call. Release
  tracked inputs on cancellation. A failed timer must clear the pending
  sequence. Stop old playback after saving or deleting a definition.

### Physical DPI and profile writes

- `hardware/naga.rs` locks one verified open mouse from backup through
  readback, activation or rollback. Validate that the existing snapshot is
  restorable before any write. Reuse neither a new interface nor a different
  mouse after disconnection. Equality includes the active stage. Skip
  redundant onboard writes even if activation fails. The layer marker echoed
  by a read is zero in a set report.
- Match physical DPI only against a unique enabled stage. The first sample
  seeds silently. Later ones update the active highlight and runtime cursor,
  leaving the saved launch stage, visible row count and typed draft intact.
  Suppress software-write echoes. Keep toast positioning in primary-display
  work-area pixels. Re-anchor the visible rows on both count and tab changes.
- A typed value moves the thumb without rounding. Account for thumb width
  during drag. Preserve native wheel, keyboard and track clicks. Recheck
  manual priority inside the hardware lock after a game change. Combine
  successive shortcuts on the worker. If the file committed but a later
  operation failed, advance the file baseline, repaint and report the
  failure. Never show hardware success based on the file alone.

### Headset and playback

- `hardware/headset/src/device.rs` requires a real headset reply. A dormant
  receiver or a charging cable can coexist with the active link. Only an
  absent or disconnected wireless link permits wired fallback. Refuse
  ambiguity. Treat missing battery information as inconclusive. Read every
  old value before editing and include a failed write in rollback because
  its acknowledgement may have been lost. Reference for the SE interface
  and Bragi framing is [HeadsetControl PR 570](https://github.com/Sapd/HeadsetControl/pull/570).
- Keep consent separate from current ownership. Drain a pre-suspend reader
  before starting another and discard its stale reply. Confirm a current
  connection, opt-in and idle reader at takeover. Pin the matching wireless
  or USB capture interface until handback. A missing or duplicate capture
  endpoint blocks takeover. Never substitute the default or the other link.
  The [USB mic LED check](05_TEST_AND_VALIDATION.md#usb-mic-led) passed in isolation.
  Save only the tab's submitted settings and reconcile a newer
  physical mute or editor change after worker completion.
- In `mic_light.rs` a physical press may already have changed Windows mute.
  Count it once. Concurrent mute takes priority. Only a single fresh physical
  press may request unmute. Preserve existing mute through LED setup.
  Worker failure requests mute before handback and checks it afterward.
  Crash recovery preserves existing mute and grants no new session.
  Each connection has a separate receipt. Recheck mute after a route change.
- `audio.rs` keeps Windows SDK COM slots in order. A conflicting hardware ID
  overrides a friendly name. Only playback routing accepts multi-string
  identity lists. During mic ownership use the existing session. EQ checks
  enumerate render devices independently. For spatial audio recheck the
  provider before changes. The x64 layout was checked against AudioSes and
  AudioHandlers symbols on build 26300. Free the contiguous descriptor
  allocation once and revalidate the layout before extending OS support.
- `eq/restore.rs` may update an existing verified native playback effect.
  It never binds endpoints, elevates or opens capture. Skip unchanged
  settings and give manual saves priority. Check wireless and USB
  independently. Retain a disconnected device only when identifiable and
  already bound. A linked preset or absent enhancement flag cannot prove
  audible processing. Preserve the user's Windows enhancement preference.
- For external Equalizer APO manage only the Redline block. Compare its
  device scope and filters. Bypass removes the complete managed block,
  including unknown scopes. Keep unrelated lines intact. Avoid stacking
  native playback EQ with an external engine. Capture boost uses a separate
  channel.
