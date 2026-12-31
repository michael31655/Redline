# Redline Module Contract (v1)
> Start here for current state / next steps / rules / gotchas: `docs/modular/START.md`.

Status: **draft, governing**. Written 2026-12-15 against `8c20ec2`.
Where this differs from `docs/handoffs/07_MODULE_SPLIT_STRATEGY.md`, this file wins
(decision log: `docs/modular/PROGRESS.md` D1/D2). Original line references are from that baseline. The module inventory includes later additions. §7/§8/§10 were
re-verified against the module implementation during the task 6 host-bridge reconciliation (2026-12-15).

## 1. Branch and repo rules

- Use the [verified `astra` checkout](../../PROJECT_HANDOFF.md#starting-a-session).
- Main includes checkpoint `28476f4`. Keep the predecessor branch retired.
- Stage validation under target/validation/astra, never over the live release.

## 2. Physical layout and loading (verified: `src/hardware.rs`)

- Portable exe `Redline.exe`; modules live in `Hardware\*.dll` next to the exe.
- Loading: `LoadLibraryExW` with `LOAD_LIBRARY_SEARCH_SYSTEM32`
  against `<exe dir>\Hardware\<file>` (`hardware.rs`).
- Managed installs drop `catalog-v1` + one `{device}.module` marker per selected
  device. The catalog contains 1 and each selected marker contains its
  device key. Selection::at validates both. A missing catalog with leftover
  markers or an invalid or unreadable catalog disables hardware. With a
  valid catalog, each missing, unreadable or invalid marker disables only
  its own role. A portable copy without any markers enables all devices.
  Pump access requires both a valid AIO module and the Commander transport.
  Cooling remains usable independently of the AIO.
- Catalog keys (`hardware/catalog.txt`): `aura`, `keyboard`, `ram`, `mouse`, `pump`,
  `cooling`, `firefly`, `headset`. Device bit order in the enable mask is the
  `Device` enum declaration order (`hardware.rs`) — changing that order is a
  change to internal masks and ABI metadata. The marker filenames are string keys.

## 3. Module inventory (verified: `src/hardware.rs`)

| Device(s)      | DLL                     | Entry point             | ABI    |
|----------------|-------------------------|-------------------------|--------|
| Aura           | `RedlineAura.dll`       | `redline_backend_v1`    | v1     |
| RAM            | `RedlineRam.dll`        | `redline_backend_v1`    | UI v3  |
| Headset        | `RedlineHeadset.dll`    | `redline_backend_v1`    | v1 (§13) |
| Mouse (Naga)   | `RedlineNaga.dll`       | `redline_backend_v1`    | v1 (§12) |
| AIO RGB model  | `RedlineAio.dll`         | `redline_backend_v1`    | v1 (model descriptor and guard) |
| Pump + Cooling | `RedlineCommander.dll`  | `redline_backend_v1`    | v1 (exists since 2026-12-15 — ops in §10) |
| Keyboard       | `RedlineKeyboard.dll`   | `redline_keyboard_v1` and `redline_backend_v1` | frozen HID plus layout op 32 and inventory op 33 |
| Firefly        | `RedlineFirefly.dll`    | `redline_firefly_v1` and `redline_backend_v1` | frozen HID plus layout op 32 |

### USB model inventory

Windows `list` obtains supported models from the selected DLLs. Aura,
Keyboard and Commander use `redline_backend_v1` op 33 with empty input.
Pump alone requires the AIO model and Commander transport and requests
only pump-capable models with `[1]`. Both features together query Commander
once. Missing or malformed replies contribute no models. The other roles
retain their existing model operations. This lookup grants no device access.

The encoder checks the entire list and output capacity before writing.
The response starts with version `1` and a count of 1 to 8, both u8.
Each record contains a nonzero u16 vendor ID, a u16 product ID (both little
endian), one byte of length and 1 to 64 bytes of UTF-8 display name.
Reject duplicate ID pairs, blank or control-bearing names, malformed lengths
and trailing bytes. A complete reply fits in 554 bytes. See `hardware/inventory.rs`
and `src/hardware/inventory.rs`. The CLI separately enumerates attached HID
devices, so only exercise the metadata calls offline.

### Aura operations

The Pump choice includes the optional AIO model DLL and the shared Commander transport. Cooling alone needs the Commander transport. Aura operations are topology (0), runtime RGB (1), legacy firmware snapshot
(2) and save (3), plus shutdown capabilities/identity (4) and guarded shutdown
save (5). Op 4 takes empty input and returns the legacy 10-byte identity and
layout followed by a capability byte (bit 0 logo, bit 1 header 3). Op 5 takes
that 11-byte token, a one-byte selected-zone mask, and logo and header RGB
triples. It revalidates the token and writes the selected shutdown-bank
reports before a single commit. Operations 2–5 remain for older hosts.
The current host uses 0 (CLI), 1, 6, 7, 8, 9 and 33. Op 7 takes empty input and returns the
8-byte controller identity. The host records each completed setup in its settings folder, outside the shareable preset data and calls op 6 automatically for a controller that is new to
Redline. Op 6 takes that identity as input and no output, and verifies identity,
firmware, and topology before one lighting-settings commit. The original
empty-input op 6 is retained for compatibility.

### Motherboard editor

The DLL declares its zones. The host constructs the shared Win32 controls.
Keep the EXE and DLL together. An older DLL without op 8 leaves Mobo Lighting
unavailable for editing. No fallback guesses which zones exist.

- **Ops 10 and 11** take exactly 14 bytes and return zero bytes. First eight are the op 7 path identity, then three RGB bytes each for logo and header 3. Only `AULA3-AR32-0309`, two onboard LEDs and three headers qualify. Both operations require live approval. Op 10 sends temporary normal-bank static effects and colors. Op 11 adds one settings commit and is reserved for the explicit preview-confirmed experiment. Neither sends a shutdown-bank command. Op 6 remains for ABI compatibility and is no longer called on editor startup. See the [test procedure](../handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial).
- **Op 8** takes empty input and returns a bounded, hardware-free description.
  The host offers 512 bytes and reads exactly the returned length. First two
  bytes are version 1 and zone count (1–4). Each string starts with its byte
  count (u8) followed by UTF-8. The fields in order are page detail (96 bytes
  max), heading (32), competing app token (24), detection hint (112) and
  unavailable message (96). Each zone has one profile slot byte, a caption
  (24) and a picker title (48). Reject invalid or blank strings, controls,
  duplicate slots, duplicate captions or titles, trailing data and truncation.
  Slot 0 is the optional logo. Slots 4–6 are headers 1–3. Order controls
  header placement only. The assignment of profile slots never changes.
- **Op 9** takes empty input and exactly four output bytes. This is a real
  controller query, restricted to discovery on the report worker. Position
  0 is logo, positions 1–3 are physical headers in order. Zero means
  unavailable, 1 means Ready (logo only), 2 means Unknown and 3 means
  Connected (headers only). Other combinations invalidate the whole reply.
  A zero Gen 2 count does not establish absence of a Gen 1 strip.
- **Op 1** retains its 25-byte payload and existing color offsets. The host
  clears all non-board masks and colors. The DLL independently restricts
  decoding to described slots and skips empty requests. Profile merges
  retain unadvertised zones, separate device settings and LED counts.

See the [module guide](MODULE_GUIDE.md#motherboard-module) before replacing a board.

### Role check before dispatch

Every packaged DLL exports C function redline_module_role_v1() returning
a u64. Its little-endian bytes must match the eight ASCII bytes listed
in Device::binary in src/hardware.rs. export_role! emits a constant.
The loader releases a missing-role or wrong-role DLL before dispatch.
Never probe hardware for identity here. Op 0 can access hardware in some
modules. This check catches packaging mistakes after LoadLibrary and
provides no authentication of untrusted code. Keep the whole release together.
Pump-only selection authorizes the cooling transport role, independently
of the Cooling feature. RAM requires role `ram_ui03` and its v3 editor metadata.

Read the [shared hardware export preconditions](../handoffs/08_MODULE_SAFETY.md)
before changing an export. That handoff is also the Rust documentation for
the three unsafe entry points.

## 4. v1 backend ABI (`hardware/backend.rs`, `export_backend!`)

```c
int redline_backend_v1(uint32_t operation,
                       const uint8_t *input, uint32_t input_len,
                       uint8_t *output, uint32_t output_len,
                       uint8_t *error, uint32_t error_len);
```

- Host owns every buffer; success returns output byte count `>= 0`; failure returns
  `-1` with a NUL-terminated message when the error buffer is present and nonempty.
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
- Firefly: `redline_firefly_v1(operation, rgb, message, capacity) -> u32`
  (`src/hardware/firefly.rs`). Probe 0 opens an interface. Write 1 uses
  little-endian RGB in the low three bytes, including black.
- The two HID command tables remain frozen (decision D6). Windows Firefly
  needs a matching DLL even in portable mode. Non-Windows uses the same
  protocol source directly.

### Mousepad editor

Firefly backend op 32 accepts empty input, never calls HID and returns at
most 512 bytes. This is a separate symbol from the legacy device commands.
The Windows adapter checks the `mousepad` role and both exports for the editor.
An old command-only DLL can still serve legacy probes and solid writes.
It cannot supply the editor or an identification record for `list`.

1. Version byte 1, nonzero USB vendor and product IDs as little-endian u16.
2. Model name, competing app and page description. Each is UTF-8 with a
   one-byte length prefix. Maximum lengths are 48, 24 and 96 bytes respectively.
   Reject blank labels and control characters.
3. Horizontal glow radius 1 to 190 and layer count 1 to 24, one byte each.
4. Exactly that many 11-byte layers in paint order. Four little-endian i16
   fields hold x, y, width and height relative to the stage center. Fit each
   positive rectangle in x -260 to 260 and y -117 to 117. Three bytes follow
   for shape, fill and edge. Shape 0 draws a block. A positive bevel cannot
   exceed half the shorter side. Shape 255 draws one to four slashes in a
   rectangle 6 times the count plus 2 wide and 10 high.
5. Ink values 0 through 5 are outline, edge, field, surface, full draft RGB
   and dim draft RGB. Require a full draft fill. Reject unknown ink, truncation
   or trailing data. See `hardware/firefly/src/wire.rs` for shared constants.

Keep device-specific data in `hardware/firefly/src/model.rs`. Only tests and
non-Windows builds include that file in the host. Windows keeps the install
catalog for `list-modules` and status labels independent of USB discovery.

### Keyboard editor descriptor

Keyboard backend op 32 takes no input and returns at most 4096 bytes.
It never touches HID. Version 1 starts with byte 1, model string, key
count (1 to 144), then keys in tab order. Each key has one slot byte,
four little-endian u16 values (left, top, width, height), full label,
compact width threshold byte, and compact label. Strings are byte-length
prefixed UTF-8, 64 bytes maximum for model, 16 for each label. Slots
must be unique in 0 to 143. Rectangles must fit a 1128 by 273 canvas,
have positive area and never intersect. Reject extra or incomplete data.
The host owns copied values and releases the DLL after reading. No wire
pointers or layout data are kept in the tray.

## 6. Threading

Module::call dispatches without a global host lock. UI calls normally
originate on the GUI thread, and hardware operations can run on workers.
Treat the DLL entry as concurrent. Aura and keyboard serialize report
sequences with host locks. Commander protects controller ownership and UI
state in its DLL. RAM keeps its own page registry lock. It never opens a bus device.

## 7. ID reservations (verified host message usage 2026-12-17)

Host WM_APP in use: `+1` (panels KEYBOARD_DOWN), `+8` (TRAY_CALLBACK), `+9`
(REOPEN), `+10` (window SCAN_DONE),
`+16` (macros GAME_CHANGED), `+17` (macros RECORDING_DONE), `+18` (DPI_READBACK),
`+19` (headset READY), `+20` (headset TRAY), `+21` (cooling startup READY),
`+46` (led_pages POINTER_DOWN). Module-to-host `WM_APP+0x100` (0x8100) is the
RAM module's LED-pointer message (D16): its subclassed LED buttons post it to
the dashboard with dashboard x/y in `l`, and the bridge routes it into op 26.
WM_APP+0x101 is retired with the old physical preview worker. The old
Cooling scan message +11 is retired. Each editor receives its own result.

Host timer IDs in use: `1` (dpi_toast), `944` (cooling), `945` (window RESIZE),
`949` (cooling session, `cooling::SESSION_TIMER`), `950` (led_pages), `0x4741` ('GA', game_profiles), `0x4853` ('HS', headset),
`0x5247` (background refresh), 951 (Save feedback), 0x4d43 (macros),
and 0x5245 (recording).

Reserved for modules (declared here before first use, decision D3):

- **WM_APP `0x0100..=0x07FF`** — module-to-host window messages.
- **Timers `0x4900..=0x49FF`** — module-owned `SetTimer` ids, allocated per module
  in 16-id blocks. The module never calls `SetTimer` itself: the host arms the id returned by op 14 (Commander: one 250 ms timer at `0x4900`, task 6 bridge).
- **Control ids `0x1000..=0x103F`** — module-owned owner-draw control ids
  (Commander: reserved base `0x1000`, fan cards `0x1010..=0x1017`, preset
  options `0x1020..=0x1027`, planner point EDITs `0x1029..=0x102E`, fixed
  EDITs `0x102F..=0x1030`, RUN button `0x1031`, planner labels
  `0x1032..=0x1036` — assigned 2026-12-15, step 5d).
- **Control ids `0x1040..=0x105F`** — RAM Lighting (assigned 2026-12-17,
  decision D16): LED buttons `0x1040..=0x1057` (slot n = LEDs n*6..n*6+6),
  Choose color `0x1058`, Select all `0x1059`, DIMM groups
  `0x105A..=0x105D`. The RAM editor and Pump editor each own their swatch.
  Retire shared EDIT 1302. Shell footer 1450 maps to 1300 for both pages.
  Viewport 1451 is distinct from Headset 107.
- **Timers `0x4910..=0x491F`** are reserved for RAM. Op 14 advertises
  `0x4910` for compatibility. No RAM timer runs. Op 17 refreshes labels on
  background scan completion. Timer 950 belongs to Pump.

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

Win32 COLORREF tokens are `0x00BBGGRR` (`rgb(r,g,b) = r | g<<8 | b<<16`): BACKGROUND `rgb(0,0,0)`,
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
- Q2 resolved: Pump Lighting uses the shared Commander transport. D14
  keeps the generic editor in the host and moves the layout and model
  checks to RedlineAio.dll. RAM uses a separate editor DLL.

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
  | 7  | — | `u8 present` (+`u16×8`) | copy the latest session reading when available |
  | 8  | RGB bytes (mult of 3) | `u32 revision` | queue a pump frame |
  | 9  | `u32 revision` | `u8` (0 pending, 1 applied) | failed outcome → `-1` + message |
  | 10 | `u8 has_color` (+3 B) | — | ambient cooler color; no session = no-op |
  | 11 | — | `u8 active`, `u8 finished` | session status |
  | 12 | path | `u8` | session owns this path |
  | 13 | — | `u8 ready` (+`u8 firmware[3]` +`u16×7`) | session-cached topology (op 2 is busy while a session holds ACCESS) |
  | 14 | `u32 struct_size` | `u32 page_id`, `u8 device_bit`, `u32 button_id`, `u32 timer_id`, `u32 version` | module UI metadata (§8); require 173 / 3 / `0x1000` / `0x4900` / 1 |
  | 15 | `u64 parent_hwnd` + `u32 1` + NUL | `u64 page_handle` | `ui_create` accepts a legacy directory field but ignores its contents |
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
  | 30 | — | — | Request session stop and wake the worker. Keep this module loaded until op 11 reports completion, then join with op 5 and check the result. A successful request does not confirm firmware return. |
  | 33 | empty or one byte `1` | [USB models](#usb-model-inventory) | Empty lists all known controller models. `1` limits the list to pump transports. |

  Plan = 12 or 14 LE `u16`s in `cooling-plans.txt` value order (6 presets,
  6 curve values, optional fixed_percent + fixed_rpm). `build.cmd` publishes
  `Hardware/RedlineCommander.dll` next to the exe. The host bridge in
  `src/window/commander_bridge.rs` uses the UI ops and loads the DLL when Cooling
  first opens. The host now delegates detection, telemetry, fan control, and
  Pump Lighting to the same DLL (D13). A separate loader reference remains
  alive while the controller worker runs. `check-module-ui` exercises the UI
  and dashboard without hardware. Unknown ops fail without opening a device (§4).

  **Cooling editor ownership.** The Commander DLL is the sole editor.
  The bridge validates the complete 17-byte descriptor. The host forwards
  page and item painting to ops 21 and 22. A missing or incompatible editor
  disables its footer and leaves other pages operational. Both sides compile
  `hardware/cooling_plan.rs` for profile and ABI validation. Only Commander
  computes preview curves and duty targets.

- **Handle lifetime** — the module can retain its parent HWND from op 15
    until the page is destroyed. HDC and item HWND values supplied for paint
    are borrowed for the call. The module cleans up its own windows and GDI
    resources.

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
    Grotesk) in its own crate, registers them in memory via
    `AddFontMemResourceEx` and creates its own `HFONT`s at the same faces/sizes as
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

## RAM Lighting module (Astra revision to D16)

The hardware/ram Rust crate owns the page, SMBIOS scan and optional [installed RAM transport](../audits/19-admin-ram-startup.md).
Setup maps `Device_ram` to `RamBackend` and `Marker_ram`. The portable ZIP
always includes the DLL. The loader requires `ram_ui03` before dispatch.
`src/hardware/ram.rs` checks every op 14 field before inventory or page creation.
The shared v1 function signature is unchanged. Do not load old RAM binaries.
The host bridge keeps the picker, ram-leds.txt, preset export and mode-dependent save button. Operations 0, 1, 2 and 4 always return a preset-only error. The page
command format remains little-endian and has a 16 KiB buffer limit.

| Op | Input | Output | Notes |
|----|-------|--------|-------|
| 3 | Empty | `u8 states[4]` | SMBIOS scan: 0 editable/unknown, 1 empty, 2 Corsair RGB, 3 other RAM; errors when Windows exposes no memory table |
| 14 | `u32` value 4 | 17 B, page 178, device bit 2, button `0x1040`, timer `0x4910`, version 3 | metadata |
| 15 | parent HWND `u64`, `u32 len` + NUL-terminated UTF-8 dir (accepted, never read) | `u64` handle | ui_create |
| 16 | handle, `u32` page, `u8` visible | Empty | Show reads the cached inventory, refills labels and resets status |
| 17 | handle plus four op 3 bytes, or just handle if unavailable | Empty | Update labels only. Reject invalid states. Keep edits and selection intact |
| 18 | handle, `u32` command id | `u8` picker flag | 1 = host must open its color picker (PICK with a selection) |
| 19 | handle, `i32` w, `i32` h | Empty | ui_resize no-op (panels::scale relayouts captured children) |
| 20 | handle | Empty | ui_destroy |
| 21 | handle, `u64` hdc, rect `[x, y, w, h]`, `u32` percent, `u32` origin | `u8` handled | ui_paint (host transform already active: 100/0) |
| 22 | handle, `u32` ctl, `u32` action, `u32` state, rcItem `[l, t, r, b]`, `u64` hdc, `u64` hwnd | `u8` handled | ui_paint_item; ALL/GROUP answer 0 → host generic button |
| 23 | handle | 76 B: `u32` selection mask + 72 frame bytes | ui_export |
| 24 | handle + 72 frame bytes | 76 B mask + frame | ui_import (seed/commit from the picker snapshot) |
| 25 | handle, `u8` slot (0 hardware, 1 status), `u32 len` + NUL-terminated UTF-8 | Empty | ui_set_text |
| 26 | handle, `i32` percent, `u8` modifiers (MK_CONTROL = 8), `i32` x, `i32` y | `u8` started | drag_begin (dashboard coords) |
| 27 | handle, `i32` percent, `i32` x, `i32` y, `u8` finished | `u8` active | drag_update |
| 28 | handle | Empty | drag_cancel |
| 29 | handle, `u8` has (+ 3 RGB bytes when set) | 76 B overlay mask + frame; empty when `has` = 0 | pick_preview |
| 30 | handle, `u64` hdc | Empty | paint_marquee (dashboard client coords, after host paint) |
| 31 | `u8` slot mask 1 through 15 and 72 RGB bytes | Empty | Approved administrator mode only. Four six-LED groups. Never invoke a valid request offline. |

Host bridge contract: `owns_command` = `0x1040..=0x105D`; pointer messages
arrive as `WM_APP+0x100` on the dashboard. The editor has no timer. Host timer `0x4911` polls the RAM worker only during pending transfers.
The scan worker caches the four bytes or the unavailable result in the host.
Before scan completion there is no delivery. On opening or returning to the
page, send the cached result again. The page and picker retain the same
module handle. Destroy page controls with op 20 before unloading. Check
reply capacity before creating controls or changing an edit.

## 11. Versioning

- Additive ops within `redline_backend_v1` are fine; document them here.
- Breaking ABI changes need a new entry point and explicit host support.
  Module::call resolves redline_backend_v1 today.
- New module crates join `[workspace] members` in the root `Cargo.toml` and follow
  the `hardware/<name>/src/lib.rs` + `#[path = "../../backend.rs"]` pattern
  (`hardware/aura/src/lib.rs`).
## 12. Naga

On Windows the mouse feature loads Hardware/RedlineNaga.dll. There is no HID
fallback. The host bridge in hardware/naga.rs owns profile storage, serial
matching, backups and rollback. It holds a report lock across onboard edits.
The DLL owns interface selection, packets, retries and readback. Keep it
loaded for the entire session, including the DPI monitor. No OS handle crosses
the boundary. See hardware/naga/src/wire.rs and protocol.rs.

- The Windows host compiles `hardware/naga/src/profiles.rs` for file parsing,
  slot selection and cycling. The DLL alone compiles the model-specific
  rules in `hardware/naga/src/model.rs` in production Windows builds.
  `descriptor.rs` decodes and caches the model. `wire.rs` fixes capacities
  and operation numbers. The host supports up to five DPI stages, 12
  replacement triggers, four local binding profiles, ten top callouts and
  three side plates of up to 12 targets. A different feature set or recovery
  format can require an ABI revision. Keep recovery storage model-specific.
- `apply_saved_naga_dpi` in the host uses volatile DPI alone when no
  onboard backup exists. A backup requires matching serial and button
  assignments. Keep the report lock and the same session through read,
  write, activation and any rollback. Skip op 9 for identical snapshots.
  On changed stages, attempt to restore the previous snapshot on a write
  or activation failure. This does not undo a saved profile file.
- Offline ops 0 and 11 return RLNAGA01 and the raw-input VID/PID as two LE u16s.
- Op 12 is a hardware-free editor query with empty input and a 2048-byte
  host buffer. Version 1 has a byte version and top count followed by each
  callout (right flag, row, anchor X and Y, input code, physical source,
  label). Zero input or source means unavailable. Then a plate count and
  each plate's key count followed by records of source, known input or zero,
  and four LE u16 coordinates (left, top, width, height) inside 282 by 232.
  A count and list of source/label pairs define the onboard picker order.
  Counts and IDs are bytes. Labels have a byte length and at most 48 UTF-8
  bytes. Reject conflicting sources, invalid rectangles, unexpected DPI
  defaults and trailing data. Missing maps leave the software DPI editor
  available and disable map-dependent onboard writes.
- Op 13 renders a 176 by 264 top-down premultiplied BGRA image in 12
  strips. Input is four bytes (zero-based strip index, R, G, B). Output
  is exactly 15,488 bytes per strip (22 rows). It never opens a device or
  locks the session table. Cache a completed bitmap only for the open
  editor. Never keep an extra module reference after the view closes.

### Offline mouse operations

Operations 14 through 21 take no session token and never enumerate USB.
Op 14 is required along with the original identity operations. Keep the
host and DLL matched. An older build does not support these queries.

| Op | Input | Output |
|---|---|---|
| 14 | Empty | Exactly 128 bytes of caller capacity. Returns the used description length. |
| 15 | Count, zero-based active index and five LE u16 DPI values. Zero means unused. | 38 device bytes. Compact holes and mirror both axes. Reject a missing active value. |
| 16 | 38 stage bytes | Empty on a restorable stage snapshot. |
| 17 | 38 stage bytes followed by four ten-byte bindings | Empty on valid recovery data. Previous, next in slot 2 then slot 1, with matching distinct sources. |
| 18 | Previous and next source bytes | 40 bytes of DPI pair assignments in snapshot order. |
| 19 | Source and zero-based replacement key | 20 bytes of trigger assignments for slots 2 and 1. |
| 20 | One to twelve 22-byte records, each with source, key and two original bindings | Empty on valid originals. Host also checks duplicate sources and keys before restore. |
| 21 | Previous, next and two slot-1 readbacks | One byte. 1 means the pair still matches. 0 means changed. Malformed data fails. |

Op 14 starts with six bytes for version 1, supported stage count, initial
index, trigger capacity, default previous and next sources. Nine LE u16s
hold VID, PID, minimum, maximum and five defaults. The packed Windows slider
range requires 1 through 32767. Next come 32 bytes of source bits, low bit
first per byte, then two byte-length-prefixed UTF-8 labels for model and
competing app, limited to 48 and 22 bytes. No trailing bytes. Match VID/PID
to op 11. Require op 12 choices to cover exactly the allowed mask, with the
default pair first. Require the same descriptor across later module loads.
A missing map alone still permits DPI editing. Missing or incompatible
model data blocks mouse control and leaves the mousepad reachable.

### Mouse hardware session

- Op 1 opens one matching interface and returns an opaque eight-byte session.
  Prefix all subsequent requests with that token. Op 2 releases it.
- Op 3 returns a UTF-8 serial into a 512-byte buffer. Read the serial before
  onboard writes. Ops 4/5 read/set volatile X and Y as two LE u16s. Op 6 sets RGB.
- Ops 7/9 read/write a 38-byte onboard stage snapshot in device order.
  Op 8 reads a ten-byte binding by slot and source. Op 10 writes up to 24
  unique ten-byte bindings. Check the whole batch before sending any report.
- Test without hardware first. Only after approval verify DPI hotkeys and
  recovery with a known serial. Do not import another mouse's backups.

The first two onboard picker entries are the previous/next physical DPI
sources. Bind the map and pickers to one validated editor snapshot. They
must agree even when discovery order changes. Stage readback gives axes,
not an index. Keep the active stage in equality comparisons. A complete
transaction uses one open interface. Never re-enumerate for rollback.

## 13. Headset

The headset selection includes Hardware/RedlineHeadset.dll. The host bridge
in src/window/headset/device.rs passes bounded values only. The UI, opt-in,
exact Windows microphone selection, playback EQ, capture boost and spatial
sound stay with the host and audio components. No receiver pairing writes.

- The DLL classifies playback and capture in `audio_identity.rs`.
  `src/window/headset/audio/playback.rs` enumerates active render devices
  independently of capture and the HID reader. Accept up to one receiver
  and one wired output. Reject duplicate modes and conflicting hardware
  IDs. A generic Slipstream label alone cannot authorize EQ.
- Setup visits both active targets. A helper invoked for a save compares
  its own fresh enumeration with the requested output set. Do not use
  arguments as registry paths. Only already-bound, identifiable unplugged
  outputs may remain in the shared Equalizer APO Device filter. Never bind
  a disconnected output. No HID ABI or preset format change.

- See `hardware/headset/src/wire.rs` for IDs and `device/session.rs` for
  packing. Validate capacities before opening devices or changing modes.
  Multi-byte host integers are little-endian. Op 0 returns RLINEHS1
  without HID access. Ops 1–3 read receiver identity, battery and combined
  status. Op 4 applies brightness and sleep with readback and rollback.
  Op 5 determines the transport. Probe the receiver first and require a
  valid headset response. Allow USB fallback on an absent or offline radio.
  Keep the USB IDs in hardware/headset/src/identity.rs and model-specific
  Windows endpoint recognition in audio_identity.rs. Ship the new metadata
  operations with the matching host.
- Firmware owns mute by default. In headset-preferences.txt field four
  hides the active LED. Store logo permission as `0` or `1` in
  `headset-logo-control.txt`, slot 22, preset 17. Read the development
  fifth field only as a fallback. Saving Headset splits it for rollback.
  Missing means off. Import Preset preserves
  local opt-in. Load Profile reports a new opt-in during review. Require
  a fresh session at each reconnect. Empty op 30 prepares only wireless,
  empty op 38 only USB. Both return the eight-byte token. Recheck the live
  link at preparation. Older DLLs must reject USB requests. Never retry
  them as wireless requests. Use one matching control and one matching
  button collection on interface 3 of the selected product. Commands use
  FF42:1 and button events use FF42:2. Require report 3 input in the USB
  descriptor before takeover. Reject ambiguous input. The direct USB
  target is 8, wireless headset target 9. Match replies to the low bit of
  the target. Wired software control reports `03 00 02 01` on press and
  `03 00 02 00` on release. See the [live check](../handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led).
  Ops 31–36 require the session token. Preserve the endpoint mute state across
  op 31 takeover and op 32 light initialization. Discard stale presses before
  op 31 only. Op 33 polls presses and battery. Its USB-only response
  `00 FF 00 01` signals confirmed radio return with no pending button.
  End the session cleanly and rediscover. Other invalid replies remain errors.
  Op 34 updates LEDs (0 active dark, 1 muted red, 2 active green),
  35 applies device settings and 36 returns control. During a session the DLL
  rejects competing HID work. Keep it loaded until handback is attempted.
- Op 37 recovers wireless and op 39 recovers USB. Both take no payload
  and return one byte (0 untouched, 1 restored). The host checks the
  matching capture endpoint and competing processes. The DLL requires an
  unlocked 24-byte receipt matching the current control collection fingerprint
  and boot estimate. Under `%LOCALAPPDATA%/Redline`, `mic-session-v1` covers
  wireless and `mic-session-usb-v1` covers wired. Never let one link
  replace or authorize the other's recovery. Store only after takeover.
  Exclude it from profile save, restore, backup and import. This is runtime
  state, never a persisted LED preference. Recovery must only return to
  firmware, never take control. An absent, locked or mismatched receipt
  does not authorize recovery. The check cannot prove which application
  controlled the headset after Redline exited.
- Status is 11 bytes. The battery triple contains percent, charging and
  wireless. Next come polling Hz as a two-byte integer (zero unknown),
  three settings bytes (brightness, sleep enabled, minutes) and a receiver
  triple (receiver identity state, USB identity state, link). Op 1 accepts
  a one-byte link-check flag. Op 4 accepts the settings triple. Brightness
  255 means omitted. Sleep 255 with zero minutes means omitted. Reject
  empty edits. Convert Bragi polling enums to Hz before returning them.
- The eight-byte token prefixes ops 31–36. Op 33 takes a wait flag and
  returns press count followed by the battery triple. Op 34 takes muted
  plus logo RGB. Op 35 takes the settings triple. Wait for at most one
  event then drain already queued events. Preserve holds across polls.
  Keep the command collection (report 1) separate from events (report 3).
- Some receivers retain an RGB handle after handback. Only on explicit
  open rejection with status 3 release RGB handle zero using count 1 and
  reopen. A zero count releases nothing. Never retry an ambiguous timeout.
  Even unacknowledged takeover can need handback. Arm recovery only after
  confirmed takeover. Hold the receipt lock through handback. Once firmware
  mode is verified an orphan can be retired without another mode write.
  Keep fingerprints local and exclude pairing resources from diagnostics.
- Battery input is in tenths of a percent. Convert it exactly once before
  encoding whole percentages. Only the optional software session handles
  the button. On failure request mute, attempt firmware return even after
  an ambiguous takeover, and report any unconfirmed return.

### Offline headset operations

The Windows host checks the selected role, op 0 and the model on the same
library handle before opening a HID session or classifying audio endpoints.
Use the matching EXE and DLL together. An older DLL with only the original
identity cannot supply the description. The first valid description stays
in memory for the process lifetime. Later opens reject different bytes.
Ops 6 through 8 run before the session lock and never open a device. See
`description_wire.rs` and `metadata.rs` in the headset crate. Capacities below
are exact. Only consume the returned length.

- **6, model.** Empty request, 512-byte output. Version 1 and preset count
  (0 to 8) are bytes, followed by three little-endian u16 values for vendor,
  wired product and receiver product. Require nonzero IDs and distinct
  products. Three bytes give maximum sleep minutes (1 to 255), polling rate
  count (1 to 8) and competing program count (1 to 16). Read each rate as
  a unique nonzero little-endian u16 in Hz. Each remaining string has one
  byte of length followed by UTF-8. Read model, short name and radio label
  (48, 28 and 20 bytes maximum), preset labels (40 each), then competing
  executable names (64 each). Reject control characters, blank labels,
  duplicate presets, duplicate program names, paths and trailing data.
- **7, endpoint.** At most 16,384 bytes. A little-endian u16 counts bytes in
  the UTF-8 friendly name. Follow it with that name and then NUL-separated
  UTF-8 hardware and interface ID strings. A single reply byte means
  unrelated (0), model only (1), USB (2) or wireless (3). Match both lists.
  A foreign, malformed or conflicting VID-bearing ID blocks a name fallback.
  Without USB evidence, require the exact model phrase and an unambiguous
  transport label for playback binding. The pinned mic requires wireless.
  The host still checks duplicate outputs and owns the Windows handles.
- **8, preset.** One zero-based index byte, 4096-byte output. Read one
  correction percentage (1 to 100) then UTF-8 EQ text. Parse through the
  existing profile parser. Scale preamp and filter gains, preserving filter
  shapes, frequencies and Q. Gentle correction uses 65 percent of the
  parametric preset. Keep the existing Virtuoso section markers for old
  Equalizer APO files. Preset selection alone does not change Windows audio.

## Packaging catalog contract

`hardware/catalog.txt` has three pipe-delimited fields per record, in `Device::ALL` order. Use a unique lowercase ASCII key, a nonempty display label and a unique DLL stem starting with an uppercase ASCII letter followed by ASCII letters or digits. The stem determines `Redline<Stem>.dll`. The runtime selection mask is internal and 16 bits wide. Installed text markers and DLL role signatures are unchanged. See [replacement packaging](MODULE_GUIDE.md#packaging-a-replacement).
