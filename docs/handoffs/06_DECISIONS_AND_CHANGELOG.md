# 06_DECISIONS_AND_CHANGELOG.md

**47. Protective mic mute.** Requested on 2027-01-01. The owner's log shows repeated lost handbacks. Source shows each one muted Windows and the next session adopted that mute as the owner's choice. Redline now tracks only a mute it added while the mic was known to be active. A 250 ms watcher drops that record if anyone unmutes. The next working session clears it, unless a button press arrived first. Confirmed firmware handback clears it at once. Uncertain button reports never qualify. A lost health reply is read once more before the session ends. The record stays in memory, because changes made while Redline is closed cannot be seen. Fixture tests only.

**46. Locked recovery file.** Approved on 2027-01-01. Saves stay in the OneDrive Documents folder. The record is created exclusively and held through the save, so another program cannot open it in between. Saves first recover a leftover record. Startup waits about 2.5 seconds for a lock, then loads settings and refuses settings writes until recovery finishes. Mixed old and new files can load in that state. Damaged or conflicting records still stop recovery, and are now logged. An empty record means a finished save that could not be deleted. Fixture tests only.

**45. Review fixes.** With owner approval on 2027-01-01: a locked backup slot no longer blocks a preset save, a failed mic handback logs its real causes without a second request on the closed session, a headset save message survives a device change, and a damaged logo preset points to Headset Lighting. Fixture tests cover the first, third and fourth and the cause reporting. No live test. Entry 46 covers the save recovery file lock.

**44. Maintained copy.** On 2027-01-01 the owner moved ongoing work to `E:\Local AI Projects\Redline Opus`, maintained by Claude Opus. The folder name only identifies the maintainer. App name, settings folder, startup entry and installer identity stay unchanged. The original folder is read-only. At the owner's request on 2027-01-01, GitHub `astra` was merged into `main` and this copy moved to the `opus` branch of the same repository. The offline gate passed at `bba8735` with 394 normal tests, 12 ignored and both isolated gates. See [status](../../PROJECT_STATUS.md#5-automated-testing).

**43. Agent handoffs.** Route by [catalog key](../modules/README.md). Read one handoff, follow its source map only for the relevant behavior and use named fixture checks. [Documentation maintenance](../README.md) explains scope and retrieval. Prior work orders remain in [history](../archive/README.md). This change grants no hardware or publication approval.

**42. Offline release evidence.** Source `4b08c62` passed 394 normal tests, both isolated gates, strict lint, all three disposable package variants and 96 full-package startup simulations. See [local hashes](../audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial). No deployment, installation, hardware tests, Windows changes or owner build changes.

**41. Motherboard static color trial.** Supersedes the automatic Off policy in development. New commands stage exact logo and header 3 colors, enable a temporary shutdown handoff or perform a separate explicit commit. The firmware, controller, layout and preview must match. No live change was attempted. See 05_TEST_AND_VALIDATION.md for the staged plan and conditions to stop.

**40. Profile decoder cleanup.** Replaced ten header branches with a bounded version table and a compile-time check for new fields. Truncation, extra data and unsupported versions are rejected. All 29 profile tests and strict lint passed.

**39. Automated pre-beta checks.** verify-offline.ps1 builds in validation, checks DLL copies, runs locked workspace tests and requires both named isolated tests. At this step 389 passed, 12 ignored in the normal run. Entry 42 records the later total of 394. The two selected tests passed separately including 297 module scenarios. Parsed build-astra.ps1 without staging or publishing.

**38. Local diagnostic export.** Settings > Export report writes only fixed labels, version, eight module selections and 18 preset health states. 28 profile tests including private marker exclusion, navigation, two tray tests and strict lint passed.

**37. Installer failure and upgrade policy.** Verified read-only MSI upgrade ranges and downgrade rejection, five headset feature states including repair, and four failure positions before commit. All three package variants passed both audio checks. These are metadata simulations. Real rollback, external audio state and permanent driver or task effects remain live gates.

**36. Editor resource lifetime.** After three warmups, 64 open / navigate / close cycles retained exactly four GDI and two USER objects each. Font and scale maps were empty each close. This measures Windows objects in the isolated fixture, not live tray RAM. Strict lint passed.

**35. Page responsiveness.** Headset tab changes skip unchanged controls and avoid per-widget visibility reads. Three hidden debug runs of 21 transitions each across three sizes passed, median per run 0.448 to 0.470 ms versus 0.465 to 0.476 before. Small difference, no claim about live devices. Headset layout and lint passed.

**34. Automatic backup rotation.** Before replacing a changed preset the previous validated copy is retained in Backups. Three slots per category. Explicit Import Preset review. Local logo grant excluded. 27 profile tests and strict lint passed.

**33. Native audio engine.** Six DSP checks and the stream recreation test passed. Playback keeps the newest edit during a fade and gently limits peaks above 98% of digital full scale. Wireless listening and mute remain pending.

**32. Stress testing.** 10,000 headset reconnect cycles, 10,000 simulated game and manual DPI changes and 2,048 interrupted in-memory batches passed. These exercise logic without USB or live input.

**31. Headset compatibility.** New saves retain four readable fields and a separate local logo permission with its own reviewed preset. Legacy restore preserves newer slots. 25 profile and 50 headset checks passed.

**30. Current installer validation.** Source `6862bf2` passed optimized offline build, 381 workspace tests, 297 separate isolation cases and strict lint. Rebuilt the eight-DLL regular package three ways. Full Setup passed 23 source checks and 96 RAM scenarios. Empty and partial caches each passed 19 source checks. These are disposable validation copies. Preserve the daily build, current beta and archived wireless EQ candidate.

**29. Lighting recovery simulation.** The production lighting loop accepts a synthetic sender for testing. Exercised every combination of enabled board, keyboard, mouse and pad with each simulated late device followed by a replay, plus header-only profiles and empty selections. Bounded profile, keyboard mode and brightness reads. No extra background timer.

**28. Catalog-driven Astra packaging.** The application and packaging now share `hardware/catalog.txt`. The Astra staging script, ZIP and MSI resolve the same backend stems. Keep `verify-astra.ps1` independent. The 16-bit internal selection mask leaves room beyond eight. A new installer choice still needs layout, routing, registration and test changes.

**27. Actionable failures.** Headset Device and Lighting use a bounded settings read and a common save path. A missing file gets defaults. Invalid data disables automatic control and blocks saving over that file. The other page retains its own saved opt-in. Module failures distinguish missing files, dependencies and wrong architecture. RAM errors separate access denied from driver unavailable. Headset timeouts mention USB and wireless.

**26. Headset resize coverage.** The hidden headset fixture now checks all four tabs at eight successive window sizes including the return to minimum. Rebalanced the EQ button row after detecting Voice clarity clipping at 860 by 540. Both logo controls have the same Choose color caption as their rendered swatch.

**25. Headset tray and hotplug.** Cache only the last successfully posted wireless battery sample and icon size. Rebuild on charge, level, scale or Explorer restart. Release the icon handle immediately. Device events during a worker set one rescan flag. Drain its stale link data and request fresh state once if still needed. Preserve explicit save errors and suspend handling.

**24. Interrupted batch recovery.** Multi-file profile restore and preset publication now write `.redline-pending` before replacement. Recovery runs before default seeding. A fully installed set stays, a partial set returns to the previous generation, and conflicting edits or corrupt records stop recovery. Single-file actions keep atomic replacement. The checksum detects accidental damage only.

**23. Static headset lighting.** Development adds two shared-color earcup previews and
explicit logo control. Only a confirmed USB to radio return with no pending
button input takes the clean exit. Unexpected link loss and failed handback
still request mute. 78 headset tests, the import consent test and strict
lint passed. Retest both connection directions before promotion.

**22. Lighting scope.** Skip animated lighting effects for all devices.
Both headset logos share a single static color and brightness setting.
Drop independent earcup control from the backlog. Preserve the physical
mic button, mute indicator and other devices' existing per-LED controls.

