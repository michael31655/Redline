# Modular Redline — Progress

**Astra editor checkpoint.** Keep device discovery off the paint and navigation
paths. Preserve per-editor swatches and the late inventory update in RAM op 17.
Do not reuse Headset 107 for the viewport. Follow [the design guide](../handoffs/01_UI_DESIGN_SYSTEM.md)
and [pending UI checks](../audits/15-astra.md#editor-pass).

[Astra cooling changes](../audits/15-astra.md#cooling-transitions) need a
matching Commander DLL. Deferred starts require verified sensor cleanup.
Keep the DLL loaded through stop confirmation. Hardware testing is pending.

Companion to `docs/modular/CONTRACT.md` (the contract wins on conflicts).
> Current state / next steps / rules / gotchas: `docs/modular/START.md`.

## Modular cleanup

[Offline acceptance](../audits/16-offline-hardening.md) now includes all eight
DLLs in a disposable regular installer and portable ZIP. Current packages
require all eight DLLs. The staged wireless EQ test stays on its separately
pinned seven-DLL package. Keep those artifacts separate.

The Windows editor now creates one Cooling page on demand. Commander owns
its controls, history, graph, fan rules and draft. The host saves the preset,
runs startup matching, forwards samples and coordinates verified handback.
The common plan schema in `hardware/cooling_plan.rs` keeps legacy 12-value
imports and current 14-value saves compatible. Reject the whole file on
duplicate or invalid rows. Detection belongs to one open editor. Preserve
the draft key across disconnects. A key identifies a model and enumeration
suffix, so identical units can still exchange positions after a reconnect.

[Aura, keyboard and controller inventory](CONTRACT.md#usb-model-inventory)
now comes from the selected DLLs. Earlier native fallback, proof-of-concept
button and marker-file notes below are historical. See the
[offline checks](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks).
Keep the EXE with matching modules. Live startup, handback, installation and
profile checks remain open. Leave wireless playback first when testing resumes.

## Astra headset checkpoint

The headset feature includes its own HID DLL and the existing audio payload.
The DLL owns status, device settings and the optional wireless LED session.
The [wireless EQ beta](../audits/15-astra.md#wireless-eq-restore-beta) restores
the saved native curve for a verified, linked output. Installation, wireless
sound and physical mute are [first next session](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first)
once the owner is ready outside a call.
Firmware owns mute by default. The receiver probe is read-only. Keep the
wireless EQ issue open until tested with USB disconnected.

## Motherboard editor

The Aura DLL supplies the [board description and status](CONTRACT.md#motherboard-editor).
It decides which zones are offered, their names and which status to report.
The shared editor lays out those zones and merges only their profile slots.
The inventory command and controller checks share one USB identity in the
board crate. The EXE still compiles the inventory label and ID, handles
profile storage, owns the shared picker and records the optional static boot trial. Keep
the DLL and EXE paired. Setup selection and the seven-slot format are unchanged.

An isolated release passed 282 offline workspace tests, the separate 16-case
DLL check and Clippy with warnings denied. The board checks cover truncated
reports, Gen 2 evidence, 80 combinations of simulated topology, individual
color routing, unavailable editors, partial layouts, resize and save scope.
Only op 8 ran against the compiled Aura DLL in the selection test.
No live motherboard or firmware operations were requested.

Next physical checks still include headers 1 and 2, preview and saved replay,
and real installer omission. The automatic build still showed rainbow before
Windows on power-on and Restart. The [new offline trial](../handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial) replaces the automatic Off policy in development only.
Wireless EQ remains the first live test when the owner is ready.

## Headset module

The selected Windows headset DLL supplies USB IDs, labels, polling rates,
sleep limit, competing controller names, microphone and playback matching
and the three correction options. Both AutoEq sources live in the DLL.
The [metadata operations](CONTRACT.md#offline-headset-operations) do not
start a mute session. The host still owns endpoint selection, Windows audio
registration, profile files, UI, consent and coordination of recovery.

The release and [303 offline tests plus module isolation](../handoffs/05_TEST_AND_VALIDATION.md#headset-module-offline-checks)
passed in a separate validation directory. This source is ahead of the
staged EQ beta. Keep each build with its matching DLLs. Wireless playback
and physical mute remain first next session. Verify this revision again
before promotion, including saved LED preference, startup and reconnect.

## Astra mouse checkpoint

**Current source.** The selectable Naga DLL now owns USB identity, model name,
competing app, DPI limits and defaults, allowed sources, trigger capacity,
map, artwork, packet planning and recovery validation. The host retains
Windows input, common controls, file storage, serial matching and rollback.
See the [contract](CONTRACT.md#12-naga) for compatibility limits. An older
DLL missing the description cannot start an HID session with this host.
Deploy and roll back the EXE and DLLs together.

The isolated release passed 297 offline tests, strict Clippy and the
independent 16-case [selection and planning checks](../handoffs/05_TEST_AND_VALIDATION.md#mouse-module-offline-checks).
No device or package was changed. Live DPI, remaps, restoration, RGB and
startup replay await approval. Wireless EQ and physical mute remain first.

**Earlier artwork milestone.** The source-only release under target/validation/astra/split passed 270
offline tests, Clippy with warnings denied and the separate 16-case DLL
fixture. All four reference colors matched the earlier full-frame renderer.
The mouse DLL rendered the same bytes as the fixture. All three original
assets were found only in the DLL when comparing it with the EXE. Moving
the artwork reduced the optimized EXE from 2,819,584 to 2,627,072 bytes.
The DLL grew from 325,632 to 519,168 bytes. The combined increase was
1 KiB. These are file sizes, not memory measurements. Daily and beta
remain unchanged. Wireless EQ is still the first live test next session.

## Source maintenance

The [maintenance handoff](../handoffs/00_MASTER_HANDOFF.md#maintenance-notes)
collects design and recovery constraints by subsystem. The source-only
cleanup after `f10102d` passed the [offline checks](../handoffs/06_DECISIONS_AND_CHANGELOG.md#current-astra-milestones).
No module changed acceptance status. Preserve the wireless EQ test order.

The [RAM editor selection fix](../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection)
passed offline after `2ab047a`. Ordinary sessions remain preset-only. The daily release
and staged wireless EQ beta are unchanged.

## Ground rules

- Use the [verified `astra` checkout](../../PROJECT_HANDOFF.md#starting-a-session).
- Main includes the earlier modular work at `28476f4`. The predecessor branch was retired.
- During this pass use [isolated validation](../audits/15-astra.md).
  Do not publish over target/release or touch live devices.

## RAM editor DLL

`Hardware/RedlineRam.dll` is an independent in-process component. Setup can
omit it. The portable ZIP includes it. The editor keeps four editable
slots with six LEDs each. The host stores a four-byte inventory summary,
runs the shared picker and persists the existing 24-color preset.
[Editor checks](../handoffs/05_TEST_AND_VALIDATION.md#ram-editor-selection)
exercise the real DLL with synthetic inventory, including late delivery,
unload and reopen. The subsequent [administrator RAM handoff](../audits/19-admin-ram-startup.md) covers pending physical writes and startup replay.
See the [offline package audit](../audits/15-astra.md#ram-dll-source-verification).
Keep the [driver milestone](RAM_MODULE_REPORT.md#dedicated-driver-milestone)
separate from the module split.

## Replacement status

The expanded offline check exercises all 256 selection masks plus 41
special cases. A bad marker now disables only its role when the catalog
is valid. The pump checks its own role before requesting Commander.
The [offline module template](MODULE_GUIDE.md#offline-module-template)
is separate from the release workspace. Shared inventory encoding
validates labels, IDs and capacity before publishing any bytes.

Astra has eight choices in Setup and eight on-demand hardware DLLs. A selectable backend alone does not meet the [completion criteria](../../PROJECT_HANDOFF.md#module-completion-requirement).
The host intentionally keeps shared services and common controls.

| Device | Already separate | Remaining work |
|---|---|---|
| Commander | Cooling page, plans, telemetry and fan control | Host coordinates startup, storage and handback. Verify cold boot, reconnect, handback and remaining fan modes. |
| AIO pump | Replaceable RGB model, zones and layout | Uses the shared Commander connection. Other transports need support. Verify startup replay. |
| Motherboard | Discovery, writes, [editor zones and status](#motherboard-editor) | Shared rendering, fixed profile capacity and setup tracking remain in the host. Verify physical headers 1 and 2, omission and boot behavior. |
| Mouse | [Naga identity, DPI rules, assignments, packet recovery checks, HID, maps and artwork](#astra-mouse-checkpoint) | Offline split verified. Host owns shared controls, Windows input and recovery transactions. Verify DPI, remaps, lighting, startup and restore live. |
| Headset | [HID, model, audio identification, AutoEq data and LED session](#headset-module) | Offline split verified. Host retains Windows audio access, shared UI and consent. Verify wireless EQ, physical mute, reconnect and startup live. |
| Keyboard | K70 protocol, LED addresses, key geometry and labels | Frozen HID export. Host renders generic grid and retains the 144-slot profile format. Test physical mapping. |
| Mousepad | [Firefly discovery, solid RGB, identity, labels and preview layers](#mousepad-editor) | Offline split verified. Host owns shared controls, rendering, setup selection and single-color profile storage. Physical color, startup and reconnect checks pending. |
| RAM | [Read-only slot detection, editor, selection and preview](#ram-editor-dll) | Offline split verified. Host stores presets. Optional scheduled PawnIO access needs separate acceptance. |

See [module contracts](CONTRACT.md) and
[replacement steps](MODULE_GUIDE.md). For supported replacements, distinguish
a change to model data from a change to the host or shared transport.

## Mousepad editor

The Windows host reads the selected mousepad's [descriptor](CONTRACT.md#mousepad-editor)
for `list` and once per editor. Firefly owns its USB identity, interface filter,
command bytes, page copy, competing application name and preview geometry.
The host retains the setup catalog, a reusable lighting card, rendering and
slot 3. The mousepad-only selection can reach the page without a mouse DLL.
No new feature marker, runtime process, timer or preset conversion is needed.

The isolated release passed 290 offline tests, strict Clippy and the separate
16-case [DLL selection check](../handoffs/05_TEST_AND_VALIDATION.md#mousepad-offline-checks).
Keep the EXE and DLLs together. The daily build and staged EQ beta are unchanged.
See the [replacement guide](MODULE_GUIDE.md#mousepad-module).

## Keyboard and module isolation

The source-only build in target/validation/astra/split passed 262 offline
tests, all-target Windows GNU Clippy with warnings denied, and the separate
16-case [selection check](../handoffs/05_TEST_AND_VALIDATION.md#offline-validation).
The grid test used compact and wide offscreen windows. The DLL test compared
all 112 keys with the source fixture. No live device checks, Setup, playback,
daily promotion or beta replacement. The wireless EQ candidate remains first
for the next session. Roll back by restoring a complete matching folder.

The new host checks each DLL role before dispatch. D6 remains in effect for
the legacy hardware commands. Keyboard op 32 adds read-only layout metadata.
Windows lighting scan and apply route through logical devices. A portable
copy without the Firefly DLL cannot control a mousepad through host code.

## Task board

| # | Task | Status |
|---|------|--------|
| 0 | Worktree + branch + push; baseline gate | **done** 2026-12-15 |
| 1a | `docs/modular/` CONTRACT + PROGRESS | **done** (this commit) |
| 1b | Dormant host infra (`src/modules.rs`) + tests | **done** 2026-12-15 |
| 2 | Commander backend module (probe → ops → DLL) | **done** 2026-12-15 (host wiring stays in task 4) |
| 3 | Cooling UI page module (ui_* ops) | **done (PoC)** 2026-12-15 — full 1393-line page port is incremental on top |
| 4 | Host wiring and registry | **Done.** Navigation and tab routing use `src/modules.rs`. Commander production transport landed in task 7. |
| 5 | Full Cooling page port | **Done.** The Commander DLL owns page render, planner fields, draft operations, and resize paint. The host bridge forwards lifecycle, paint, and command messages. |
| 6 | Commander host UI integration and packaging | **Portable UI verified.** Current source requires the DLL for Cooling. Setup and portable bundles were inspected. Physical feature selections are open. |
| 7 | Commander production transport | **Live fan duty, pump frame acknowledgement, and firmware return passed**, including the desktop **Use firmware** button. |
| 8 | Independently replaceable AIO RGB and Commander attachments | **Implemented.** Separate AIO payload and model presets. Commander snapshot covers fan RPM, pump tach, coolant, and reported RGB ports. Physical pump LED mapping is deferred. |
| 9 | Cooling without iCUE | **Verified live on the desktop.** Automatic telemetry, Fixed % editing, and live RPM response passed. |
| 10 | Cooling startup and one-click save | **Windows Restart passed at 35%.** One-click save built and passed the UI probe. Separate full shutdown and power-on is deferred. |
| 11 | Motherboard module | **Runtime isolation passed** for the logo and header 3. Only the logo reliably retained the shutdown color. The separate shutdown profile was retired. Rainbow lighting returned before Windows. Physical checks for headers 1 and 2 remain open. |
| 12 | RAM Lighting page port (D16) | **Replaced.** The [v3 RAM DLL](RAM_MODULE_REPORT.md) keeps the local editor and adds a gated administrator path. Earlier DLLs are incompatible. |

## Decision log

- **D1** — Modules include UI code (page metadata + `ui_*` lifecycle ops + theme
  token export), superseding `07_MODULE_SPLIT_STRATEGY.md` §3 backend-only scope.
- **D2** — Host-prep phase first: docs + dormant infra, zero behavior change,
  proven by unit tests, before any module is extracted.
- **D3** — Module ID reservations: WM_APP `0x0100..=0x07FF`, timers
  `0x4900..=0x49FF` (16-id blocks per module; Commander `0x4900..=0x490F`).
- **D4** — Separate release folder (`releases\modular\`) so the project folder's
  current working release stays accessible and untouched.
- **D5** — Pump lighting **moves to the Commander module** (resolved 2026-12-15,
  see Q2). `led_pages.rs` splits accordingly: pump layout/editor/state move to
  the Commander module; the RAM page stays host-side.
- **D6** — Legacy keyboard/firefly ABIs are frozen; no migration without an
  explicit approved task.
- **D7** — Modular development used a separate worktree to keep the original
  checkout and its build intact.
- **D8** — Cooling module scope (Q3): **lighting + fan curves only** for now;
  other firmware features are explicitly out of scope.
- **D9** — Commander session ownership: the **module** owns the control
  session (static synchronization inside the DLL; callers may enter on multiple threads); the
  host keeps device-enable checks and user-facing logging, and passes the
  initial pump frame/color to op 4. Plan serialization reuses the plan-file
  value order (12/14 LE u16s) — no new semantics. Op table: CONTRACT §10.
- **D10** — `ui_*` lifecycle rides the **existing v1 backend ABI** (ops
  14–20 in `redline_backend_v1`), no second export table. Pages are opaque
  `u64` handles; the parent HWND crosses the boundary once, as a `u64` in
  op 15, and the module creates its own child controls. Standard controls
  only in the PoC (no owner-draw/theme hooks until the full page ports).
- **D11** — Paint/owner-draw addendum: ops 21 `ui_paint` + 22 `ui_paint_item`
  added to CONTRACT §10 (additive within v1, §11) so the full Cooling page
  port can forward page-body `WM_PAINT` and owner-draw `WM_DRAWITEM`. DC/HWND
  cross per-call as `u64`, valid only during the call, never retained; the
  host keeps `BeginPaint`/`EndPaint` + double-buffering; `WM_CTLCOLOR*` stays
  host-side (id-based, page-independent); the module embeds its own copy of
  the theme TTFs (`FR_PRIVATE`) and builds its own `HFONT`s. Amends D10's
  "no owner-draw/theme hooks until the full page ports".

- **D12** — Keep production fan control and Pump Lighting in the same native
  controller session while the Cooling UI moves to the DLL. Op 17 accepts an
  optional host-reading trailer. The DLL transport remains available for the
  later coordinated migration. One MSI component is shared by the Pump and
  Cooling features.

- **D13** — Migrate the transport together. Host polling calls the DLL and
  active Cooling and Pump Lighting share its worker. Op 26 extends enumeration
  with the existing cooling-plan key. Stop joins the worker before releasing
  the host's session library reference. The native UI can fall back, but a
  missing DLL disables hardware access.

- **D14** — AIO model and layout now live in the optional AIO DLL. Commander owns transport, attached ports, and fan control. This supersedes the AIO ownership part of D5. The generic Pump Lighting editor stays with the host.
- **D15** — Move to the motherboard after the successful 35% restart. Defer a separate full shutdown, individual pump LED mapping, and Commander firmware writes.
- **D16** — RAM Lighting page moves to `RedlineRam.dll` (supersedes the RAM part of D5; the pump half of D5 stands via D14). Full page port, Cooling-style: the DLL owns the page UI (DIMM cards, 4×6 LED editor, marquee drag, presets), its SMBIOS scan and its fonts; `led_pages.rs` becomes pump-only. The host bridge (`src/window/ram_bridge.rs`) keeps the shared infrastructure the page rides on: color picker, apply worker, profile files (`ram-leds.txt` format unchanged) and the SAVE_APPLY remap. RAM is fully siloed — zero commander/cooling imports; no native fallback (missing DLL = inert page). IDs: controls `0x1040..=0x105D`, timer `0x4910` (never armed), pointer message `WM_APP+0x100`.

## 2026-12-15 design questions (historical)

- **Q1** — **Answered: yes.** A physical Commander ST (`1b1c:0c32`) is
  installed in this system, so Phase 2 may run read-only probes on real
  hardware before defining ops.
- **Q2** — **Answered by code tracing + user rule:** pump lighting **is routed
  through the Commander** — `cooling::sensors::drive` writes pump frames over
  HID directly to controllers `0x0c32|0x0c1c` (drive.rs:225 — file since removed; the
  pump logic now lives in `hardware/commander/src/wire.rs` and host `sensors.rs`), pump detection is
  shared with Cooling (cooling.rs:229,238-244), and `hardware.rs:54` maps
  `Device::Pump → RedlineCommander.dll`. Per the user's rule, pump lighting
  belongs in the **Commander module** (D5).
- **Q3** — **Answered:** Cooling exposes **lighting + fan curves only** (D8);
  nothing else is in scope for now.

## Validation log

- **Single-process RAM and reviews.** Signed-module verification passed
  before Windows denied the driver open in a normal session. The build
  passed 137 enabled workspace tests, six ignored, with a single test thread.
  The Windows module UI and AIO manifest checks passed. Follow-up security,
  UI and performance work is recorded in [Audit 14](../audits/14-security-ui-performance-review.md).

- **Dark boot regression in the release.** The logo stayed off while shut
  down. The user saw rainbow on both restart and power-on before sign-in.
  The setup marker and log confirmed the release had sent the one-time
  configuration, and the later log recorded runtime lighting at sign-in.
  The first successful trial left Off active until shutdown, whereas the
  release restores runtime colors immediately after setup. A temporary
  diagnostic can leave Off active before another power transition without
  a lighting-settings commit. The diagnostic was built and its packet
  tests passed. The hardware write was withheld when the saved Redline
  profiles became unavailable at their expected paths.

- **Dark boot passed with normal-bank Off.** The user confirmed that the logo
  and header 3 both stayed dark from full shutdown through power-on. Redline
  re-enabled both at Windows sign-in. The logo's selected shutdown color was
  absent even though the first commit included no shutdown-bank reports.
- **Motherboard-only dark boot release.** The combined write that staged Off
  with the previously saved static shutdown logo still left the board dark
  while shut down. The user chose dark shutdown and boot and removed the
  shutdown profile. Redline now applies dark boot automatically once per
  matching controller. The controller setup record stays outside shareable
  profiles. Older preset and backup readers ignore the retired shutdown slot.
  Headers 1 and 2 have packet coverage and still need a physical check.

- **Boot rainbow investigation.** Reviewed the earlier temporary diagnostic
  source in the local validation artifacts. It sent static effect and color
  reports to both normal and shutdown banks before one commit. OpenRGB uses
  that structure on an older ASUS board. This board still showed rainbow on
  power-on and Restart. The user then observed both the logo and header 3
  cycling rainbow in BIOS Setup, confirming the effect starts before Windows.
  The app's logo-only shutdown save was separately verified while off. ASUS
  describes rainbow or Dark at POST, and the BIOS lighting page describes LED
  enables by power state. The user tested the working-state Aura setting.
  The alternatives to Aura On left both zones dark even while Redline was
  running, so the user restored Aura On. ASUS describes Dark as an Armoury
  Crate effect. A separate boot-only Dark command for this controller remains
  unverified. [ASUS POST FAQ, Q3](https://www.asus.com/support/faq/1050213/)
  [AMD 800-series BIOS manual, page 55](https://dlcdnets.asus.com/pub/ASUS/mb/13MANUAL/E25269_AMD_800_Series_BIOS_manual_EM_WEB.pdf#page=55)
  [OpenRGB motherboard save](https://gitlab.com/CalcProgrammer1/OpenRGB/-/merge_requests/2021)
  [Windows sign-in behavior](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys)

- **Shutdown lighting editor.** The user confirmed that saving through the app
  preserved the running colors and that the logo held its selected color when
  the PC shut down. Header 3 did not show its selected shutdown color. At the
  user's request, Shutdown mode hides the ARGB controls and saves only the
  logo. The installed startup build again showed rainbow until Redline opened.
  The GNU release, 116 enabled tests, and both module diagnostics passed.

- **Audit follow-up passed.** The GNU release, all 114 enabled workspace tests
  (6 ignored), and `check-aio-module` and `check-module-ui` passed. Tests cover
  unreadable and missing lighting profiles, stale Preview state in paint,
  and direct Preview commands for Pump and Coolant through the dashboard.
  Live Cooling reconnect after a changed HID path remains open.
- **Aura shutdown passed; pre-Windows color failed on power-on and Restart.**
  The temporary diagnostic sent the saved colors for both zones and both
  power states in one lighting-settings commit. The user reported that the
  colors remained while shut down with standby power. Power-on and Restart
  returned to rainbow before Windows. Runtime colors came back when Redline
  started. Windows logs corroborate power-off and restart events, and saved
  profile hashes matched the checkpoint. This is consistent with the
  [ASUS POST behavior documented in Q3](https://www.asus.com/support/faq/1050213/).
  The test neither establishes custom POST color support nor verifies
  retention through loss of standby power. Header persistence was tested
  through the diagnostic at that milestone.

- **Aura logo and ARGB header 3 isolation.** The three-header, two-onboard-LED `AULA3-AR32-0309` variant needs logo effect channel 0 and direct channel 4. Header 3 uses effect channel 3 and direct channel 2. The user confirmed a blue logo with header 3 unchanged, then a teal header and green static logo independently. Each temporary color returned to the saved runtime setting. The test exercised the two normal-power static-logo packets without a firmware commit. The occupied header still reported **Unknown**. The portable release, 112 enabled workspace tests, and the module UI probe passed. The compatible Aura DLL was also published to the active release and verified by its read-only inventory command without restarting the running process. See the power-state results above. Check headers 1 and 2 when available.

- **Windows Restart verified at 35%.** Windows recorded a restart and a new boot. Redline started at sign-in and logged the Commander acknowledgement about three seconds after process start. The six-channel Fixed % plan matched the baseline and the user reported prompt application. This used the existing startup build. The distinct full-shutdown test is deferred.

- **Cooling saves in one click.** The Commander page and native fallback now save the draft and start or update the guarded fan session directly. **Use firmware** still cancels automatic takeover for the current run. The portable GNU release, 111 enabled Rust tests, and the module UI probe passed. The existing 35% plan was reapplied in the running build and the saved file matched the baseline. See the subsequent restart and deferred full shutdown above. Individual pump LED mapping is deferred.

- **Cooling startup and firmware discovery.** With vendor apps absent, the normal hidden sign-in command loaded the existing Fixed % plan before any Cooling page was opened. The Commander acknowledged a fan write and the plan file hash matched the pre-test copy. The read-only Commander ST 2.0.19 firmware probe identified the pump and six fan mode and fixed duty entries, including 70% for the fans. It found the expected curve response type at selector 0x62 with zeroed curve data in the returned bytes. Selector 0x64 returned a different type. The read-only checks verified firmware return. The user chose to defer onboard writes and keep Redline’s saved startup plan. Readback alone cannot verify firmware curve execution or cold-power retention.

- **Automatic Cooling and Fixed %.** With iCUE closed, the desktop Cooling page sampled six fans, the pump, and coolant. Fan 1 ran at about 850 RPM before the 40% → 80% change, rose to 1,631–1,638 RPM, and slowed when the test returned it to 40%. The Commander acknowledged a blue pump frame and cooling continued. **Use firmware** ended the session and reported verified firmware control, then automatic telemetry resumed. Desktop checks covered 1,507 × 1,004 and 2,560 × 1,380. The final release removed the elapsed label and corrected the Fixed % editor overlay after plan import or page navigation. It passed 109 enabled Rust tests and both the AIO and Cooling UI probes. The Cooling probe includes 1,044 × 718 and 780 × 540, a real numeric edit, export of a 60% plan, import visibility, and the shell save command. Direct physical color inspection remains pending.
- **AIO, Commander attachments, and iCUE-off Cooling.** AIO RGB now has its own DLL and model-tagged presets. Verified the four simulated catalog combinations and that the built MSI links the AIO payload only to Pump and Commander to both Pump and Cooling. The final build passed 109 enabled tests, with 6 ignored, plus the AIO manifest and Cooling UI diagnostics.
- **Live iCUE-off snapshot.** With firmware active before and after, explicit operation 27 reported six fans at 1,400–1,460 RPM, the pump at 2,358 RPM, and 23.3 °C coolant. The returned LED topology contained 29 pump LEDs and zero fan RGB LEDs. No fan duty or lighting was changed and no active session remained. This verified the backend used by Read sensors. Actual on-screen navigation and visual color still need checking.

- **Live Commander validation on portable build `9785ae3`.** iCUE was closed for the test. With firmware owning the cooler, the fan endpoint rejected passive access with status `0x03`. A bounded telemetry-only session confirmed that software mode exposed six fan readings, pump RPM, coolant temperature, and a 29-channel pump-only RGB topology. It returned to firmware mode before the live test.
- **Fan control passed.** A longer 55% → 80% → 55% cycle measured `1131–1169 → 1597–1669 → 1281–1329 RPM` across six connected fans. All six accelerated, then slowed. Pump RPM was `2371–2373` and coolant `27.2–27.3 °C` in that cycle.
- **Pump RGB while controlling fans passed at the controller.** The Commander acknowledged a temporary `#0037A0` frame for all 29 pump addresses. Fan RPM remained available and control stayed active. Visible color and individual LED mapping were not independently observed.
- **Firmware return passed at the backend.** The same stop operation used by **Use firmware** joined the worker, read back firmware mode, and cleared the active session on both live runs. The UI button was not clicked during this check. No test profiles, firmware presets, vendor apps, or startup settings were changed.

- **Shared Commander transport.** Removed the duplicated HID driver and switched the host to the module operations. Added coverage for reply framing, retained plan keys, and rejection of a start request for an unsupported controller without opening hardware. The duplicate native protocol tests were removed after confirming their equivalents in the module. Passed the GNU release build, 104 enabled tests (6 ignored), and the hardware-free Cooling dashboard check. The DLL's read-only inventory found one Commander with no session started. The live control, firmware return, and installation gates remain open.

- **Commander packaging milestone.** The GNU release build, 108 automated tests (6 ignored), and the extended `check-module-ui` passed. Standard and private audio Setup builds succeeded after switching the exporter to a waited GUI process with a quoted output path. Extracted the standard Setup and verified the Commander feature links and opt-out conditions inside its MSI. The extracted Commander DLL and the portable variant match the release DLL by SHA-256. No installer or live controller tests ran.

- **Audit at `6472016`.** Fresh GNU release build and workspace tests passed (107/0/6). The isolated UI lifecycle probe passed. Dashboard callback reentry, Run/Save routing, installer contents, and live device behavior require separate checks.

- **2026-12-15, baseline @ `8c20ec2`** — created the modular worktree.
  `cargo test --workspace --locked`: 70 passed / 0 failed (66 host + 2 aura +
  1 keyboard + 1 ram, 6 ignored); `build.cmd --windows-gnu`: OK in 38 s,
  `Redline.exe` + 4 DLLs in `target\release`. No behavior change from the baseline.
- **2026-12-15, host-prep infra** — `src/modules.rs` (nav/system-page/tab/glyph
  registry, WM_APP + timer reservations, theme re-export) + `Debug` derives on
  `Device`/`NavGate` + `pub(crate)` on `window::{appearance, led_pages}`. Tests:
  72 passed / 0 failed host (+6 new), submodules unchanged; release build OK in
  11 s. Nothing wired into the UI — zero behavior change by construction.
- **2026-12-15, Q1–Q3 resolved** — user confirmed hardware availability, the
  lighting/fan-curve-only Cooling scope, and the rule "pump follows Commander if
  routed through it." Q2 traced in code (drive.rs:225, cooling.rs:229/238-244,
  hardware.rs:54): pump lighting goes over HID to Commander-family controllers,
  so it moves to the Commander module. No code changed; docs-only commit.
- **2026-12-15, read-only hardware probe** — `Redline.exe list` on this system:
  Commander ST `1B1C:0C32` present, HID if0 `FF42:0001` + if1 `FF42:0002`;
  host binds if0 only (`drive.rs:225-226`). Also present: ASUS Aura board
  (3 ARGB headers, "Unknown"), K70 `1B49`, Naga `0067`, Firefly `0C04`,
  Virtuoso receiver `0A3E`. Facts recorded in CONTRACT.md §10.
- **2026-12-15, Phase 2 Commander module** — new workspace member
  `hardware/commander` (`redline-commander` cdylib → `RedlineCommander.dll`,
  374,784 B via `build.cmd`). `src/wire.rs` + `src/plan.rs` + `src/session.rs`
  ported verbatim from `cooling/sensors{,/drive}.rs` and `cooling.rs`
  (Plan/preview/demands); wire frames unchanged. Session state moved from the
  exe thread-local to a DLL static (D9); host-only deps (settings log,
  `Device::enabled`, `load_pump`, `saved_color`) removed — op 4 receives them.
  Op table 0–13 documented in CONTRACT §10; timers `0x4900..=0x490F` still
  unused (no UI yet). Tests: **87 passed / 0 failed** workspace-wide
  (76 host unchanged + 11 new commander), `build.cmd --windows-gnu` OK.
  Nothing in the host loads the DLL yet — zero behavior change by
  construction (only Aura/Ram call `Device::module()` today).
- **2026-12-15, task 3 Commander UI PoC** — `ui.rs` rewritten as a PoC page
  (page 173, device bit 3, button `0x1000`, timer `0x4900`, marker file
  `commander-poc.txt`) with an opaque-u64 page registry; `lib.rs` dispatch
  gains ops 14–20 (`ui_meta`/`ui_create`/`ui_show`/`ui_timer`/`ui_command`/
  `ui_resize`/`ui_destroy`, D10 — same `redline_backend_v1` table, parent
  HWND as a `u64`, no pointers across the boundary). Host harness
  `Redline.exe check-module-ui` (`window.rs::check_module_ui`) loads the DLL,
  checks metadata against the registry, then runs create → show → resize →
  timer → command (marker file asserted) → destroy → post-destroy rejection:
  **passes on this machine**. Tests: **91 passed / 0 failed** workspace-wide
  (72 host +5 ignored unchanged + 15 commander, +4 new ui tests);
  `build.cmd --windows-gnu` OK, `RedlineCommander.dll` republished. Ops 0–13
  still not on any production host path — zero behavior change by
  construction.
- **2026-12-15, task 4 host wiring** — `window.rs` `system_pages()`, `navigation()`
  and the system tab row now read `modules::SYSTEM_PAGES` / `NAV` / `SYSTEM_TABS`
  (+ `SYSTEM_TAB_Y/WIDTH/GAP`); `appearance.rs::nav_icon` reads `modules::NAV_GLYPHS`.
  The duplicated literals are deleted; `modules.rs` is no longer a dormant mirror
  for those tables (id-reservation and theme mirrors stay test-pinned). Semantics
  unchanged: `NavGate::visible()` matches the old `page_installed` gates, and the
  registry's 176→106 tab redirect replaces the `SYSTEM_LIGHTING_TAB` match.
  Gate: tests **91 passed / 0 failed** workspace-wide (72 host + 2 aura + 15
  commander + 1 keyboard + 1 ram, 6 ignored); `build.cmd --windows-gnu` OK
  (a stale running `Redline.exe` from this worktree blocked the publish `move`
  once — stopped PID 18880, republished); `check-module-ui` harness still passes.
  Zero behavior change by construction; ops 0–13 remain off production paths.
- **2026-12-15, CONTRACT §10 paint addendum (D11)** — ops 21 `ui_paint` / 22
  `ui_paint_item` documented (additive within v1 per §11), with pinned
  handle-lifetime rules amending D10, buffered-paint ownership, WM_DRAWITEM
  ownership, host-side `WM_CTLCOLOR*`, and module-embedded fonts. Recon that
  pinned the requirements: dashboard `WM_PAINT` → `paint_shell` →
  `cooling::paint(dc)` (buffered, `scale::paint` origin/percent context),
  root `WM_DRAWITEM` → `cooling::draw_button` for `cooling::owns_button` ids
  (`window.rs:784-812`), `appearance::paint` is ID-based/page-independent,
  fonts come from embedded TTFs (`appearance.rs:48-74`). Docs-only; no code
  touched, zero behavior change. Also repaired a leftover mangled duplicate of
  the task-3 log chunk that had been spliced into the task-4 validation entry.
- **2026-12-15, task 5a paint ABI (ops 21–22)** — first increment of the full
  Cooling port: the module implements `ui_paint` (op 21) and `ui_paint_item`
  (op 22) per the D11 addendum. The PoC page gains a per-page `HFONT` (Segoe
  UI placeholder; 5b embeds the theme TTFs), a ported GDI helper set (`block`,
  `beveled`, `draw_text`, scale-style world transform) and a minimal palette
  mirror; op 22 owner-draws the module button (bevel + focus/pressed states,
  title from `GetWindowTextW`) and returns `handled=0` for foreign ids so the
  host keeps its generic button. A `read_rect` helper parses both rect
  payloads (op 21 `[x, y, w, h]`, op 22 raw `rcItem` — pinned in CONTRACT
  §10). Harness `check-module-ui` extended: memory-DC paint via op 21
  (handled=1), op 22 on the module button (handled=1) and a foreign id
  (handled=0) — **passes**. Gate: tests **92 passed / 0 failed**
  workspace-wide (+1 `paint_ops_reject_malformed_input`); `build.cmd
  --windows-gnu` OK, `RedlineCommander.dll` republished. Ops 21–22 are not on
  any production host path yet (WM_PAINT/WM_DRAWITEM forwarding lands with
  5b); zero behavior change by construction.
- **2026-12-15, task 5b full Cooling page port (module side)** — replaced the
  5a Segoe UI placeholder with the module-owned theme fonts (D11): embedded
  `Oxanium-Bold.ttf` (brand 18/700) + `SpaceGrotesk-Regular.ttf` (body 15/400)
  registered per page via `AddFontMemResourceEx` (`FR_PRIVATE`), with the
  host's Bahnschrift fallbacks, torn down on every `destroy`/failure path.
  Ported the full Cooling page body into `ui.rs::paint_page` (fan-card grid,
  preset/sensor panels, chart grid, live-history trace with area shading, and
  the planned-curve preview) plus the GDI helper set (`rounded`, `paint_text`
  + `scaled_font` mirroring `scale::paint_text`, `trace`, `shade`,
  `draw_history`) and pure formatters (`measurement`, `channel_name`,
  `presence`, `history_seconds`). Op 22 owner-draw now dispatches only
  module-owned control ids — PoC button `0x1000`, fan cards `0x1010..`,
  preset options `0x1020..` — lifting the world transform for device→design
  mapping and returning not-handled for foreign ids so the host keeps its
  generic button. Declared the module control-id block `0x1000..=0x103F` in
  CONTRACT §7 (D3 requires declaration before first use; host uses nothing in
  that range). Added the `Win32_Graphics_Gdi` windows-sys feature to
  `hardware/commander/Cargo.toml` (it was silently cfg'd out). Gate: commander
  **23 passed / 0 failed** (+7 new render/formatter tests), workspace
  **99 passed / 0 failed / 6 ignored** (72 host + 2 aura + 23 commander +
  1 keyboard + 1 ram); `cargo check --workspace --locked` clean, no warnings.
  **Module side only** — the host still does not forward the cooling page's
  `WM_PAINT`/`WM_DRAWITEM` to ops 21–22 (only the `check-module-ui` harness
  exercises them), so zero behavior change by construction; that forwarding is
  the remaining follow-up. Env note: the GNU toolchain's `dlltool` needs
  `C:\msys64\mingw64\bin` on PATH (already a ground rule) — a shell-path
  quirk, not a code issue.
- **2026-12-15, task 5c live sensor-session feed (module side)** — promoted
  `presence` from `#[cfg(test)]` to production and added `ui.rs::observe`, the
  module's page-state feed: it flips `has_hub`/`pump` from the live session, sets
  `present` from the sample's presence mask (left untouched on a failed read),
  and keeps the 60-second history window — a 1:1 port of the host cooling tick
  (`cooling.rs::tick`). Wired into the op-17 `ui_timer` handler: each tick pulls
  `session::latest()` (added `session::pump()` for the controller's pump flag)
  and feeds it. The page paints from fed state via ops 21–22 but only flips
  `has_hub` once a session runs, so it is **inert until the host forwards
  `WM_TIMER`/`WM_PAINT`** — zero behavior change by construction. Gate:
  commander **26 passed / 0 failed** (+3 `observe` feed tests), `cargo build -p
  redline` clean (host compiles against the module `plan`/`wire` types), no
  warnings. The host `WM_TIMER`/`WM_PAINT`/`WM_DRAWITEM` forwarding of ops
  17/21–22 remains the follow-up.
- **2026-12-15, task 5d drivable interaction (module side)** — made the module
  Cooling page interactive so it can be driven once the host forwards input.
  `create` now builds the owner-draw fan cards (`FAN_CARDS..+8`) and preset
  options (`OPTIONS..+8`) as `BS_OWNERDRAW` children (ids set via
  `SetWindowLongW(GWL_ID)`); the PoC `STATIC`/`BUTTON` are hidden but kept for
  the `check-module-ui` marker harness. `command` (op 18) now mirrors the host
  cooling `handle`: a fan-card id selects that channel and leaves preview, a
  preset-option id toggles preview, and the VIEW command toggles preview; the
  marker file is still written for `BUTTON_ID`. `show`/`destroy` track the new
  controls. `resize` is unchanged (owner-draw children reposition via the host's
  WM_SIZE → op 19). The page remains inert until the host forwards
  `WM_COMMAND`/`WM_DRAWITEM` (ops 16–22), so zero behavior change by
  construction. Gate: commander **26 passed / 0 failed**, `cargo build -p
  redline` clean, no warnings. Note: the `check-module-ui` harness could not be
  run in this worktree (a pre-existing DLL-placement/reply-length issue that
  reproduces on the committed baseline too, so not a regression from this
  change); the module tests and host build are the gate here.
- **2026-12-15, task 5d plan editor + draft ops 23–25** — completed the module
  port: `create` builds the host planner's standard controls — 6 point EDITs
  (`0x1029..=0x102E`), 2 fixed EDITs (`0x102F..=0x1030`), RUN button
  (`0x1031`, owner-draw via op 22), planner labels (`0x1032..=0x1036`);
  `show`/`command`/`observe` mirror host `show_source`/`show_planner`/
  `apply_presence`/`show_editor`/`update_title`/tick visibility and status
  strings, and field seeding runs once per page. New ops: 23 `ui_export_plan`
  (EDIT fields → draft bytes, host's exact `current_plan` validation
  messages), 24 `ui_import_plan` (bytes → draft), 25 `ui_set_text` (host
  status → label slot). CONTRACT §7/§10 updated. Note: the harness-blocking
  issue above was fixed by `4e33c27` (op-14 meta buffer 17 B, NULL wndproc
  CFG fault, op-17 timer guard); `check-module-ui` passes on this machine.
  Gate: commander **31 passed / 0 failed**; workspace **107 passed / 0
  failed** (72 host + 2 aura + 31 commander + 1 keyboard + 1 ram, 6 ignored);
  `build.cmd --windows-gnu` OK; harness exit 0.

- **2026-12-15, task 6 host bridge wiring (Cooling via the DLL)** — new
  `src/window/commander_bridge.rs`: a `Bridge` that loads `Device::Cooling`'s
  DLL (module bit 3, nav 173), creates the page (op 15 with the profile dir —
  always NUL-terminated, even when empty), shows/hides it on nav
  (`show_source`→1/0, op 3), arms **one 250 ms `SetTimer` with the id from op
  14** (module never self-arms), and forwards WM_TIMER→17, WM_PAINT→21,
  WM_DRAWITEM→22 (ids from the declared `0x1000..=0x103F` block via
  `owns_command`), WM_COMMAND→18, WM_SIZE→19; cooling scan ticks, session
  start/stop (op 4 with the 21-point default rect + pump flags, op 5), and
  presence/feed mirror the native page. The native `cooling::paint`/
  `draw_button`/`handle`/`tick` stay as the fallback while the bridge is
  disarmed. ABI reconciled against the module's op table (op 4 =
  `path_len+NUL path + u8 pump + u8 pump_module + u32 plan_len + plan +
  u32 frame_len + u8 has_color`; ops 5/11 empty inputs; op 18 command id is
  `u32`; op 22 gets raw `item_state` — the module checks `ODS_SELECTED`/
  `ODS_FOCUS` itself). Module test fixed (`show(handle, PAGE_ID, true)` → `1`).
  Gate: `cargo +stable-x86_64-pc-windows-gnu check --workspace` clean, zero
  warnings; commander tests **31 passed / 0 failed**; `check-module-ui`
  exit 0 **with `CARGO_TARGET_DIR=target\build-cache`** (without it the exe
  lands in `target\debug`, away from `Hardware\RedlineCommander.dll` →
  os error 126). **Not yet done:** workspace tests + `build.cmd` gate, the
  on-screen pass (paint/clicks/ticks), op-7 sensor samples into the host
  detect/scan (`hub_present` still always false), op 25 `ui_set_text` wiring
  for the status text, `panels::scale::percent` at module child
  creation/relayout, and the commit.
- **2026-12-15, task 6 on-screen verification — three defects found, two fixed (WIP checkpoint):**
  1. **Stale DLL publish:** `build.cmd` copies `RedlineCommander.dll` into
     `target\release\Hardware\`, but the copy silently fails while a running
     `Redline.exe` locks the file; the app then kept loading a PoC-era DLL
     (only button `0x1000`). Rule: always `Stop-Process -Name redline` before
     building; treat build.cmd exit 1 as a real failure (no grep hiding).
  2. **Missing `WS_CHILD` (fixed, ui.rs):** the module's 30 `create_control`
     windows (fan cards, preset options, 6 point EDITs, 2 fixed EDITs, RUN,
     planner STATICs) were created without `WS_CHILD`, so Windows parked them
     as top-level popups on the desktop (parent=0): the dashboard page body
     stayed empty and `EnumChildWindows` from the main window never saw them.
     `WS_CHILD` added at all six creation sites.
  3. **op 21/22 framing (fixed, commander_bridge.rs):** the host bridge
     injected a `page_id` u32 into the op 21/22 inputs that CONTRACT §10 does
     not define, misaligning every later field; the module bailed INVALID
     before `ui::paint` ever ran (no paint, empty body). `page_id` removed
     from `Bridge::paint` and `Bridge::paint_item`.
  **Remaining defect:** the app freezes on the first Cooling paint after the
  two fixes (module logs `paint:` entry then silence; no panic, no WER record;
  stderr empty). Hang-inside-paint vs invalidate storm not yet classified.
  Next: one instrumented build (enter/exit + stage markers in `ui::paint` /
  `paint_item` / `paint_page`; counting probes at host `paint_dashboard` and
  the WM_DRAWITEM→22 call), one repro cycle (`%TEMP%\restore_win.ps1` →
  `click_cooling.ps1` → tail `%TEMP%\modui_dbg.log` + `%TEMP%\hostbridge_dbg.log`
  + process-alive check), decision table: `paint:` entry without exit and
  stage markers stopping mid-way ⇒ hang in that stage (suspect: blocking
  window call under the `PAGES` lock, ui.rs:105-106 locks across window calls
  so same-thread re-entry deadlocks); repeating `paint_dashboard`/drawitem
  lines ⇒ invalidate storm (fix the invalidator, likely in `paint_item_page`
  or `appearance.rs` double-buffer path); clean `exit=0` then freeze ⇒
  host post-paint path (`show flag=2` → `show_editor`/`seed_fields`).
  **Scaffolding committed on purpose:** temporary dbg probes (module →
  `%TEMP%\modui_dbg.log` in `hardware/commander/src/ui.rs` create/show/paint;
  host → `%TEMP%\hostbridge_dbg.log` in `src/window/commander_bridge.rs`
  `Bridge::new` and `src/window.rs` `paint_dashboard` + Cooling branch) are
  part of this checkpoint and **must be removed before the final commit**.
  Gates (workspace tests + `build.cmd --windows-gnu`) intentionally not run
  for this checkpoint per user instruction; the two fixes are unverified on
  screen beyond 'paint op now reaches ui::paint' and 'controls are children'.

- **2026-12-17 — RAM Lighting page port (D16).** `RedlineRam.dll` gained the
  full page (ops 3, 14–30; `hardware/ram/src/ui.rs` + dispatch rewrite, 15
  tests passing, 1 ignored SMBIOS query). Host: new `src/window/ram_bridge.rs`
  (create/seed, show, command, save + apply worker, picker closures, drag,
  paint/paint_item/marquee, resize, destroy); `window.rs` routes RAM timer /
  drag / command / drawitem / paint / relayout through it; `led_pages.rs`
  stripped to pump-only (RAM constants + file format kept); `ram_hardware.rs`
  validates op 3 states before writing via op 1. Workspace gate green:
  `cargo +stable-x86_64-pc-windows-gnu test --workspace --locked` — 133
  passed / 0 failed / 6 ignored. **Not yet verified on screen:** open the RAM
  page on the live machine (DIMM scan, drag, picker, Save and apply) before
  calling task 12 fully closed.