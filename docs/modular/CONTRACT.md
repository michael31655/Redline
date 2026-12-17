# Redline Module Contract (v1)
> Start here for current state / next steps / rules / gotchas: `docs/modular/START.md`.

Status: **draft, governing**. Written 2026-12-15 against `qwen-modular` @ `8c20ec2`.
Where this differs from `docs/handoffs/07_MODULE_SPLIT_STRATEGY.md`, this file wins
(decision log: `docs/modular/PROGRESS.md` D1/D2). Original line references are from that baseline. The module inventory includes later additions. §7/§8/§10 were
re-verified against the module implementation during the task 6 host-bridge reconciliation (2026-12-15).

## 1. Branch and repo rules

- `main` (project folder, OneDrive) is never touched by modular work.
- `qwen-test` is frozen at `8c20ec2`; no new commits.
- All modular work happens on `qwen-modular`, in the worktree
  `E:\Local AI Projects\RGB Tool - qwen modular`, pushed to `origin/qwen-modular`.
- Build and stage artifacts in the active modular checkout. Keep the original
  checkout's release artifacts separate.

## 2. Physical layout and loading (verified: `src/hardware.rs`)

- Portable exe `Redline.exe`; modules live in `Hardware\*.dll` next to the exe.
- Loading: `LoadLibraryExW` with `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32`
  against `<exe dir>\Hardware\<file>` (`hardware.rs`).
- Managed installs drop `catalog-v1` + one `{device}.module` marker per selected
  device (`Selection::at`); portable runs enable all devices
  (`enabled = u8::MAX`).
- Catalog keys (`hardware/catalog.txt`): `aura`, `keyboard`, `ram`, `mouse`, `pump`,
  `cooling`, `firefly`, `headset`. Device bit order in the enable mask is the
  `Device` enum declaration order (`hardware.rs`) — changing that order is a
  breaking change for existing installs' `.module` markers.

## 3. Module inventory (verified: `src/hardware.rs`)

| Device(s)      | DLL                     | Entry point             | ABI    |
|----------------|-------------------------|-------------------------|--------|
| Aura           | `RedlineAura.dll`       | `redline_backend_v1`    | v1     |
| Ram            | `RedlineRam.dll`        | `redline_backend_v1`    | v1     |
| Headset        | `RedlineHeadset.dll`    | planned                 | reserved name, still host-side |
| Mouse (Naga)   | `RedlineNaga.dll`       | planned                 | reserved name, still host-side |
| AIO RGB model  | `RedlineAio.dll`         | `redline_backend_v1`    | v1 (model descriptor and guard) |
| Pump + Cooling | `RedlineCommander.dll`  | `redline_backend_v1`    | v1 (exists since 2026-12-15 — ops in §10) |
| Keyboard       | `RedlineKeyboard.dll`   | `redline_keyboard_v1`   | legacy |
| Firefly        | `RedlineFirefly.dll`    | `redline_firefly_v1`    | legacy |

