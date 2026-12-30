# 07_MODULE_SPLIT_STRATEGY.md

**Current split.** Commander is the only Cooling editor. Keep generic
profile validation in `hardware/cooling_plan.rs`, startup and storage in
the host, and fan policy and telemetry in Commander. Use the
[model inventory contract](../modular/CONTRACT.md#usb-model-inventory)
for Aura, Keyboard and Commander. The frozen keyboard HID entry remains
separate from model metadata. Review [replacement limits](../modular/PROGRESS.md#replacement-status)
before adding a new model.

**Current source.** All eight DLLs identify their role before dispatch. The K70
DLL supplies the complete key map. Firefly requires its DLL on Windows even
for portable builds. Its [descriptor](../modular/CONTRACT.md#mousepad-editor)
supplies model identity and the preview through a separate metadata export.
Keep the legacy color command intact. See [current ownership](../modular/PROGRESS.md#replacement-status).
The Aura DLL now supplies [board zones and status](../modular/CONTRACT.md#motherboard-editor).
A replacement can omit or reorder headers within the existing slot budget
without changing shared controls. Profile format and setup tracking remain
in the host. The legacy inventory and earlier suggestions below are historical.

Use the [Astra editor contract](../modular/CONTRACT.md) for UI changes.
Module page creation must work before scan completion. Keep inventory
reads on workers and never reset a selection when a reading arrives.
The common footer, navigation and picker lifecycle remain host-owned.

The headset DLL owns HID, model limits, endpoint matching and AutoEq data.
The [host reader](../modular/CONTRACT.md#offline-headset-operations) verifies
the model before device operations. Windows handles, consent and EQ
processing remain in the host and audio components.
The Naga DLL owns HID plus [model and recovery rules](../modular/CONTRACT.md#offline-mouse-operations).
The host bridge in `hardware/naga.rs` owns file I/O, serial matching,
transaction ordering and rollback. Shared controls consume the descriptor.

The shared picker contract lives in `hardware/color_control.rs`. Naga map
metadata lives in `hardware/naga/src/button_map.rs` and ships in the
mouse DLL along with the preview renderer. The host decodes the map,
owns Win32 controls and caches the resulting bitmap. The DLL validates writes.
Do not describe this as complete removal of hardware-specific UI from the host.
For the next headset, change the USB identity constants in
`hardware/headset/src/identity.rs` and the Windows model rules in
`hardware/headset/src/audio_identity.rs`. Supply labels and correction
presets through `metadata.rs`. Update the discovery and response
tests together. Keep COM ownership and endpoint lifetime in the host.
Keep the physical mic button functional across every headset replacement.
Keep both earcup logos on one shared static color and brightness setting.

This records the early design. See the [current ABI](../modular/CONTRACT.md)
and [module guide](../modular/MODULE_GUIDE.md) for shipped behavior. Pump uses
the AIO descriptor and Commander transport. The RAM editor runs in its own DLL. Never replace the active release or a loaded DLL during offline development. Work on astra
and merge to main when requested. The [current review](../audits/15-astra.md)
records remaining module UI and hardware-lifecycle work.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

**Research document — 2026-12-15.** How to split every supported hardware family into its own
loadable module so any module can be dropped, replaced, or swapped for new hardware without
breaking other systems. Written as an executable brief: exact paths, line references, no
ambiguity. Related: `PROJECT_HANDOFF.md` §Hardware modules and installer; `hardware/backend.rs`.
> Historical proposal. The predecessor branch has been merged. Use the
> `astra` checkout. Consult [modular START](../modular/START.md)
> for current implementation status and remaining work.

## Goal

Buying a new mouse, keyboard, DIMM kit, cooler, fan controller, motherboard, or headset must
reduce to: add (or replace) one module crate + one catalog key. The host executable, other
modules, profiles, and installer features must need no changes. Concretely:

- No module source may reference another module's code, nor host `crate::` types.
- A missing or omitted module must degrade cleanly: page hidden or a clean error, no stale
  settings, no hotkeys registered, no interruption of other modules.
- Swapping a DLL file at runtime must not require a rebuild; contract changes must be
  detectable through entry-point versioning.

## Original inventory before the Astra splits

| Catalog key | Device | Implementation today | ABI | DLL | Notes |
|---|---|---|---|---|---|
| aura | ASUS Aura motherboard | `hardware/aura` crate and `src/hardware/aura.rs` wrapper | `redline_backend_v1` | `RedlineAura.dll` | Backend shipped. Host owns the page. Next for review. |
| ram | Corsair Vengeance DDR5 | hardware/ram crate | `redline_backend_v1` | `RedlineRam.dll` | Presets, SMBIOS and guarded administrator RGB. [RAM evidence](../modular/RAM_MODULE_REPORT.md). |
| keyboard | K70 RGB MK.2 | `hardware/keyboard` crate; dispatch `src/hardware.rs:203–223` | `redline_keyboard_v1` (legacy) | `RedlineKeyboard.dll` (built) | Bypasses `Device::module`; host holds the `REPORTS` mutex. |
| firefly | Razer Firefly V2 | `hardware/firefly` crate; dispatch `src/hardware.rs:184–200` | `redline_firefly_v1` (legacy) | `RedlineFirefly.dll` (built) | Vendors `razer.rs` via `#[path]` (`firefly/src/lib.rs:3`); legacy fallback for pre-catalog portable layouts. |
| pump | Capellix XT pump | AIO model module and shared Commander transport | `redline_backend_v1` | `RedlineAio.dll` and `RedlineCommander.dll` | Frame acknowledged live. Individual LED mapping deferred. |
| cooling | Commander ST | Commander DLL discovery, sensors, fan writes and page | `redline_backend_v1` | `RedlineCommander.dll` | Fixed % and firmware return passed live. The saved 35% plan applied after Restart. |
| mouse | Razer Naga Trinity | `hardware/naga.rs` `#[path]`-included into the exe (`src/devices.rs:7–9`) | none | `RedlineNaga.dll` (reserved) | Depends on host `crate::razer`, `crate::razer_exchange` (`src/main.rs:285`), `crate::lock_razer_reports` (`src/main.rs:296`). |
| headset | Virtuoso SE | In exe: `src/window/headset/*` (audio, spatial, device, eq) | none | `RedlineHeadset.dll` (reserved) | Gated inline at `device.rs:146`, `eq.rs:494`; APO/private-audio engine config is host-side. |

## Findings

1. **Three coexisting ABIs.** `redline_backend_v1` (macro in `hardware/backend.rs`) is the only
   contract worth keeping: host-owned buffers, success = output byte count, failure = `-1` plus a
   NUL-terminated message in the caller's error buffer, `catch_unwind`, 16 KiB bounds.
   `redline_firefly_v1` (u32 RGB + capacity) and `redline_keyboard_v1` (u32 status) are ad hoc,
   with different error paths and host-side locking.
2. **Legacy `#[path]` inclusions into the exe.** `hardware/keyboard.rs` and `hardware/naga.rs`
   compile into the executable via `src/devices.rs:4–9`; `hardware/razer.rs` via
   `src/main.rs:18`. (The `#[path]` include of `hardware/aura/src/protocol.rs` at
   `src/main.rs:14` is `cfg(not(windows))`-only — a non-Windows compile inclusion, not runtime
   duplication.)
3. **Shared helper vendored inconsistently.** `razer.rs` is vendored three ways: `#[path]` into
   the exe, `#[path]` into the Firefly DLL, and `crate::razer` references from Naga code inside
   the exe. The Naga DLL split must vendor its own copy.
4. **Commander shared transport.** Pump and cooling share one physical controller: `sensors.rs`
   owns `HANDLE = 0xed` and the `ACCESS` mutex; the fan-control session is separate from passive
   sampling; pump RGB requires a verified Commander software session. One DLL serves both
   `Device::Pump` and `Device::Cooling` (`src/hardware.rs:54`).
5. **Loader semantics.** `loader::Library::load` (`src/hardware.rs:153`) calls `LoadLibraryExW`
   per call and `FreeLibrary` on drop — load on demand, unload after use. Windows reference-counts
   the same DLL path, so per-file static state inside a DLL survives repeated loads; module
   statics are shared between Pump and Cooling loads. State that must outlive unload (pairing
   sessions) needs explicit design.
6. **Discovery is host-side.** The `DEVICES` VID/PID table (`src/main.rs:32–44`) and
   `devices::device` gating (`src/devices.rs:11–25`) are shared across modules; modules should
   own their identity matching.

## Original target module contract

- This historical proposal is superseded by the active [ABI contract](../modular/CONTRACT.md) for UI and legacy exports.
- **One ABI.** Every module exports exactly `redline_backend_v1` via `export_backend!`. Retire
  both legacy entry points (keyboard/firefly migrate; keep legacy entries only during migration,
  remove when done).
- **Per-module operation table.** See the [active contract](../modular/CONTRACT.md).
  Operation numbers are module-specific. Reject unknown operations before
  opening a device. Keep identity checks separate from device probes.
- **Versioning.** A contract change = bump the entry-point name (`redline_backend_v2`). The host
  resolves by name; an older DLL fails cleanly with "no compatible entry point"
  (`src/hardware.rs:168–171`).
- **State ownership.** All transport, session, and report-lock state lives inside the DLL. Host
  wrappers are thin typed facades (the `src/hardware/aura.rs` pattern): open via `Device::module`,
  fixed-size input/output buffers, no host-side mutex gating calls (keyboard's `REPORTS` moves
  into the crate).
- **No host types.** Module crates depend only on std plus declared dependencies (`hidapi`,
  `windows-sys`). Never `use crate::` host types; communicate only through the ABI byte buffers.

## Dependency rules

1. A module crate must not reference host code; a host wrapper must not contain protocol logic.
2. Shared helpers: vendor via `#[path]` (the Firefly pattern) or move into a workspace-internal
   static crate (e.g. `hardware/redline-shared`) that DLLs link statically — never a DLL.
3. Remove a module's `#[path]` inclusion from the exe once it becomes a DLL
   (`src/devices.rs:4–9`, `src/main.rs:18–19`).
4. VID/PID matching lives in the module; the exe's `DEVICES` table remains for inventory display
   only (`print_inventory`, `list-modules`).
5. One `Device` maps to exactly one DLL file name; two `Device`s may share one DLL (Pump/Cooling)
   only when they are one physical controller and the DLL owns the serialization.

## First two replacement examples

- **AIO module.** Owns the cooler model and its device-specific capabilities, pump and coolant telemetry, LED layout, and profile compatibility. The current cooler obtains device access through the shared Commander session. A replacement can use a different transport without a Commander rewrite. Keep the AIO's install choice independent.
- **Commander module.** Owns the attached fan ports, supported sensors and RGB channels, serialized controller access, and firmware takeover and return. The controller must still receive the pump and coolant safety data it requires even with the optional AIO editor absent.
- Keep omission and replacement checks in the release checklist. Use these examples to preserve saved settings and isolate other hardware. Full live measurements and boundaries are in [modular PROGRESS](../modular/PROGRESS.md#validation-log).

## Per-device split plans

1. **Motherboard (Aura)** — **Next.** Address the user's Mobo Lighting feedback.
   The backend and selectable payload exist. The host still owns the page. Use the
   [motherboard module guide](../modular/MODULE_GUIDE.md#motherboard-module) and
   verify logo and header independence before claiming full coverage.
2. **Naga (mouse)** — new `hardware/naga` crate; vendor `razer.rs` via `#[path]`; move
   `razer_exchange`/`lock_razer_reports` (`src/main.rs:285–296`) into the crate; remove the
   `hardware/naga.rs` inclusion from `src/devices.rs`. Preserve DPI navigation and software
   bindings; onboard replacements are separate operations with readback.
3. **Keyboard + Firefly ABI unification** — re-export both crates through `export_backend!`; move
   the keyboard host `REPORTS` mutex into the crate; retire the legacy dispatch at
   `src/hardware.rs:184–223` and both legacy entry points. Keep the Firefly legacy single-file
   portable fallback only if a no-catalog portable layout must still work.
4. **Headset** — largest surface, do last. Move wireless protocol/device control into
   `hardware/headset`; keep APO engine config, endpoint binding, and the private-audio helper
   host-side (Windows endpoint management, not device protocol). Keep pairing data out of Git.
   Native receiver pairing stays blocked until the transaction and recovery path are validated.

## Drop-in replacement workflow

Use the [catalog procedure](../modular/MODULE_GUIDE.md#packaging-a-replacement). Preserve all three fields `key|display name|Backend` when copying a record and keep `hardware/read-catalog.ps1` with the catalog.

- **Catalog key policy** (`hardware/catalog.txt`): keep a key stable for a compatible replacement
  inside the same module; add a new key when two models must coexist as independent installer
  choices.
- **Gating:** Setup writes `Hardware/catalog-v1` plus `Hardware/<id>.module` per selected
  feature. Marker absent → page hidden/disabled; marker present + DLL absent → clean "Device
  module is missing" error. Portable builds without a catalog use the all-enabled convention.
- **Swap test:** replace a DLL file at runtime; the app must start, `list-modules` must report,
  other pages must keep working, and the swapped module must fail cleanly if incompatible
  (version mismatch via entry-point name).

## Validation strategy

- Crate tests: identity matching and fixture-based protocol validation before any hardware write
  (the keyboard test is the model).
- Host tests: marker gating, missing-DLL error messages, no hotkeys registered for a disabled
  module, and cross-module isolation (one module failing must not interrupt another).
- Use the [isolated test recipe](05_TEST_AND_VALIDATION.md#offline-validation).
  Check catalog omissions, mismatched module responses, malformed frames,
  cleanup and a failed operation followed by a valid one. Never probe devices
  or exercise a physical write before the owner approves testing.
- Stage with build-astra.ps1 in target/astra/beta. Only package after approval
  and promotion. Verify marker selection and the eight-DLL delivery set.
  RAM uses the optional editor DLL and the separate
  [offline core](../../drivers/redline-rgb/README.md). Do not ship a driver
  or expose raw bus operations.

## Proposed migration order after current reliability work

Each task = crate + host wrapper + Astra build and packaging wiring + tests + changelog
entry; commit on branch `astra` (worktree) per `docs/modular/CONTRACT.md` §1; `main` untouched.

1. Review the Aura module boundary and Mobo Lighting behavior. Commander and AIO are the existing replacement examples.
2. Naga crate + razer vendoring + `#[path]` removal from `src/devices.rs`.
3. Keyboard/Firefly ABI work when explicitly scheduled. The current legacy exports remain supported.
4. Headset crate (after the pattern is proven twice).
5. Final pass: remove the `razer.rs` `#[path]` from `src/main.rs`; update the
   `00_MASTER_HANDOFF.md` workspace-layout line; full test suite.

Risks: pump RGB depends on the verified Commander software session; RAM output needs the approved installed task; headset pairing/recovery data must never be
committed.

## Replacement rules

- Start with the [export safety requirements](08_MODULE_SAFETY.md). Reject
  incomplete installations and corrupt catalogs. Check the role before
  resolving any command. For a pump-only install include Commander transport
  without enabling its Cooling page. The module table owns navigation, tab
  order, glyphs and reserved IDs. Mobo tab 176 redirects to page 106.
- Commander and RAM page IDs returned by creation are opaque 64-bit handles.
  Use a live parent and writable output for creation. Use the returned page
  only between creation and destruction. Treat HDC and item HWND values as
  borrowed for one call. Use Win32 and per-page font registrations only on
  the dashboard thread. Remove font registrations on destruction. Never
  transfer window handles to the SMBIOS reader.
- ShowWindow and text updates can request owner drawing synchronously. Use a
  nonblocking registry lookup on reentry and yield to the host for redraw.
  The host owns painting setup, double buffering, label colors and timers.
  Pass identity scale and origin to op 21 when the host transform is active.
  For op 22, use the raw item rectangle and a control-local DC. Let the host
  draw foreign IDs. Assign owner-drawn IDs through `GWL_ID`.
- Keep an ordered list of created children in sync with indexed accessors.
  Commander groups the eight readings before eight options, six curve
  fields, two fixed fields, action and labels. RAM groups slot labels,
  status and headings before selection controls and the 24 LEDs.
- The host gives RAM an empty NUL-terminated directory and imports 72 RGB
  bytes through op 24. Exports add the selection mask. Slots remain editable
  even when empty. A 4-pixel marquee threshold distinguishes clicks from
  drags. Clamp to the scaled map, preserve the initial selection for Ctrl,
  cancel on lost capture or hide, and paint the marquee after restoring
  the host transform. Preserve `MK_CONTROL` as a mask through op 26.
  Keep the [bridge regression test](05_TEST_AND_VALIDATION.md#ram-editor-selection).
  Cache only the four inventory states. Op 17 updates labels without
  replacing a draft. Picker callbacks hold their own module reference.
  Require both local writes before reporting success. Timer 950 belongs to
  the pump alone.