**21. Wired mic LED.** The owner reported the green mic light returning
in USB mode. Apply the existing local choice to the active link. Keep
wireless first, pin Windows capture and HID to the same route and use
separate recovery receipts. The USB report pattern and physical behavior
[passed an isolated live check](05_TEST_AND_VALIDATION.md#usb-mic-led).

**20. Regular installer verification.** Check the embedded audio component
even when the caller omits the optional standalone DLL. Check the generated
catalog and each device marker against the runtime selection rules.
[Release evidence](../audits/16-offline-hardening.md#8-astra-release-verification)

**19. Input routing.** Select the game from the same window that owns
playback. Cancel on scheduling failure or a successful macro list change.
Keep key-up cleanup restricted to delivered key-down and mouse-down events.
Tests use synthetic targets, with no input sent.

**18. Native audio.** While streaming, ignore incomplete writes. During
restore, only recover the observed playback revision while holding the
writer lock. Preserve newer updates. The linked endpoint and preset
checks still apply. No audio configuration or device changes during tests.

**17. RAM frame checks.** Require all 24 colors and a valid selection.
Check the echoed preview against the intended overlay before queueing it.
Report both transfer and port restoration errors. No new device commands.

**16. Cooling startup.** The first acknowledged sample supports the graph,
startup log and confirmation even if their timers arrive in different orders.
Cancelling discovery interrupts its retry delay. The synthetic tests leave
fan thresholds, saved plans and firmware unchanged.

**15. Preset repair.** Use the same scoped reads for missing presets as
for page saves. Validate the whole pending batch before writing. Load
Profile and setup transfer share the saved-file reader and name the
offending preset. No automatic overwrite of damaged files.

**14. Editor consistency.** Align keyboard actions from the scaled swatch.
Use a shared geometry calculation and reuse fonts at equal pixel heights.
Select the DPI number on entry and honor direct rail clicks and fine drags.
Keep the desktop regression open until verified in the full editor.

**13. Module isolation.** Keep catalog failure global and marker failure
local to the affected role. Require both AIO and Commander for pump
transport. The 297 offline configurations include 24 individual fault
cases. A separate example backend exercises the real ABI without devices.

**12. Installer recovery.** Full package inspection now includes 96
simulated enrollment decisions. Explicit retries can complete an interrupted
switch from ordinary startup after ownership checks. Shared drivers and
unrelated startup entries stay outside cleanup. See the
[installer verification record](../audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates).

**11. Missing driver.** The full installer embeds verified PawnIO 2.2.0.
Only RAM plus explicit RAM startup on AMD can install it, and only if
service and both uninstall records are absent. Preserve existing shared
drivers. Settings alone still requires an installed driver. See the
[offline evidence and live checklist](../audits/19-admin-ram-startup.md).

**10. Installer opt-in.** Full Setup can use its existing approval for
**Enable RAM startup**. Default off, gated by RAM selection, no saved
consent on repair. Keep the Settings route for later opt-in. The offline
suite passed 346 tests and both package variants. Verify the actual prompt
count, settings copy and next sign-in on Windows before deployment.

**9. Automatic transfer.** The installed Settings button now requests one
approval and transfers current and saved values separately. The owner
should not run a setup script or recreate profiles. The [test record](../audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates)
covers 343 passing tests and both packaging modes. No live acceptance yet.

**8. Optional administrator sign-in.** The owner changed the prior no-elevation requirement for an installed interactive task only. See the [administrator RAM handoff](../audits/19-admin-ram-startup.md) for the v3 transport, separate profile and outstanding acceptance checks. Historical preset-only decisions below still apply to normal runs.


## Current Astra milestones

- **1. Reliability and recovery** Batch recovery now attempts every rollback. Added delayed startup and fan guard simulations. [Evidence](../audits/16-offline-hardening.md)

- **2. Security** Tightened module loading and automation validation. Keep the Hardware directory local and free of reparse points. [Evidence](../audits/16-offline-hardening.md)

- **3. Performance and lifecycle** Shared compiled macro steps and reduced Cooling refresh work. Repeated editor teardown passed. [Evidence](../audits/16-offline-hardening.md)

- **4. UI consistency** Updated feedback, repeat control and spatial audio status. Added offline layout coverage. [Evidence](../audits/16-offline-hardening.md)

- **5. Game profiles, inputs and reconnects** Hardened macro cleanup, game transitions, mouse remaps and headset status handling. Simulated partial RAM acknowledgements. [Evidence](../audits/16-offline-hardening.md)

- **6. Installer and release** Verified MSI destinations and source matching, negative cases and the separate staged EQ package. Source checks now default to isolated folders. [Evidence](../audits/16-offline-hardening.md)

- **7. RAM driver isolation** Added session ownership, interruption and partial-result checks in the offline core only. Physical output remains unavailable. [Evidence](../audits/16-offline-hardening.md)

- **Cooling and inventory cleanup.** Retired the host editor, duplicate
  history, scan mailbox and proof-of-concept file write. Commander owns
  the sole page. Shared plan validation protects startup and saves.
  Aura, Keyboard and Commander expose selected model inventory through
  op 33. [Offline results](05_TEST_AND_VALIDATION.md#modular-cleanup-checks)
  supersede the historical native fallback notes below.

- **RAM editor split verified offline.** The eighth DLL uses the new
  `ram_ui02` role. It preserves local presets, keeps physical commands
  disabled and shares its reference with the picker. The host caches
  slot states for reopening. [RAM validation](05_TEST_AND_VALIDATION.md#ram-editor-selection)
  covers the hidden editor and module isolation. No driver or release change.

- **Headset source split verified.** The selected DLL supplies audio
  matching, model data and correction presets. The host checks the same
  description before HID and audio work. [Offline verification](05_TEST_AND_VALIDATION.md#headset-module-offline-checks)
  passed with 303 workspace tests and 16 selection cases. Daily and beta
  remain unchanged. No live audio or microphone result for this revision.

- **Mouse source split verified.** Moved device-specific DPI, button,
  stage packing and recovery packet rules to the Naga DLL. Keep the
  [matching build](05_TEST_AND_VALIDATION.md#mouse-module-offline-checks)
  together. The 297 offline tests, 16 selection cases and strict Clippy
  passed. Physical startup and controls remain untested on this revision.

- **Mousepad source split verified.** Firefly now provides USB identity,
  labels and preview geometry alongside its existing HID operations.
  [Offline checks](05_TEST_AND_VALIDATION.md#mousepad-offline-checks) passed
  with 290 tests, 16 selection cases and strict Clippy. No package promotion,
  device access or audio changes.

- **RAM Ctrl-drag fixed in source.** Forward the Windows Ctrl mask (8)
  instead of converting it to 1. The [regression test](05_TEST_AND_VALIDATION.md#ram-editor-selection)
  failed before the fix and passed afterward. The isolated release built,
  283 offline tests passed, the independent 16-case DLL selection check
  passed and Clippy passed with warnings denied. No deployment, hardware
  checks or audio changes.

- **Source documentation policy.** Keep technical rationale and exceptions in
  [the handoffs](00_MASTER_HANDOFF.md#maintenance-notes). Removed 1,283 Rust
  comment lines or tails, 17 PowerShell comment lines and three XML comments
  relative to `f10102d`. Hardware exports load their [safety text](08_MODULE_SAFETY.md)
  directly from Markdown. The packaging script now validates a single
  processing instruction for the device list. Preserve literal configuration
  markers, generated lockfile headers, license assets and externally visible
  strings. This review identified the [RAM Ctrl discrepancy](02_IMPLEMENTATION_PLAN.md#ram-selection-follow-up)
  resolved in the following milestone.
- **Offline evidence.** Compiler tokens matched in all 94 Rust sources
  excluding documentation. All eight PowerShell scripts and six XML or WiX
  files parsed. Regular and private checkbox substitution fixtures matched
  the prior template. The locked isolated release built, 282 workspace
  tests passed, the separate 16-configuration DLL check passed and Clippy
  passed with warnings denied. No installer execution, deployment or
  physical checks. Wireless EQ remains first next session.

- [Motherboard editor](../modular/PROGRESS.md#motherboard-editor) reads
  zone metadata without opening a controller. Discovery reports logo and
  header status independently. The existing shared profile and runtime
  offsets are preserved. No deployment or live checks.

- [Naga UI data](../modular/PROGRESS.md#astra-mouse-checkpoint) now comes
  from the mouse DLL. Hot Keys and Lighting share its preview. The optimized
  host no longer embeds the three Trinity art files. No live input tests.

- [Module isolation](../modular/PROGRESS.md#keyboard-and-module-isolation)
  adds a hardware-free role check before command dispatch in every DLL.
  The K70 map and compact labels now come from the module. A missing Firefly
  DLL no longer triggers Windows HID fallback. Both older HID exports
  retain their original command contracts.

- The owner deferred the [wireless test](05_TEST_AND_VALIDATION.md#wireless-eq-first)
  during a call. It is first next session. The regular package verifier
  checked eight override paths and 30 expected registry entries for the
  staged beta, and rejected a mismatched expected hash. Setup did not run.
  [Replacement status](../modular/PROGRESS.md#replacement-status) separates
  the seven shipped hardware DLLs from built-in RAM and remaining host work.

- [Wireless EQ restore](../audits/15-astra.md#wireless-eq-restore-beta)
  adds a required Setup preparation check and automatic restore for an
  already linked native engine. The read-only check found wireless playback
  with no installed engine. Keep installation and listening tests pending.

- [Wireless EQ status](../audits/15-astra.md#wireless-eq-status-beta)
  checks the saved preset against playback configuration. No extra
  tray timer or audio capture. 254 offline tests, Clippy, module selection
  and both package inspections passed. Live signal verification remains open.

- [Wireless EQ beta](../audits/15-astra.md#wireless-eq-beta) is the first
  acceptance priority. Resolve wireless and wired playback separately
  from capture. Share one preset and verify active targets before helper
  writes. 251 offline tests, Clippy, module selection and both package
  inspections passed. No live audio, setup or promotion. DPI follows EQ.

- [DPI save beta](../audits/15-astra.md#background-dpi-save) keeps edits
  available through disk and USB work. Verify the active DPI before
  confirming. Reuse the same verified mouse for activation and stage
  recovery. Skip unchanged stage writes. 245 offline tests, Clippy
  and module selection passed. No live device test or promotion.

- Reviewed beta after `427e6a5` separates missing receiver evidence from
  read errors and discards interrupted replies after resume. All 238
  offline checks and the separate module selection check passed.
  The daily release remains `7c11489`.

- Isolated the Trinity profile model and stage packing from file I/O.
  Added shared validation and a rollback preflight. The DPI field now
  shows focus independently of the active profile and temporarily releases
  conflicting keyboard macro shortcuts. No physical mouse changes during tests.
  The original input issue remains unconfirmed. See the newer beta above
  for the separate save delay.

- The owner approved and promoted `7c11489`. Astra now saves the wireless LED preference on the Device page. This
  supersedes the session-only decision. Restore software control only
  after an independent wireless check, recovery and ownership checks.
  Do not restore a mute value. Keep the physical checks for future regressions.

- The owner tested and accepted the headset fix at `efd0270`. Promoted
  that beta unchanged to the daily Astra folder. Verified all nine files
  and retained the [previous release](../audits/15-astra.md#daily-astra-update).

- After 4bc59f1, verified two real interrupted-session recoveries. Added a
  locked local receipt, firmware-only recovery and a single guarded RGB
  reopen. The old zero-count buffer release failed. See the Astra audit.
- After 24cdfe7, physical mute was reported working. The owner saw
  “Connecting…” despite later active status reads. Refresh the row using
  cached session state, including on Device re-entry. No new device reads.
- After 887da0f, the owner reported the mic switch reverting immediately.
  The log confirmed rejection 0x03 but lacked the opcode. Beta now opens
  lighting directly, keeps rejection checks and distinguishes open from
  write failures. Wireless probing now precedes USB. Review the
  [acceptance gates](../audits/15-astra.md#wireless-microphone).
- After 8b7849a, Lighting and Hot Keys share one cached top view and draft
  RGB. Check the wheel, side keys and palm when opening the drawer. The
  editor owns the bitmap and releases it on close to tray.
- Beta following 2810bba. Daily remains untouched until explicit approval.
  The owner reported persistent green and a mute lock plus intermittent
  DPI typing. Beta preserves capture state on normal handover, handles
  FF42:2 button events during LED setup and avoids reversing a simultaneous
  endpoint change. Both physical checks remain open.
- Unified all picker dimensions and corrected the motherboard icon transform.
  Recentered Trinity side plates and moved mapping data into the device
  folder. The Lighting view uses a single mouse with photographed keys.
  No separate digit panel. Both earcups are deferred until after modular work.
- 2810bba smoothed diagonal edges. Earlier typing successes are historical.

- After 6e45fc5 the existing DPI readback also drives the live red profile
  badge, selector and Hot Keys readout. The offscreen test checks actual
  badge pixels, numeric drafts, focus, switching both ways and tray reopen.
  Physical button acceptance for the new highlight remains open.

- DPI follow-up after a0cdbe7. The owner verified direct editing. Fixed the
  moving range that put typed values near the middle. Keep full-range drag
  and Shift precision. The panel test exercises the real edit notification
  path, frame clicks, keyboard steps and thumb geometry at two window sizes.

- After 463af05 the owner adopted Astra as the daily release. Updated the
  tachometer and tray battery, DPI editing and notification colors, inline
  saves and profile review, keyboard footer, LED defaults and wireless mic
  switch. Hardware checks remain open. [Evidence](../audits/15-astra.md#daily-astra-update).

- After headset extraction f273b58, updated the OLED theme, card spacing,
  keyboard selection feedback, active DPI indicator and picker comparisons.
  Fixed the Headset 107 / viewport ID collision. Deferred editor hardware reads
  and added offscreen navigation and cleanup tests. See [evidence](../audits/15-astra.md#editor-pass).

For current results and deferred testing see the [Astra audit](../audits/15-astra.md).
Keep the previous checkpoints below as historical evidence. Use
[offline validation](05_TEST_AND_VALIDATION.md#offline-validation) for new work.

- Virtuoso HID moved to the Headset DLL. Its wireless opt-in keeps a single
  session through firmware return. Corrected battery units on refresh.
  Playback, capture and Windows Sonic stay separate from HID.
- `a3bb526` Naga HID moved to its own selectable DLL. Keep serial-bound recovery, full
  batch validation and verified rollback. Live mouse validation is pending.
- `acbbe60` and `725679f` improve macro input handling, duplicate validation,
  focus checks, and retention of unsaved mouse assignments.
- `8dd934f` separates branch builds and packaging under target/astra.
  Keep each release marker and its matching DLL set. Never replace target/release.
- `702c2de` protects saved presets and permits complete lighting recovery.
- `a81ac7d` introduces the simulated RGB-only core. No Windows driver adapter,
  service or approved hardware test exists. Keep Flydigi untouched.
- `6c7f862` and `f18b7a9` retire shared RAM driver access and packaging.
  That revision built the preset editor into the EXE. Current source uses a DLL.
- Commander handoff still needs live verification. Firmware owns headset mute
  by default. The original software test started muted and required explicit
  activation on the matching wireless capture endpoint.

> Historical checkpoint. D16 landed in 677cca1 and GitHub main was
> fast-forwarded there. The user requires one Redline process and declined
> a RAM service and runtime approval prompts. The modular build removed
> the RAM approval commands and pipe. Standard-session driver access remains
> open. [RAM evidence](../modular/RAM_MODULE_REPORT.md) · [Baseline review](../audits/14-security-ui-performance-review.md)

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

Preserve the earlier dated decisions and changelog. Append new decisions with a revision and evidence link.

## Decisions

- **2026-12-16 — Move from Cooling to the motherboard module.** The user confirmed
  the saved 35% plan applied promptly after Windows Restart. Detailed pump mapping,
  full shutdown, and Commander firmware writes are deferred. The user will provide
  Mobo Lighting feedback before implementation.

- **2026-12-15 — Modular workstream decisions live in `docs/modular/PROGRESS.md`** (D1–D11:
  module UI scope, host-prep-first, WM_APP/timer reservations, separate release folder,
  pump→Commander, frozen legacy ABIs, worktree separation, Cooling scope, session
  ownership, v1-ABI `ui_*` lifecycle ops, §10 paint addendum). The ABI contract itself
  is `docs/modular/CONTRACT.md` (supersedes 07 §3); this register keeps only the pointer.

- **2026-12-15 — PERF-003 — user: cooling page (173) opens with noticeable lag (brief freeze + slow data).** Root causes (measured, temporary `settings::log` timing, removed before commit): (1) `cooling.show(true)` → `refresh()` → `detect()` ran `HidApi::new()` (enumerates 101 HID devices on this machine) synchronously on the UI thread on **every open** — 481–486 ms; (2) `show(false)` tore down the sensor worker and history (`stop_monitor`), so every re-open re-enumerated, re-opened the device and waited ~800 ms for the first sample (empty cards/chart meanwhile); (3) with no hub detected, `tick()` re-ran the full enumeration every 2 s while the page stayed open. `load_plans()` was already gated by a `loaded` flag (not a factor). Fix: async detect (same pattern as PERF-002's dashboard scan), monitor + history survive page switches (hide = `KillTimer` only), no-hub retry re-triggers the async scan. See changelog.

- **2026-12-15 — User confirmed: tray menu clicks fixed and the transparent window flash (startup + tray reopen) is gone.** `docs/window-flash-investigation.md` deleted at the user's request; issue closed. No code change.

- **2026-12-15 — Tray menu click bug — user: "when clicking the menu options it either selects the wrong one that my mouse is not on or it just does nothing at all. i suspect that has something to do with some of the scaling work we did."** Investigated: **not scaling** — geometry/DWM scaling verified correct (161×65 physical at 125%) and mouse coordinates are virtualized consistently for the DPI-unaware app (discriminator click test). Root cause was lParam word order (LOWORD x read as y) plus click dispatch from stale hover state. Fixed + verified (see changelog). The earlier window-flash WIP (`show()` paint-before-foreground) is validated in the same pass and committed together.

- **2026-12-14 — tray capture harness kept in `%TEMP%` per user request** (not committed):
  `traymenu_test2.ps1`, `pxanalyze3.ps1`, `EnumWin2.cs`, `TrayWin2.cs` + captures.
  `%TEMP%` is volatile; the recipe to recreate it lives in 05. No repo files added.
- **2026-12-14 — APP-001 — user: "let's just get rid of the app profile button on the hotkeys
  page its causing more of a headache than its worth."** Implemented: the App profile combo
  (`APP_PROFILE`, items "App profile 1..4") removed from the Mouse page (see changelog);
  binding-profile switching remains available through game profiles.
- **2026-12-14 — KB-002 — user: the keyboard page's "Lighting" button and its `KEYBOARD_LIGHTING`
  page are redundant; remove them.** Implemented: button (id 174) deleted from the keyboard page;
  the `KEYBOARD_LIGHTING` page removed entirely (constant, visibility group, placement/resize,
  nav routing, "Per-key editor" tab on the Lighting page, subtitle/summary entries, and the
  `keyboard-mode.txt "solid"` write — legacy files are still honored by the readers).
  See changelog.
- **2026-12-14 — Mobo-lighting save button — user: "the mobo lighting page should have its save
  and apply button in the same place as all the other pages."** Implemented: `LIGHTING` joined the
  shared Save button (`has_save` + `save_apply_command` → `APPLY`); the old fixed `APPLY` button
  is hidden on `LIGHTING` via new `Group::LightingApply` (still shown on the keyboard/mouse/mousepad
  lighting sub-pages). Resolves the "Known leftover" in the shared-save-button changelog entry for
  the mobo page. See changelog.
- **2026-12-14 — DEC-002 — PENDING:** user replied "i need more info to help you there".
  The original DEC-002 question was not carried into these handoff docs (register stops at
  DEC-001). User must restate the question before a resolution can be recorded.
- **2026-12-14 — DEC-003 — user: "the keyboard page should only be reading the keyboard not
  a mouse."** Verified no code change needed: the keyboard page (`panels.rs`) consumes no raw
  mouse input. Raw input (mouse usage 2 + keyboard usage 6, `naga.rs:327`) is routed only to
  `naga::raw_input`, which ignores every device that is not the Naga mouse
  (`is_naga`, VID_1532&PID_0067) — that path is the mouse-page remap system, not the
  keyboard page. Keyboard-page mouse events are limited to normal UI clicks on the key
  diagram (`KEYBOARD_DOWN`).
- **2026-12-14 — DEC-004 — user: "the cooling page should be just the fans detected by my
  commander device."** Implemented: fan cards now reflect actual sensor presence (see
  changelog). Detection remains limited to the Corsair Commander family
  (cooling.rs `detect()`, vendor 0x1b1c).
- **2026-12-14 — TRAY-001 — user: "in the tray i only want 2 options when you right click
  it. one to open the ui and one to exit which would shut down the program."** Implemented:
  menu trimmed to Open Redline / Exit Redline (see changelog). Exit already shuts the
  program down (DestroyWindow → WM_DESTROY → cooling::stop_control + PostQuitMessage).
- **2026-12-14 — MAC-001 (updated by user): "i want to keep redlines own macro editor, i
  just want to implement some of their functionality into redline."** Decision: the built-in
  macro editor (`panels/macros.rs`) stays; Redline software functionality is to be ported
  into it. Specific feature list pending from user.
- **2026-12-14 — Project moved outside OneDrive** (user).
  Reason: OneDrive sync locks and Mark-of-the-Web/publisher prompts. Original repo in
  `Documents\ChatGPT\RGB Tool` untouched.
- **2026-12-14 — Execution policy set to `RemoteSigned` (CurrentUser)** (agent, to fix AI
  shell-integration detection blocked by `Restricted`). User informed.
- **2026-12-14 — PSReadLine 2.4.5 experiment rolled back**; built-in 2.0.0 active. The
  install into the OneDrive Documents module path triggered untrusted-publisher prompts.
- **Design-system direction:** tokens + shared GDI helpers in `src/window/theme.rs`, then one
  representative page, behavior frozen, resize tests as safety net.
- **DEC-001 — RESOLVED (2026-12-14):** user: "this is a personal piece of software for my
  system only. i only have the 1 so i dont need that drop down." → remove the cooling device
  selector (COOL-001). Multi-cooler guard in `detect_pump_lighting()` kept as a safety error.
- **Phase 4 design tokens — RESOLVED (2026-12-14, derived from code evidence; no user
  question needed per spec §4 "resolve everything determinable from the repository"):**
  - Cut-corner source of truth: `appearance::bevel_points` — already the app's only
    cut-corner construction; the battery-icon test validates its rendering. Cut scale by
    role: 4 micro / 5 small / 6 field / 7 button / 8–10 nav / 11–12 card.
  - Token values: derived from the Macros Save/Apply reference (`[510,554,151,37]`,
    primary `rgb(200,30,43)`) and existing `appearance.rs` state colors — full table in
    `01_UI_DESIGN_SYSTEM.md` §1–§6.
  - Palette scope: **dark-only** — DWM dark mode is forced (`appearance.rs:330`), every
    color is dark, TRAY-001 mandates a dark tray menu. No light-theme code paths exist.
- **Design-system direction (updated):** tokens live in `appearance.rs` (it is already the
  de facto token/helper module); a separate `theme.rs` was NOT created to avoid a second
  design system (spec §3). DS-001 consolidation done; Phase D page migration pending.
- **DS-002 button states — RESOLVED (2026-12-14, user-approved):** disabled = `FIELD`
  fill, `MUTED` ink, `OUTLINE` edge, no accent ring ("dead terminal"); destructive
  variant = `ACTION_SECONDARY` fill + `DESTRUCTIVE` (`rgb(203,34,49)`) ink and edge,
  consumed by game-profile `REMOVE` and macro `DELETE` / step `REMOVE_STEP`; loading
  state N/A (audit found no async operation with UI feedback). Focus edge stays `ACCENT`.
- **DS-006 tray menu typography — RESOLVED (2026-12-14, user: "make the tray font
  something cyberpunk themed too so it fits the style of the app"):** tray popup items
  switch from embedded Space Grotesk 400 to embedded Oxanium-Bold 700 (the app's display
  face, same as sidebar brand / section headings); Bahnschrift fallback kept.
- **DS-005 Save and Apply — VERIFIED (2026-12-14):** the single shared bottom-right
  button (`appearance::save_apply_rect`, 151×37, 24px margins) already covers every
  `has_save` page and never moves between pages; the stale Macros-local `[510,554]`
  reference in 01 §4 no longer exists in code. Client width ≈930px keeps the button
  (x≈755) clear of the Macros status line (right edge 668). No code change.
- **DS-008 button edge width — RESOLVED (2026-12-14, user: "outlines around the remove
  and delete buttons on the macros page look a little bit thin … make sure all the
  buttons follow the same line thickness"):** new token `appearance::BUTTON_EDGE_WIDTH`
  = 2px applied to every control button (`draw_button` + Choose-color); cards, nav,
  fields, swatches, chips keep 1px. Spec: 01 §3/§4.

## Changelog

- **2026-12-17 — RAM Lighting page port (D16, then uncommitted; since merged in 677cca1).** `RedlineRam.dll`
  gained the full page (4 DIMM × 6 LEDs, marquee drag, presets), the SMBIOS
  scan (op 3) and UI lifecycle ops 14–30; `led_pages.rs` is now pump-only.
  Host bridge `src/window/ram_bridge.rs` keeps picker/apply worker/profile
  files/SAVE_APPLY remap; no native fallback. CONTRACT.md RAM section + §7 id
  amendment updated; full host↔module handoff audit in
  `docs/modular/RAM_MODULE_REPORT.md`. Live hardware validation in progress
  (SMBus write needs an elevated session; a fourth, newer DIMM fails with
  `os error 433` — per-address bus diagnostics staged).

- **2026-12-17 — Preset recovery on launch.** Release `8a843d3` repairs
  missing presets regardless of whether the Presets folder already exists.
  Existing files keep their settings. The isolated release check verified all
  17 files on empty storage and unchanged hashes for the other 16 after
  rebuilding one missing file. [Preset creation review](../audits/12-preset-creation.md)

- **2026-12-17 — Dark boot follow-up deferred.** The user confirmed dark
  shutdown and rainbow on power-on and Restart in the automatic build.
  The Off handoff probe is ready for use after new test colors are saved.
  Keep this work scoped to the motherboard module.

- **2026-12-17 — Aura power-state test.** The user observed saved logo and
  header 3 colors during shutdown with standby power. Power-on and Restart
  showed rainbow until Redline restored the runtime colors. Record shutdown
  retention separately from custom pre-Windows color. No code or BIOS changes
  were made for this documentation update.

- **2026-12-16 — Audit and reliability follow-up.** Kept the scan-worker recovery
  guards, prevented Pump and Coolant from entering fan Preview, and stopped
  lighting saves from replacing an unreadable profile. Updated the audit
  conclusions and verified 114 workspace tests and both module diagnostics.
  Cooling reconnect and the physical Aura power-state observations remain open.

- **2026-12-16 — Isolated Aura logo and ARGB header 3.** Fixed the effect-channel
  selection for the observed firmware and topology. The user confirmed colors
  changed independently. Firmware color selection shows that it needs a separate
  save. The static logo was observed in the normal power state before commit.
  Retention through shutdown and startup remains open.

- **2026-12-16 — Cooling restart confirmed and handoff refreshed.** Windows recorded
  a restart and Redline logged the first Commander acknowledgement about three seconds
  after launch. The saved plan matched the baseline. The preceding one-click save
  change (`0dc6803`) passed 111 workspace tests and the module UI probe.
- **Replaceable AIO RGB and iCUE-off Cooling.** Verified separate AIO packaging and model-tagged presets. One Commander transport owns six PWM fan channels and the attachment reports. Explicit sensor snapshots returned to firmware with iCUE closed, and the resize preview now preserves module field text.
- **Shared Commander transport.** Moved the production fan and pump paths behind the same DLL, removed the native HID copy, and preserved the legacy plan keys. The tray retains the active module until a stop and worker join. Live controller and installer selection checks are still open.
- **Commander dashboard and Setup milestone.** The DLL is loaded on Cooling entry, receives native readings, and uses the host controller session for fan changes while Pump Lighting remains native. Passed the extended dashboard diagnostic and 108 tests (6 ignored). Fixed the synchronous audio export in Setup and verified both build variants. The standard embedded MSI and portable ZIP contain the matching Commander DLL. Live device and install checks remain open.
- **2026-12-15 — Commander integration audit.** The GNU release build and isolated module UI probe passed. Dashboard callback reentry remained a likely cause of the reported freeze. Confirmed host framing errors, a hidden Run action, missing active-plan updates from Save, and a missing DLL in both packaging paths. Pump Lighting remained native. See [modular START](../modular/START.md) for current status.
- **2026-12-15 — Modular workstream, task 6 follow-ups:** hub-presence hotfix (`099658f`) — with the bridge armed the module page showed "No supported USB fan controller detected." forever because the hidden native page never ran detection, so op 16 always got hub flag 1; host now kicks `cooling.detect_async()` on Cooling entry and `cooling::SCAN_DONE` re-hides leaked native widgets, re-shows the module with the fresh flag and re-arms the native retry/drain timer (`detect_async` is `pub`; op-17 sample forwarding still not wired). Workspace-ownership docs (`be4b89a`) — recorded the separate checkout and `%TEMP%` scratch directory. WIP checkpoint (`7af4668`, pushed) — first-paint freeze diagnosis: missing `WS_CHILD` on all 30 module controls fixed at the six creation sites in `hardware/commander/src/ui.rs`, and the host-injected `page_id` removed from the op 21/22 framing in `src/window/commander_bridge.rs` per CONTRACT §10; op 21 now reaches `ui::paint` but the app still freezes on the first Cooling paint; temporary dbg probes are committed scaffolding, to be stripped before the final commit; gates intentionally not re-run for the checkpoint per user instruction. Diagnosis plan + decision table: `docs/modular/PROGRESS.md` validation log; `docs/modular/START.md` STATE rewritten.


- **2026-12-15 — Modular workstream, task 6 host bridge (Cooling rendered by `RedlineCommander.dll`; code done, committed 2026-12-15):** new `src/window/commander_bridge.rs` — loads the Commander DLL, creates the page (op 15), arms one 250 ms `SetTimer` with the op-14 id (the module never self-arms), forwards WM_TIMER→17 / WM_PAINT→21 / WM_DRAWITEM→22 / WM_COMMAND→18 / WM_SIZE→19, plus nav show/hide, scan ticks and session start/stop (ops 4/5); the native cooling path stays the fallback while the bridge is disarmed. ABI reconciled against the module op table (op 4 layout, ops 5/11 empty inputs, op 15 NUL-terminated dir, op 18 `u32` command id, op 22 raw `item_state`); CONTRACT §7/§8/§10 updated to match. Gate: `cargo check --workspace` clean, commander 31/31, `check-module-ui` exit 0 (`CARGO_TARGET_DIR=target\build-cache`). Gates green at commit: workspace tests 107 passed / 0 failed / 6 ignored, `build.cmd --windows-gnu` OK (publish included); on-screen pass pending — see `docs/modular/PROGRESS.md` task 6.
- **2026-12-15 — Modular workstream, Cooling plan editor + draft ops 23–25 (step 5d complete):** `hardware/commander` page gains the host planner's standard controls (6 point EDITs `0x1029..=0x102E`, 2 fixed EDITs `0x102F..=0x1030`, RUN `0x1031` owner-draw, labels `0x1032..=0x1036`) with host-mirrored visibility/seeding/status behavior, plus ops 23 `ui_export_plan` / 24 `ui_import_plan` / 25 `ui_set_text` (CONTRACT §7/§10). Harness fixed (`4e33c27`) and `check-module-ui` passes. Gate: commander **31 passed / 0 failed**; workspace **107 passed / 0 failed**; `build.cmd --windows-gnu` OK.
- **2026-12-15 — Modular workstream in a separate worktree:**
  new workstream splitting hardware families and pages into loadable DLL modules.
  Authoritative logs: `docs/modular/CONTRACT.md` (ABI/registry contract, supersedes 07 §3)
  and `docs/modular/PROGRESS.md` (task board, decisions D1–D11, validation log). Landed:
  worktree + baseline gate; dormant host registry `src/modules.rs`; `hardware/commander`
  DLL (`RedlineCommander.dll`: backend ops 0–13 + `ui_*` PoC ops 14–20; `Redline.exe
  check-module-ui` harness passes); host wiring — nav/system pages/tab row/nav glyphs read
  the registry, zero behavior change. Latest: CONTRACT §10 paint addendum (D11) — ops 21
  `ui_paint` / 22 `ui_paint_item` unblock the full Cooling page port (task 5, planned).
  Ops 0–13 are not loaded by any production host path yet (historical — superseded by the task 6 entry above). Gate: workspace tests
  **91 passed / 0 failed**; `build.cmd --windows-gnu` OK.
- **2026-12-15 — Startup-registration hardening (Run value rename + self-heal):** the Run key
  value is renamed from the legacy `RgbTool` to `Redline`; every settings write deletes the
  legacy entry, and `startup_enabled()` treats either name's presence as enabled. New
  `settings::startup_sync()` runs on the normal startup path (`main.rs` `None` arm) and silently
  rewrites the entry when the stored command no longer matches `"<current_exe>" --startup`
  (moved executable, dev→release path change) or a legacy entry lingers; it never writes when
  startup is off. `startup_command()` and `rewrite_needed()` extracted as pure helpers; 5 new unit
  tests cover command encoding + NUL terminator and all legacy × current combinations. Verified:
  `cargo test --workspace --locked` (`stable-x86_64-pc-windows-gnu`) 0 failures; live with the
  debug build, `enable-startup FFFFFF` wrote `Redline = "…\target\debug\Redline.exe" --startup`
  and removed a seeded `RgbTool` value, `disable-startup` exits 0 when neither value exists;
  baseline restored afterwards (autostart off, `profile.txt` restored). The physical
  sign-out/sign-in test (PROJECT_HANDOFF.md:91) remains with the user.
- **2026-12-15 — Module-split strategy document:** new `docs/handoffs/07_MODULE_SPLIT_STRATEGY.md`
  (Codex task brief): current-state inventory of all 8 device implementations, findings (three
  coexisting ABIs, `#[path]` inclusions, Commander shared transport, loader ref-count semantics),
  target `redline_backend_v1` contract, dependency rules, per-device split plans, drop-in
  replacement workflow, validation strategy, and Codex migration order. Pointer added to the
  reading order in 00. Docs-only; no code change.
- **2026-12-15 — Backend split merged (Aura + RAM DLLs) + Mobo pill repaint:** merge commit
  `59f43d8` lands `hardware/aura` and `hardware/ram` as independent DLL crates sharing the
  `redline_backend_v1` C ABI macro in `hardware/backend.rs` (host wrappers `src/hardware/aura.rs`,
  `src/hardware.rs`); `build.cmd`, installer, and packaging scripts carry `RedlineAura.dll` and
  `RedlineRam.dll` alongside Firefly/Keyboard. Verified: `build.cmd --windows-gnu` builds all four
  DLLs + exe; `cargo test --workspace --locked` 0 failures. `src/window.rs`: `apply_scan` repaints
  the status pill, summary, and availability rows after `set_text` (Mobo Lighting pill previously
  kept the stale boot render until the next paint). Merge resolved `src/window.rs` in favor of the
  existing async scan structure (PERF-002).

- **2026-12-15 — PERF-003 (cooling page lag):** `src/window/cooling.rs` — `detect()` (HidApi::new + product-string lookups, ~0.5 s on this machine) moved off the UI thread: `detect_async()` spawns the enumeration, publishes `Vec<Source>` via `Mutex` (`DETECT_RESULT`) and posts `WM_APP+11` (`SCAN_DONE`, handled next to the dashboard scan in `window.rs`); `apply_scan()` applies sources + `show_source()` on the UI thread only, coalesced by `AtomicBool DETECT_BUSY`. `show(false)` now only `KillTimer`s — the sensor worker and 60 s history survive page switches, so re-opening shows the chart immediately (previously: worker torn down, ~800 ms to first sample, empty cards). The no-hub `tick()` retry calls `detect_async()` instead of the synchronous `refresh()` (removed). Measured (harness `cooling_perf.ps1`, 3 open/re-open cycles): open 99–156 ms, re-open 150–178 ms — in line with other pages (123–195 ms); background poll while hidden costs +0.015–0.03 s CPU / 12 s idle (noise-level; before/after recorded per docs/03 Rules). Tests: workspace 61 pass + plugin suites, 0 fail; release build via `build.cmd --windows-gnu`.

- **2026-12-15 — Window-flash issue closed (user-verified):** the `show()` paint-before-foreground fix (commit `1b2aa7b`) resolves the transparent flash at startup and on tray reopen; user confirmed both. `docs/window-flash-investigation.md` removed per user request — the fix lives in `show()` (`SW_SHOW` + `UpdateWindow` before `SetForegroundWindow`), described in the tray-menu changelog entry below.

- **2026-12-15 — Tray menu click fix (HIWORD y) + dispatch from click coords + reopen-flash fix:** user-reported tray menu "selects the wrong one that my mouse is not on or it just does nothing at all". Root cause: `menu_procedure` hit-tested with `l & 0xffff` — the LOWORD is **x**; y is the signed HIWORD. Clicks at client x≥48 (right ~60% of the 129px menu) hit no band (no-op); clicks at x 4–47 ran the item for that x regardless of row (wrong item). The `%TEMP%\traymenu_click.ps1` discriminator (physical +30px over a visually item-1 spot) fires Open → coordinates arrive virtualized, no scaling bug. Fix: `WM_MOUSEMOVE`/`WM_LBUTTONUP` use `((l as u32) >> 16) as i16 as i32`; `WM_LBUTTONUP` dispatches from the click's own coordinates (not stale `MENU_HOVER`); `TrackMouseEvent`/`WM_MOUSELEAVE` clear hover. Same commit lands the previously-uncommitted reopen-flash work: `show()` = `SW_SHOW` + `UpdateWindow` before foregrounding (the historical window-flash investigation was later removed in df4169c). Verification: `menu_item_bands` unit test (workspace 61 pass; build "Finished `release` profile"); real-cursor harness at 125%: item 1 → menu hides + process alive; discriminator → Open; item 2 → process terminated.

- **2026-12-15 — PERF-002 (commit 8c33b8a):** two startup/latency changes.
  (1) `refresh()` (lighting availability scan: HidApi::new + per-device module
  probes + competing-app check) moved off the UI thread: `scan_devices()` runs
  in a spawned thread, result published via `Mutex<Option<ScanOutcome>>` and
  delivered with `PostMessageW(WM_APP + 10)` (`SCAN_DONE`); `apply_scan`
  touches the HWND on the UI thread only, so Rule 60 (docs/03) holds. An
  `AtomicBool` guard coalesces overlapping scans.
  (2) `#![cfg_attr(windows, windows_subsystem = "windows")]` in `src/main.rs`:
  the exe was a console app; Windows allocated a new console on every start
  before WinMain ran (~50 ms of the COLD budget). The private-console detach
  code still runs for safety. Perf harness after: COLD start→hwnd ~350→293 ms,
  REOPEN ~340→253 ms; page switches unchanged (~140–190 ms, dominated by lazy
  first-visit panel builds); memory unchanged (open ~32.3 MB).
- **2026-12-14 — DS-007 per-page layout sweep (runtime, 12 pages):** pixel-metric
  sweep (`%TEMP%\sweep.ps1`) navigates System/Keyboard/Mouse/Headset/Macros plus
  sub-tabs 420/421/108/173/175/176/596 and measures the rightmost non-background
  column against the client−24px margin; scrollbar column excluded as chrome.
  Result: no violations (widest = Keyboard at ~40px margin). Resize gate
  (`fit` tests, 4/4) green. No code change required.
- **2026-12-14 — tray popup ~30% smaller (user):** `MENU_WIDTH` 184→129,
  `MENU_ITEM_HEIGHT` 32→22, `MENU_PADDING` 6→4, font 15→11 (700) in
  `background.rs`. Capture at 125%: 161×65 physical (128.8×52 logical), items
  centered and unclipped. 01 §2 tray row updated in the same commit.
- **2026-12-14 — DS-002/005/006 standardization (DS work package):** `appearance.rs`
  gains the `DESTRUCTIVE` token and disabled/destructive handling in `draw_button`
  (disabled: FIELD fill / MUTED ink / OUTLINE edge; destructive: secondary fill + red
  ink and edge on game-profile `REMOVE`, macro `Delete`, step `Remove`); `fields.rs`
  checkbox fill now uses the token instead of a literal; tray menu font switches to
  Oxanium-Bold 700 (cyberpunk display face, user decision). 01 §2/§4 updated in the
  same commit. Build + workspace tests green; tray capture re-verified at 125%
  (Oxanium-Bold items, centered, unclipped) and Macros page capture shows the
  destructive ink/edge on `Delete` / step `Remove` with the shared Save clear.

- **2026-12-14 — Docs sweep (tray-menu session):** 00 gained a where-we-are snapshot, the
  custom tray menu description, the xywh pitfall, the tray-capture recipe and updated git
  state; 02 gained TRAY-004; 03/04 describe the custom popup menu lifecycle + geometry
  contract; 05 gained the TRAY-004 results row and the tray-capture recipe; root
  PROJECT_HANDOFF gained a pointer to the agent suite and the fix commit. No code changes.
- **2026-12-14 — Custom tray menu window + geometry fix (commit `91da7be`):** the
  owner-drawn tray popup (class `RedlineTrayMenu`) built in the prior session was
  uncommitted; committed here together with the fix for the user-reported 125%-DPI
  clipping: the paint loop passed LTRB rects to `appearance::draw_text` (xywh convention),
  putting item 2's text center at logical y≈73 in the 76px window. Paint now builds
  `[x, y, w, h]` arrays for both the text and the hover band. A runtime debug log (since
  removed) confirmed the app is DPI-unaware (virtualized cursor coords), so constants stay
  logical and DWM scales. Verified: `build.cmd --windows-gnu` "Finished `release` profile";
  workspace tests re-run post-fix (60/0/5 + 2/0/1 + 1/0/0 + 1/0/0); 3× zoom capture shows
  both items centered, band aligned, nothing clipped. User desktop review pending.
  See 04 (contract), 05 (capture recipe).
- **2026-12-14 — Test branch pushed to GitHub (`michael31655/Redline`).** The
  new remote branch tracked `9d9d2e7` while `origin/main` stayed at `236204b`.
  Pre-push scan of all 91 tracked files for tokens/keys/passwords:
  no matches. Git-state line in 00 updated to include `9d9d2e7`. No code changes.
- **2026-12-14 — Capture helpers persisted into the repo:** `tab_cap.ps1` and `tab_diag.ps1`
  copied from `%TEMP%` (volatile) into `scripts\` so the sub-tab capture tooling survives
  session shutdown; referenced from 00 and 05. No code changes.
- **2026-12-14 — Docs sweep (all seven handoff docs audited against code + HEAD):** fixed
  stale KB-002 audit line in 00 (id 174/page are gone, not "posts to 174"); keyboard pick
  geometry in 04 corrected to `[27,117,140,46]` / `KEY_GRID.top` 187; git state in 00 moved
  to HEAD with the full commit chain; APP-001 added to 00 decisions + 02 register; new Mouse
  behavior section in 04 (tabs, layout contract, APP-001, raw-input routing); 710px
  content-width contract documented in 01 §6 and 00 do-not-change; build/capture gotchas
  (exit-1 false-positive, kill Redline, lazy Mouse page, hidden duplicate tab buttons, git
  not on PATH) added to 00 and 05; 05 results table extended through `4be77e4`. No code
  changes in this commit.
- **2026-12-14 — App profile combo removed from the Mouse page (commit `4be77e4`):** after
  UI-STD-004's +28 shift the selector no longer fit: at its old spot it overlapped the Mousepad
  tab, and right of the tab row it clipped at the 710 px content width (`CONTENT_WIDTHS`).
  Per APP-001 it is gone: combo, `app_profile` field, `APP_PROFILE` constant, its
  CBN_SELCHANGE handler (binding-profile switching + status report) and the `panels.rs`
  routing entry removed. Binding profiles remain selectable via game profiles
  (`game_profiles.rs` still validates slots 1..=APP_PROFILES). Build green; tests 60/0/5;
  capture-verified DPI and Hot Keys tabs clean.
- **2026-12-14 — UI-STD-004 follow-up (commit `c20c8b2`):** the "Detected inputs" button
  (y 229..259 after the +28 shift) still overlapped the mouse photo top (241..259), covering
  the top of the mouse head; `MOUSE_TOP` had not moved with the shifted control row. Raised to
  269, restoring the pre-shift 10 px gap (button bottom 259 → photo top 269) and keeping the
  photo (269..521) and the five callout rows (274..488, base +5 below photo top) inside the
  card (bottom 527). Capture-verified Hot Keys; tests 60/0/5.

- **2026-12-14 — UI-STD-004 follow-up (commit `7ea6f34`):** fixed two mouse-page
  regressions left by the +28 content shift. (1) The DPI/Hot Keys main card rects had
  been written as `SIDEBAR_WIDTH + 25` although this page's paint DC and child controls
  are already in viewport coordinates (origin at the sidebar's right edge) — a double
  +217 px offset; cards back to x=25, top kept at `TAB_ROW_Y + 46 + TAB_CONTENT_GAP`
  = 187. (2) The Hot Keys callout band stayed at y=246 while the map-view combo moved
  to 230, so the first callout row clipped under the combo; band base moved to 274 (all
  five rows stay inside the card, bottom 527). Capture-verified DPI + Hot Keys;
  tests 60/0/5.

- **2026-12-14 — UI-STD-004 (commit `1904a17`):** canonical vertical gutter between
  each page's top tab/button row and the content below. New tokens
  `appearance::TAB_ROW_Y` (117) and `appearance::TAB_CONTENT_GAP` (24): tab rows sit
  at 117, first content element at `TAB_ROW_Y + 46 + TAB_CONTENT_GAP` = 187. Content
  shifted per page (mouse +28 in `panels/naga.rs`, headset +21 in `headset.rs`,
  system tiles/firmware card/divider +14 in `window.rs`, keyboard grid band 187..460
  with key rows `193 + 37·row` in `panels.rs`); no painter changes. Keyboard resize
  tests re-based: design-space key rects moved with the grid band and the compact
  case now uses the app's real minimum window height 552 (`ptMinTrackSize.y`) — the
  old 510 was below any reachable window size and the tighter clamp made the key
  height contract unmeetable. Tests 60/0/5; capture-verified on System, Mouse,
  Keyboard; headset verified by code math only (no headset device). Docs: 01 §6/§7/§11,
  02 register, 05 table, 00 git state.

- **2026-12-14 — UI-STD-003 (tab rows, commit `18e1aad`):** user requested the remaining
  top-of-page buttons match the canonical Choose color sizing. System row (Mobo Lighting,
  Pump lighting, RAM lighting, Cooling), mouse tabs (DPI, Hot Keys, Lighting, Mousepad),
  and headset tabs (Device, Audio, Lighting, EQ) → 140×46 with 8px gaps. "Save firmware
  color" kept 159 wide (its 19-char label clips at 140) at height 46, top-flush with its
  picker. Headset row not capture-verified (no headset device installed; the row is
  code-identical to the verified system row). Docs: 01 §7/§11, 02 register, 05 table.

- **2026-12-14 — Commit map (docs audit):** the "(uncommitted…)" labels below are historical;
  `e3f44be` swept the former uncommitted working tree
  (hardware split, docs creation, COOL-001, DS-001, TRAY-001, DEC-004, shared-save fixes,
  KB-001/KB-002 geometry, UI-STD-001); `34c5558` = KB-001 gutter follow-up;
  `b8b853b` = UI-STD-002. Entries above remain append-only history.

- **2026-12-14 — KB-001 + KB-002/UI-003 (uncommitted):** keyboard-page
  geometry and the redundant Lighting page. `panels.rs`: deleted the Lighting button (id 174);
  dropped `KEYBOARD_LIGHTING` from the post-message forward arm, the resize-test page list and
  `Keyboard::resize`; aligned creation-time bounds with the resize layout — help caption
  `[27,95,315,22]`, Choose color `[27,121,128,45]`, Paint selection `[170,121,142,34]`, Fill
  keyboard `[322,121,120,34]`, profile-card caption `[1012,95,132,22]` (the reported
  "overlap" was the stale creation-time bounds showing on the first frame before relayout).
  `window.rs`: removed `KEYBOARD_LIGHTING`(174)/`KEYBOARD_EDITOR_TAB`(177) consts,
  `Group::KeyboardLighting` and its page/apply arms, nav routing, the Lighting-page
  "Per-key editor" tab, subtitle/summary entries and the `keyboard-mode.txt "solid"` save
  (readers kept for legacy files). `build.cmd --windows-gnu` exit 0; redline tests 60/0/5;
  verified with `scripts\capture_window.ps1 -NavId 103/106`.
- **2026-12-14 — Build recipe + capture tool documented (agent):** `00_MASTER_HANDOFF.md`
  now carries the only-working build/test recipe (GNU toolchain; MSVC has no linker on this
  machine) and the capture script lives in-repo at `scripts\capture_window.ps1` so UI changes
  can be reviewed hands-free.
- **2026-12-14 — Shared Save button white-rectangle fix (uncommitted):** the
  shared `SAVE_APPLY` button is a direct child of the viewport, so its owner-draw `WM_DRAWITEM` is
  delivered to `viewport_proc` (`panels.rs`), which previously handled only `WM_NCDESTROY` and
  forwarded everything to `DefWindowProcW` — owner-draw buttons are never painted, so the button
  rendered as a blank white rectangle on every `has_save` page. Added a `WM_DRAWITEM` arm to
  `viewport_proc` that dereferences the `DRAWITEMSTRUCT`, tries `fields::draw_combo_item` first and
  falls back to `appearance::draw_button` (which already styles `SAVE_APPLY` as the red primary).
  `cargo check` clean; redline tests 60/0/5.
- **2026-12-14 — Mobo-lighting page migrated to the shared Save button (uncommitted,
  user decision above):** `LIGHTING` added to `save_apply` `has_save` (`panels.rs`) and
  mapped `LIGHTING => APPLY` in `save_apply_command` (`window.rs`) so the shared button triggers the
  existing lighting save. The old fixed `APPLY` button (id 101) moved from `Group::Lighting` to a
  new `Group::LightingApply` visible only on `KEYBOARD_LIGHTING | MOUSE_LIGHTING | MOUSEPAD`, so it
  is hidden on `LIGHTING` (now uses the shared button) while `feedback`/`summary` stay visible.
  `cargo check` clean; redline tests 60/0/5; release binary rebuilt.
- **2026-12-14 — DEC-004 (uncommitted):** cooling page shows only fans
  actually detected on the Commander. `cooling.rs`: new `present: Cell<u8>` bitmask (default
  0xFF = show all until first sample), pure `presence(&Sample) -> u8` helper, `apply_presence()`
  hides fan cards whose port reports no fan (pump/coolant cards keep the pump-topology rule),
  re-selects the first visible fan when the selection disappears, `tick()` updates the mask on
  every Ok sample, `show_source()` resets to all-visible on rescan, `paint()` skips hidden
  cards. New test `presence_marks_only_ports_with_a_fan`. `cargo check` clean; redline tests
  60/0/5 (baseline 59 + 1).
- **2026-12-14 — TRAY-001 (uncommitted):** tray right-click menu reduced
  to exactly two items — "Open Redline" and "Exit Redline" (`background.rs`). Removed the
  Pause/Resume, Reapply saved settings, and Return fans to firmware items plus the
  `PAUSE`/`REAPPLY`/`FIRMWARE` constants and match arms. The `PAUSED` mechanism remains but
  is no longer settable from the tray (always false); `stop_control` still runs on the exit
  paths in `window.rs`.
- **2026-12-14 — Shared Save-and-apply button (uncommitted):** removed
  all 10 legacy per-page save buttons (`headset.rs` ×4, `cooling.rs` ×1, `led_pages.rs` ×1,
  `panels.rs` ×1, `panels/macros.rs` ×1, `panels/naga.rs` ×2); pages now rely on the shared
  fixed-position button (`panels.rs` `save_apply`) with `SAVE_APPLY` remapped to
  `save_apply_command(active_page())`. `cargo check` clean. Enter-key behavior unchanged
  (no removed button used `BS_DEFPUSHBUTTON`). Known leftover: `window.rs` Lighting *settings*
  page keeps its own `APPLY` button (out of removal scope; folding decision pending).
- **2026-12-14 — DS-001 + Phase B design spec (uncommitted):**
  finalized `01_UI_DESIGN_SYSTEM.md` (full token/typography/geometry/button/layout spec
  audited from code). Consolidated scattered color literals and cut values in
  `src/window/appearance.rs` into named tokens (`ACTION_*`, `NAV_SELECTED_*`,
  `STATUS_*`, `COLOR_PRESSED`, `SWATCH_*`, `CHIP_EDGE`, `CUT_BUTTON/NAV/CARD`) — values
  identical, zero visual change. Build exit 0; tests identical to baseline
  (redline 59/0/5, aura 2/0/1, keyboard 1/0/0, ram 1/0/0) — see 05.
- **2026-12-14 — COOL-001 (uncommitted):** removed the cooling device
  selector combobox (`SELECT` = 510) from `src/window/cooling.rs` per DEC-001. Deleted the
  control creation, `selector` field, layout entry, combobox population in `refresh()`, and
  the `SELECT` command arm; added `source_index()` (remembered key, else first detected
  cooler) used by `start_monitor()`, `toggle_control()`, the SAVE apply path, and
  `show_source()`. Updated `handles()` and the COOLING page subtitle in `src/window.rs`.
  Build `build.cmd --windows-gnu` exit 0; workspace tests green (redline 59/0/5, aura 2/0/1,
  keyboard 1/0/0, ram 1/0/0) — see 05.
- **Uncommitted (working tree):** `hardware/` backend split
  (`hardware/aura.rs` → `hardware/aura/`, new `hardware/backend.rs`, `hardware/ram/`,
  `src/hardware/`), `docs/` handoff set created; modified `Cargo.toml`, `Cargo.lock`,
  `build.cmd`, `installer/redline.wxs`, `package-installer.ps1`,
  `package-portable-test.ps1`, `src/hardware.rs`, `src/main.rs`, `src/window.rs`,
  `src/window/aura_firmware.rs`, `src/window/led_pages/ram_hardware.rs`.
- **Docs (this session):** created `docs/handoffs/00_MASTER_HANDOFF.md`,
  `01_UI_DESIGN_SYSTEM.md`, `02_IMPLEMENTATION_PLAN.md`, `03_PERFORMANCE_AND_LIFECYCLE.md`,
  `04_FEATURE_BEHAVIOR.md`, `05_TEST_AND_VALIDATION.md`, `06_DECISIONS_AND_CHANGELOG.md`.
- **2026-12-14 — UI-STD-001 (committed `e3f44be`):** standardized every
  "Choose color" button to one canonical stacked design (color chip on top, centered
  "Choose color" caption below) at 140×46 — ≈30% smaller than the original Mobo
  Lighting reference. Deleted the side-by-side compact variant from
  `appearance::color_button` (single stacked layout for all sizes); set canonical
  geometry at all call sites: `LightingTile::at` previews + startup/firmware button
  (`src/window.rs`), RAM/Pump pick (`src/window/led_pages.rs`), keyboard pick with
  sibling buttons shifted to `[179,121,142,34]` / `[333,121,120,34]`
  (`src/window/panels.rs`). Build exit 0; tests 60 pass / 0 fail / 5 ignored;
  capture-verified identical buttons on Mobo Lighting, Keyboard, and RAM Lighting.
- **2026-12-14 — KB-001 gutter follow-up:** the canonical 46px-tall keyboard pick
  button closed the gutter against the key-grid card (grid top 166). Header stack
  shifted up 12px (`HEADER_Y` 25→13, `CAPTION_Y` 76→64, help y=95→83, button row
  y=121→109, siblings `[179,109,142,34]` / `[333,109,120,34]`); `KEY_GRID.top`
  stays 166 so the minimum-size grid-height contracts in the resize tests hold.
  Tests 60 pass / 0 fail / 5 ignored; capture-verified gutter restored.
- **2026-12-14 — UI-STD-002 (uncommitted):** empty-state chip
  consistency. `appearance::color_button` drew unassigned chips as a flat `SURFACE`
  text box; they now use the exact same chip slot as assigned chips
  (`SWATCH_EMPTY` fill + `CHIP_EDGE` outline, radius 9) and keep the "No color"
  text as the empty marker (bare `swatch()`/`color_preview()` surfaces keep the
  diagonal slash — they have no room for a caption). Applies app-wide through the
  shared painter: Mobo tiles, ARGB headers, Keyboard, RAM/Pump, firmware pick.
  "Save firmware color" top-flush with its picker: `[784,234,159,38]` →
  `[784,220,159,38]` (`src/window.rs`). Build exit 0; tests 60 pass / 0 fail /
  5 ignored; capture-verified on Mobo Lighting (empty chip slot identical to
  colored chip; all three ARGB header tiles consistent).
- **Docs (this session):** `01_UI_DESIGN_SYSTEM.md` §7 rewritten as the canonical
  Choose color spec (both-state geometry contract, empty-state rule, toolbar
  top-flush rule, KB-001 marked fixed); §6 gained the keyboard header-stack
  exception; new §11 "Consistency protocol" so any future agent edits UI through
  tokens/painters and the documented verify loop.
- **2026-12-14 — Headset > Device simplification:** removed the
  minutes-of-inactivity EDIT + label, the `SLEEP_MINUTES` id, the `sleep_minutes` /
  `sleep_unit` HWND fields, `update_sleep()`, and the `SLEEP` message arm from
  `src/window/headset.rs`; `SAVE_DEVICE` now maps sleep to `(checked, current)` so
  toggling the switch preserves the device's existing timeout. Sleep minutes were
  never persisted (`validate` stores only the two booleans), so no saved-state
  migration was needed. Sleep mode switch stays at `[640,318,176,27]`. Build
  "Finished `release` profile"; workspace tests pass; capture-verified Device
  page: field and label gone, switch intact, no layout regression. Capture note:
  `BM_CLICK` on nav 107 from `capture_window.ps1` did not register (also on a
  restored window); direct `SendMessage(WM_COMMAND, 107 | BN_CLICKED << 16)`
  navigates reliably — use that fallback when a nav id refuses to click.
- **2026-12-14 — Phase D start + TRAY-003/PERF-001 baseline (uncommitted):**
  RAM page migrated (DIMM cards centered in 1044×688 viewport), empty DIMM slot renders the
  standard `SWATCH_EMPTY` chip, Macros subtitle fixed; all three capture-verified via the
  rewritten `%TEMP%\cap.ps1` (EnumWindows + CopyFromScreen; old `FindWindowW("R","R")`
  recipe returned NULL on fresh release instances). New perf harness `%TEMP%\perf.ps1`:
  cold start ~270 ms to HWND / ~2.0 s first paint; page switch 123–195 ms (stability-poll
  protocol); tray hide 0 ms, reopen ~2.5 s, menu exit terminates process in 68 ms →
  **TRAY-003 reopen/exit verified**. Menu click recipe: `0x8008`/`WM_RBUTTONUP` post +
  find `RedlineTrayMenu` + `WM_MOUSEMOVE`/`WM_LBUTTONUP` (no `WM_COMMAND` arm exists).
  MEM-001 `mem.ps1`: open ~32 MB, tray WS flat 1.9 MB ×5 cycles — no leak; poll intervals
  recorded in 03 (cooling 400/2000 ms, dashboard 180 ms).
- **2026-12-14 — Button outline weight unified (DS-008):** new token
  `appearance::BUTTON_EDGE_WIDTH` = 2; `draw_button` and the Choose-color button stroke
  edges at 2px (via `beveled_width`/`rounded_width`), cards/nav/fields/swatches stay 1px.
  Fixes the "thin" look of the small Macros Remove/Delete buttons. Spec: 01 §3/§4.
  Capture-verified (`cap_105.png`, `cap_179.png`), full test suite green, uncommitted.
- **2026-12-14 — Headset Audio page fixes (user-reported, uncommitted):** Spatial sound card
  extended (`headset.rs` paint AUDIO left card h 245→301) so the Windows Sonic button no longer
  sticks out below the box; On/Off status label emptied — the button text alone now shows state
  ("Turn on/off Windows Sonic"). Capture-verified (`cap_107.png`), full test suite green.
- **Baseline:** commit `236204b` "Build a private Equalizer APO playback installer"
  (= `origin/main`, `main`), previous `8275ab7`.