The Pump choice includes the optional AIO model DLL and the shared Commander transport. Cooling alone needs the Commander transport. Aura operations are topology (0), runtime RGB (1), legacy firmware snapshot
(2) and save (3), plus shutdown capabilities/identity (4) and guarded shutdown
save (5). Op 4 takes empty input and returns the legacy 10-byte identity and
layout followed by a capability byte (bit 0 logo, bit 1 header 3). Op 5 takes
that 11-byte token, a one-byte selected-zone mask, and logo and header RGB
triples. It revalidates the token and writes the selected shutdown-bank
reports before a single commit. Operations 2–5 remain for older hosts.
The current host uses 0, 1, 6, and 7. Op 7 takes empty input and returns the
8-byte controller identity. The host records each completed setup outside
profile storage and calls op 6 automatically for a controller that is new to
Redline. Op 6 takes that identity as input and no output, and verifies identity,
firmware, and topology before one lighting-settings commit. The original
empty-input op 6 is retained for compatibility. Aura UI stays host-side. [Module guide](MODULE_GUIDE.md#motherboard-module)

## 4. v1 backend ABI (`hardware/backend.rs`, `export_backend!`)

```c
int redline_backend_v1(uint32_t operation,
                       const uint8_t *input, uint32_t input_len,
                       uint8_t *output, uint32_t output_len,
                       uint8_t *error, uint32_t error_len);
```

- Host owns every buffer; success returns output byte count `>= 0`; failure returns
  `-1` with a NUL-terminated message in `error`.
- `input`/`output` must be non-null when their length is non-zero, disjoint, and
  `<= 16_384` bytes; the module borrows them for the call only.
- The macro wraps dispatch in `catch_unwind`; a module must never let a panic
  escape (it becomes "The hardware module failed unexpectedly.").
- Unknown operations must fail **without opening a device** (established test
  pattern: `hardware/keyboard/src/lib.rs`).

## 5. Legacy ABIs (frozen)

- Keyboard: `redline_keyboard_v1(operation, input, len, message, capacity) -> u32`
  (0 = ok, 1 = error + message). Ops: 0 probe/open, 1 apply 144-key frame,
  2 firmware playback (`hardware/keyboard/src/lib.rs`).
- Firefly: `redline_firefly_v1(present, rgb, message, capacity) -> u32`
  (`src/hardware.rs`).
- Neither migrates to v1 without an explicit approved task (decision D6).

## 6. Threading

The host serializes calls per module family with static mutexes (`REPORTS` in
`src/hardware/aura.rs` and `src/hardware.rs`). A module may assume single
threaded entry per DLL.

## 7. ID reservations (verified host message usage 2026-12-17)

Host WM_APP in use: `+1` (panels KEYBOARD_DOWN), `+8` (TRAY_CALLBACK), `+9`
(REOPEN), `+10` (window SCAN_DONE), `+11` (cooling SCAN_DONE),
`+16` (macros GAME_CHANGED), `+17` (macros RECORDING_DONE), `+18` (DPI_READBACK),
`+19` (headset READY), `+20` (headset TRAY), `+21` (cooling startup READY),
`+46` (led_pages POINTER_DOWN).

Host timer IDs in use: `1` (dpi_toast), `944` (cooling), `945` (window RESIZE),
`949` (cooling session, `cooling::SESSION_TIMER`), `950` (led_pages), `0x4741` ('GA', game_profiles), `0x4853` ('HS', headset),
`0x5247` ('RG', background refresh).

Reserved for modules (declared here before first use, decision D3):

- **WM_APP `0x0100..=0x07FF`** — module-to-host window messages.
- **Timers `0x4900..=0x49FF`** — module-owned `SetTimer` ids, allocated per module
  in 16-id blocks. The module never calls `SetTimer` itself: the host arms the id returned by op 14 (Commander: one 250 ms timer at `0x4900`, task 6 bridge).
- **Control ids `0x1000..=0x103F`** — module-owned owner-draw control ids
  (Commander: PoC button `0x1000`, fan cards `0x1010..=0x1017`, preset
  options `0x1020..=0x1027`, planner point EDITs `0x1029..=0x102E`, fixed
  EDITs `0x102F..=0x1030`, RUN button `0x1031`, planner labels
  `0x1032..=0x1036` — assigned 2026-12-15, step 5d).

## 8. UI surface (PoC + full Cooling port 2026-12-15; supersedes 07 §3 — decision D1)

Modules own page code, not just backend ops. The `ui_*` lifecycle rides the
**same v1 backend ABI and op table** as the hardware ops (decision D10): ops
14–20 below (§10). Pages are addressed by an **opaque `u64` handle** returned
by `ui_create` — never an HWND. The parent HWND crosses the boundary exactly
once, as a `u64` in `ui_create`, so the module creates its child controls
under the host window without the host ever handing over a pointer struct.
Proof harness: `Redline.exe check-module-ui` (`window.rs::check_module_ui`)
exercises the full lifecycle against the Commander PoC page (page 173,
standard STATIC + BUTTON controls, marker-file write on command, tick
counter on timer). The full Cooling page port (ops 21–25) is implemented on top
this ABI; the task 6 host bridge (`src/window/commander_bridge.rs`) forwards WM_TIMER/PAINT/DRAWITEM/COMMAND/SIZE through it.

Current hardcoded facts the registry mirrors (live source: `src/modules.rs`):

- Top nav (`window::navigation()`): System→106, Keyboard→103, Mouse→104, Headset→107,
  Macros→105. Nav icons (`appearance::nav_icon()`): Keyboard `\u{e92e}`, Mouse
  `\u{e962}`, Macros `\u{e945}` (Segoe Fluent Icons, MDL2 fallback); Lighting draws a
  custom motherboard icon; Headset draws its own.
- System pages + gating (`window::system_pages()`): Lighting 106↔Aura, Pump lighting
  179↔Pump, RAM lighting 178↔Ram, Cooling 173↔Cooling; Keyboard 103↔Keyboard;
  Mouse 104 + Mouse lighting 175↔Mouse; Mousepad 108↔Firefly; headset pages↔Headset.
- System tab row (tab-row block in `window.rs`): "Mobo Lighting" 176→page 106, "Pump
  lighting" 179, "RAM lighting" 178, "Cooling" 173; y=117, width=140, gap=8.
- Geometry standards (`src/window/appearance.rs`): `TAB_ROW_Y=117`,
  `TAB_CONTENT_GAP=24`; Save-and-apply 151×37 at margin 24 (margin constants in `appearance.rs`).

## 9. Theme tokens (verified: `src/window/appearance.rs`)

Colors are `0x00RRGGBB` (`rgb(r,g,b) = r | g<<8 | b<<16`): BACKGROUND `rgb(0,0,0)`,
FIELD `rgb(24,24,24)`, TEXT `rgb(245,245,245)`, SIDEBAR `rgb(8,8,8)`, SURFACE
`rgb(13,13,13)`, OUTLINE `rgb(40,40,40)`, MUTED `rgb(169,169,169)`, ACCENT
`rgb(255,83,92)`; design-token groups ACTION_*, NAV_*, STATUS_* and DESTRUCTIVE
`rgb(203,34,49)` (exact values: `appearance.rs`). Cuts: BUTTON 7, NAV 10,
CARD 12; button edge width 2. Fonts: Oxanium Bold (title/section/brand), Space
Grotesk (body), Consolas (data), Segoe Fluent Icons + MDL2 Assets (glyphs);
Bahnschrift fallback (font setup in `appearance.rs`). Token values must not change without
a decision-log entry (note beside the constants in `appearance.rs`).

## 10. Commander (implemented — Phase 2 backend + UI ops)

- One `RedlineCommander.dll` serving Pump + Cooling (mapping already exists in
  `hardware.rs`). USB: Corsair Commander ST `1b1c:0c32` (`src/main.rs` USB table);
  the host driver also accepts Commander Core `1b1c:0c1c`
  (`hardware/commander/src/wire.rs`).
- Read-only probe run 2026-12-15 on the installed unit (Q1 answered: hardware
  available). Enumerated HID interfaces: **if0 usage `FF42:0001`** and **if1
  usage `FF42:0002`** (Corsair vendor page `FF42`). Current host code binds
  **if0 only** (`wire.rs`) — all pump frames and fan readings travel
  over if0; if1 is unused today. Phase 2 ops are defined against if0 without
  changing wire frames.
- Q2 resolved: pump lighting **is** routed through the Commander (HID to
  `0x0c32|0x0c1c`, detection shared with Cooling) → it **moves to the Commander
  module**. `led_pages.rs` splits: pump layout/editor/state move, RAM page stays
  host-side. The split must not change wire frames.
- Q3 resolved (D8): Cooling exposes **lighting + fan curves only**; other
  firmware features are out of scope.
- **Phase 2 op table** (implemented 2026-12-15 in `hardware/commander`; all
  integers little-endian; a "path" is `u32 len` + NUL-terminated bytes exactly
  as op 1 emits them, so paths round-trip losslessly):

  | Op | Input | Output | Notes |
  |----|-------|--------|-------|
  | 0  | — | — | verify handshake |
  | 1  | — | `u32 count` + entries | entry = `u32 path_len`+path, `u32 name_len`+name (UTF-8), `u8 controller`, `u8 pump`; mirrors the host scan (vid `1b1c`, if0, pid `0c32`/`0c1c`/`0c2a`/`0c10`; Pro = controller-less hub) |
  | 2  | path + `u8 pump` | `u8 firmware[3]` + `u16×7` ports | passive pump topology read |
  | 3  | path + `u8 pump` | `u16×8` | one-shot sample; `0xFFFF` = channel absent (RPM ≤ 30000, coolant ≤ 1000 keep the sentinel unreachable) |
  | 4  | path + `u8 pump` + `u8 pump_module` + `u32` plan_len + plan + `u32` frame_len + RGB + `u8 has_color` (+3 B RGB) | — | start the fan/pump session; `pump_module` = host's Pump-device enable flag |
  | 5  | — | — | stop session; failure returns `-1` + message |
  | 6  | path + `u8 pump` + `u32 plan_len` + plan | — | live plan update; path must match the session |
  | 7  | — | `u8 present` (+`u16×8`) | take-latest session reading |
  | 8  | RGB bytes (mult of 3) | `u32 revision` | queue a pump frame |
  | 9  | `u32 revision` | `u8` (0 pending, 1 applied) | failed outcome → `-1` + message |
  | 10 | `u8 has_color` (+3 B) | — | ambient cooler color; no session = no-op |
  | 11 | — | `u8 active`, `u8 finished` | session status |
  | 12 | path | `u8` | session owns this path |
  | 13 | — | `u8 ready` (+`u8 firmware[3]` +`u16×7`) | session-cached topology (op 2 is busy while a session holds ACCESS) |
  | 14 | `u32 struct_size` | `u32 page_id`, `u8 device_bit`, `u32 button_id`, `u32 timer_id`, `u32 version` | module UI metadata (§8); PoC: 173 / 3 / `0x1000` / `0x4900` / 1 |
  | 15 | `u64 parent_hwnd` + path (dir) | `u64 page_handle` | `ui_create`: module makes its child controls under the parent |
  | 16 | `u64 page_handle` + `u32 page_id` + `u8 flag` | — | `ui_show`: `flag` 0=hide, 1=show, 2=show + force `has_hub` (host hub hint before any module session samples) |
  | 17 | `u64 page_handle` optionally followed by `u8 flags` and `u16×8` if bit 2 is set | — | Tick. No flags reads the module session. With flags: bit 0 = pump channels, bit 1 = host session active, bit 2 = one new host sample, bit 3 = legacy Read sensors button, left clear by hosts that poll automatically. Sample order and missing-value sentinel match op 3. |
  | 18 | `u64 page_handle` + `u32 command_id` | — | `ui_command` (WM_COMMAND forwarded) |
  | 19 | `u64 page_handle` + `i32 width` + `i32 height` | — | `ui_resize` (client size) |
  | 20 | `u64 page_handle` | — | `ui_destroy`; later lifecycle ops on the handle fail |
  | 21 | `u64 page_handle` + `u64 hdc` + `i32×4` rect + `u32 percent` + `u32 origin` | `u8 handled` | `ui_paint`: WM_PAINT/WM_PRINTCLIENT page body; host keeps BeginPaint/EndPaint + double-buffering |
  | 22 | `u64 page_handle` + `u32 ctl_id` + `u32 item_action` + `u32 item_state` + `i32×4` item_rect + `u64 hdc` + `u64 hwnd_item` | `u8 handled` | `ui_paint_item`: WM_DRAWITEM on a module-created control; `handled=0` → host draws its generic button |
  | 23 | `u64 page_handle` | `u32 len` + `len` bytes | `ui_export_plan`: reads the page's draft plan from the EDIT controls; validation errors use the common error buffer from §4 |
  | 24 | `u64 page_handle` + `u32 len` + `len` plan bytes | — | `ui_import_plan`: seeds the draft (host source switch / saved-plan load) |
  | 25 | `u64 page_handle` + `u8 slot` + `u32 len` + NUL-terminated UTF-8 | — | `ui_set_text`: pushes host status text into a planner label (slot 0 detail line, slot 1 message line) |
  | 26 | — | `u32 count` + entries | Like op 1, with the legacy plan key in place of the display name. Key format is uppercase four-digit USB product ID plus enumeration suffix, e.g. `0C32-1`. |
  | 27 | Controller path plus pump flag, then `u8 capture` | `u8 state`, `u16×8` sensor values, `u16×7` RGB port counts | State 0 = firmware and no sample; 1 = readable software mode; 2 = snapshot taken and firmware return verified. Unknown values use `0xFFFF`. Capture 0 never wakes the device. Capture 1 reads sensors and RGB topology. Capture 2 takes a shorter, sensors-only reading and returns unknown RGB counts. Both use the same lock, make no duty or light changes, and verify firmware restoration after temporary ownership. |
  | 28 | Controller path plus pump flag | 3 firmware version bytes, 7 mode bytes, 7 LE fixed-duty values | Read-only firmware fan table. Supported liquid cooler in firmware mode only. Temporarily enter software mode and verify return. Table order is pump followed by fans 1–6. |
  | 29 | Controller path plus pump flag | Two 216-byte diagnostic records | Read-only curve selector probe on Commander ST 2.0.19. Each record contains selector, two type bytes, LE u16 received length, and space for up to 211 bytes of captured data. An unsuccessful read has type FF FF. The controller must enter and return to firmware control as for op 28. The probe establishes readback only. |

  Plan = 12 or 14 LE `u16`s in `cooling-plans.txt` value order (6 presets,
  6 curve values, optional fixed_percent + fixed_rpm). `build.cmd` publishes
  `Hardware/RedlineCommander.dll` next to the exe. The host bridge in
  `src/window/commander_bridge.rs` uses the UI ops and loads the DLL when Cooling
  first opens. The host now delegates detection, telemetry, fan control, and
  Pump Lighting to the same DLL (D13). A separate loader reference remains
  alive while the controller worker runs. `check-module-ui` exercises the UI
  and dashboard without hardware. Unknown ops fail without opening a device (§4).

  **Paint addendum (ops 21–22, decision D11, 2026-12-15).** Ops 14–20 cover
  lifecycle + `WM_COMMAND` only; the full Cooling page port additionally needs
  page-body paint (`cooling::paint(dc)` from the dashboard `WM_PAINT`) and
  owner-draw buttons (`WM_DRAWITEM` → `cooling::draw_button`,
  `window.rs`). Rules pinned here, amending D10's "no owner-draw until
  the full page ports":

  - **Handle lifetime** — every window/GDI handle (`HDC`, `HWND`, `HFONT`,
    `HBRUSH`, `HANDLE`) crosses the boundary only as a per-call `u64` input, is
    valid only for the duration of the call, is never retained by the module
    across calls, and is never destroyed by the module unless the module created
    it. This generalizes D10's "parent HWND crosses once" to all handles.
  - **Paint ownership** — the host keeps `BeginPaint`/`EndPaint`/`ValidateRect`
    and double-buffering (Cooling paints buffered); the module draws only into
    the supplied DC. `SaveDC`/`RestoreDC` within the call is allowed (mirrors
    `scale::paint`). `rect`/`percent`/`origin` mirror the host's scale context.
  - **WM_DRAWITEM ownership** — the host forwards only drawitems whose control
    came from op 15 (`ui_create`); everything else stays on the host path.
  - **WM_CTLCOLOR\* stays host-side** — `appearance::paint` is control-ID based
    and page-independent, so the module reuses the host's `LABEL_*` ids for
    standard-styled controls and gets identical coloring for free.
  - **Fonts** — the module embeds the same theme TTFs (Oxanium Bold, Space
    Grotesk) in its own crate, registers them `FR_PRIVATE` via
    `AddFontResourceEx` and creates its own `HFONT`s at the same faces/sizes as
    the host `appearance` constants; host font handles never cross, module fonts
    are freed on the module cleanup path.
  - **Rect encoding** — op 21 `rect` is `[x, y, width, height]` (the host
    passes the client rect as `(0, 0, width, height)`); op 22 `item_rect` is
    the raw `WM_DRAWITEM` `rcItem` (`left, top, right, bottom`, parent
    coordinates) and the module draws from the DC origin as `[0, 0,
    right - left, bottom - top]`.
  **Draft addendum (ops 23–25, step 5d, 2026-12-15).** The ported Cooling page
  ships the host planner's standard EDIT controls (point/fixed fields), the RUN
  button and the planner labels (ids §7), all created in op 15. Their values
  never cross the ABI as strings: op 23 `ui_export_plan` reads the eight EDITs,
  validates the draft and returns plan bytes. The host saves those values and
  uses ops 4/6 for starting or updating the DLL session. Use firmware uses op 5
  and waits for the worker. Op 24 `ui_import_plan` seeds the draft from
  bytes (source switch / saved-plan load). Op 25 `ui_set_text` pushes host
  status text into the detail/message labels. Standard control paints and
  `WM_CTLCOLOR*` stay host-side (the contract rule above, unchanged).

## AIO RGB descriptor (v1)

`RedlineAio.dll` is selectable through the existing `pump` marker and shares the
current `RedlineCommander.dll` controller dependency. Commander-only installs omit
the AIO DLL. The descriptor never opens a physical controller.

| Op | Input | Output |
|---|---|---|
| 0 | Empty | Empty handshake |
| 1 | Empty | `u8 version, binding, default_count, layouts, legacy, id_len`, model ID, and layouts |
| 2 | `u8 firmware[3]`, `u16 ports[7]`, `u16 frame_count` | Empty on accepted model and RGB topology |

Binding `1` is the existing shared Commander transport. Each layout contains
`u8 count` followed by `count` records of `u16 x, u16 y, u8 zone`. Coordinates
are in the host map's logical rectangle. Zones are general, center, perimeter,
and extra, with values 0–3. The host bounds layout count, total points, ID and
coordinates. Commander's transport independently validates the physically
verified topology and keeps the active firmware ownership checks in force.
Tagged pump presets use an `aio-model <model-id>` header above the original
count and colors. Untagged presets require the module's explicit legacy flag.

## 11. Versioning

- Additive ops within `redline_backend_v1` are fine; document them here.
- Breaking ABI change ⇒ new entry point (`redline_backend_v2`); the host loader is
  entry-name generic (`Module::call` in `hardware.rs`).
- New module crates join `[workspace] members` in the root `Cargo.toml` and follow
  the `hardware/<name>/src/lib.rs` + `#[path = "../../backend.rs"]` pattern
  (`hardware/aura/src/lib.rs`).