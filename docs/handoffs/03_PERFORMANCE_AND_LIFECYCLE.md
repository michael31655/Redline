# 03_PERFORMANCE_AND_LIFECYCLE.md

**RAM v3.** The [administrator RAM handoff](../audits/19-admin-ram-startup.md) adds a worker with one active and one pending request. Poll every 50 ms only during transfers. Join on exit. No service. The editor lifetime below is unchanged.


## Offline regression coverage

Cache each original font description for the editor lifetime and share scaled
fonts by base font and actual pixel height. Clear both caches before the base
handles can be reused. Eight simulated scaling sessions each created and
successfully released ten scaled fonts. A second release freed zero. Measure
resident memory, CPU and redraw latency separately on a real desktop.

Run the [offline suite](05_TEST_AND_VALIDATION.md#modular-cleanup-checks)
before measuring. Macro editors and pending repeats share immutable compiled
steps. Test that storage is freed after the last reference. Cooling uses fixed
draw and telemetry buffers and sends op 17 only for new readings or changes to
pump or control flags. A changed status can still refresh independently.
The 12-cycle editor fixture checks control removal. It does not measure GDI
resources, working set or UI latency. Record those separately on an approved build.

## Cooling editor lifetime

Open the DLL page lazily. Timer 0x4900 consumes discovery from this editor
every 250 ms and forwards a new sample once. Timer 944 polls the monitor
queue every 400 ms or retries discovery every two seconds without a hub.
Discovery runs on a worker. Hiding the page drops the pending receiver
and monitor and stops both page timers. Closing an editor cannot leave a
global busy flag or supply a result to a later editor. The DLL owns history.
Timer 949 and the independent session reference continue to protect active
fan control and pending handback. Historical WM_APP+11 timings below
describe a retired design. Re-measure on a future approved build.

## RAM editor lifetime

Only the scan worker calls op 3. The host caches the validated summary or
unavailable result once. Hidden and reopened pages receive it through
op 17. No message on the paint path should query firmware. The page and
picker callbacks share one DLL reference. Drop the page through op 20
before releasing the reference. A late picker callback must reject an
expired handle. The [RAM-only fixture](05_TEST_AND_VALIDATION.md#ram-editor-selection)
checks the DLL leaves memory when the last reference drops.

## Headset model lifetime

Cache the first validated model and its bytes for the process. Recheck them
on each module open. Keep one reader per Windows audio enumeration and
fetch preset text only when requested. Release endpoint handles with their
COM apartment. Keep an active mic session on its original DLL through
handback. Model queries bypass that session lock and add no polling timer.

## Astra editor lifecycle

Keep only the small, validated mouse descriptor and its bytes for the
process lifetime. Compare the bytes and raw identity on backend loads.
A module change requires restart. Avoid loading a DLL per text edit,
drag event or replacement backup row. Validate originals as one batch.
The descriptor cache owns no session, device handle or preview bitmap.

Mousepad metadata is read once per editor and owned by `LightingLayout`.
Release the DLL after the query. Redraw using only the cached layers and
draft color. Let the editor drop those layers on close. Live probes and
color writes separately open the selected module under the report lock.

The mouse preview caches its tinted bitmap with the editor. Its small static
grip and logo masks have no worker or timer. Avoid decoding photos on page
changes. Read the hardware map once per editor from the selected DLL without opening a HID device. The
optional mic worker owns a single receiver session and observes Windows
capture state. Keep firmware handback on stop and fault. The saved
LED choice keeps the existing timer available even without the tray
gauge or voice prompts. Check every five seconds while waiting in the tray.
On a wireless response request a full status before takeover. During a live
session use the cached status and the existing 20-second tray refresh.
Never open a second button reader. Discard interrupted headset replies
after draining the pending worker. A failed read does not establish a
disconnect and must not reset the automatic retry limit. Measure memory and
latency on the real desktop separately from hidden-window checks.

The EQ status check runs on demand when opening EQ, after a save attempt
or on a device change while the tab is open. It uses a short-lived thread
and the existing ready notification. Coalesce concurrent requests, discard
superseded results and drop the receiver at suspend or tray close. Do not
queue playback inspection behind the HID or microphone worker. There is
no EQ timer or resident playback check in the tray.

DPI Save and apply uses `work::interactive` in the existing profile worker.
Keep Windows controls on the UI thread and send only values to the worker.
The completion timer runs only during work. The lane rejects concurrent
profile jobs and drains on exit without calling the editor again. Keep
the existing DPI reader running. Ignore its pending samples and request
a new generation after the transaction. Software shifts received during
the save combine into a net change after success. Regular software hotkeys
and explicit Hot Keys onboard actions still have synchronous paths.

Start the existing background discovery worker at editor creation. The UI can
paint saved colors immediately. Reuse the last scan for lighting tab visits within
three seconds. Hotplug refresh bypasses this time check. Legacy HID enumeration
runs only on fallback. The first-run mouse DPI seed uses a nonblocking report
lock and only applies when saved settings are absent. If the editor wins the race,
it keeps its own draft. SMBIOS inventory is four slot states cached for this
process. Pump, cooling and detailed headset reads remain demand-driven.
Keep hardware application and discovery separate.

On page changes, toggle only affected groups and repaint the viewport, navigation
selection and footer. New controls inherit the current scale. The EQ curve is
computed on first paint and discarded when its draft changes. Mouse art, editor
controls, fonts and temporary drawings drop on close. No hover timer. Keep needed
fan, hotkey, gauge and explicit mic-session work alive. Do not infer RAM savings
from paint timing. See [the test boundary](../audits/15-astra.md#editor-pass).

[Astra cooling changes](../audits/15-astra.md#cooling-transitions) need a
matching Commander DLL. Deferred starts require verified sensor cleanup.
Keep the DLL loaded through stop confirmation. Hardware testing is pending.

See [Astra performance changes](../audits/15-astra.md#performance) for device scan reuse, background profile work and pending desktop tests.
Keep the active release intact.

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

Companion to `00_MASTER_HANDOFF.md`. Records performance measurements, known bottlenecks,
and the application lifecycle policy. Measurements marked TO MEASURE are still open. Rerun relevant benchmarks
when evaluating performance changes.

## Lifecycle policy

- **Startup:** Load Commander only for a matching saved plan, Cooling, or pump topology. Sign-in discovery runs off the UI thread. The host pins the DLL for a running fan session, including in the tray, and releases it after the worker stops. Restart verification recorded the first fan acknowledgement about three seconds after Redline launched. See [current evidence](../modular/PROGRESS.md#validation-log).
- **Runtime:** message loop via `WM_COMMAND` dispatch; GDI painting is immediate-mode (every
  `WM_PAINT` redraws from state). Some painters cache local data, including the color wheel.
  Repaint cost and actual resource use need measurement at the current viewport and scale.
- **Tray / exit:** `src/window/background.rs` hosts the tray icon (`Shell_NotifyIconW`).
  Closing the window hides it when Close to Tray is enabled and tray icon
  registration succeeds. The custom popup menu's Exit action ends the
  background session.
  During shutdown, keep Commander loaded until the stop result has been
  checked. Verify actual firmware handoff separately during live testing. The menu window (class `RedlineTrayMenu`) is created lazily on first
  right-click and hidden (not destroyed) on dismiss; `show()` hides it first. All geometry
  constants are logical pixels (app is DPI-unaware; DWM scales the finished window).
  Any new lifecycle behavior must preserve the two-item menu (TRAY-002).
- **Persistence:** `src/settings.rs` selects the Windows Documents known folder or
  falls back to Local AppData. Both use Redline/Presets inside the active folder.
  Startup can create missing preset files, and the editor explicitly saves changes.

## Historical performance hypotheses to remeasure

[Audit 14 performance findings](../audits/14-security-ui-performance-review.md#performance)
trace the pre-Astra GUI-thread work in profile switching, lighting saves and
cooling ownership transitions. The measurements below are dated snapshots.

1. `src/window.rs` (~62 KB) redraws the full page per paint; adding controls linearly
   increases paint cost.
2. Hardware DLL loads are synchronous on first page access; a slow/missing DLL blocks the UI
   thread (no async loading exists).
3. Sensor polling (cooling, `cooling/sensors`) runs on a timer; poll interval is hardcoded —
   current intervals recorded below (measured 2026-12-14); re-record before changing.

## Measurement protocol for an approved desktop session

- Tool: `query performance counter` style manual timing or `Measure-Command` around paint
  loops; record on this machine (GNU toolchain build, release EXE).
- Use the isolated candidate built by build-astra.ps1. Record the revision,
  display scale, hardware selection and active background features. Never
  open the candidate alongside the daily release.
- Repeat cold and warm measurements separately. Track private bytes,
  working set, CPU time, handle and GDI object counts before and after
  repeated tray cycles. Investigate sustained growth after the UI closes.
  Compare identical workloads and retain raw results outside the repository.
- Record: cold start → first paint ms; page switch ms (per page); first device-page open ms
  (includes DLL load); tray hide/restore ms.

| Metric | Baseline | After change | Notes |
|---|---|---|---|
| Cold start → first paint | 270–283 ms to HWND; ~2.0 s to first visible paint | — | Release EXE, 125% DPI, harness `perf.ps1` (2026-12-14). Visible-paint latency dominated by first-page build. |
| Page switch | 123–195 ms across pages 106/103/104/107/105/178/179/170 | — | Stability-poll protocol: 40 ms grid compare, 2 stable polls, 80 ms floor included in every figure. |
| First device-page open | ~150 ms (page 103 first visit, includes DLL load) | — | Same protocol; DLL load synchronous on UI thread (bottleneck 2). |
| Tray hide/restore | hide 0 ms; REOPEN → visible ~2.5 s; menu Exit → process gone in 68 ms | — | `perf.ps1`; hide = WM_CLOSE, restore = REOPEN post, exit = menu hover+click item 2. |
| Memory lifecycle (MEM-001) | open ~32.4 MB; device page adds ~0.2 MB; tray WS trims to 1.9 MB; flat across 5 open/close cycles | — | `mem.ps1` (2026-12-14). No unbounded growth; WS trim while hidden is expected. |
| COLD start → HWND / REOPEN | ~350 ms / ~340 ms | ~293 ms / ~253 ms | PERF-002 (2026-12-15): async device scan (scan thread + `WM_APP+10` result post; HWND untouched off-thread) and windows-subsystem exe (console-alloc tax removed). 64 tests green; page captures match baseline (≤2 edge px). |
| Cooling page (173) open / re-open | open froze ~481–486 ms (`HidApi::new()` on the UI thread, 101 HID devices); first sample ~800 ms after open (worker torn down on hide → restart + HID round-trips); no-hub pages re-enumerated every 2 s | open 99–156 ms, re-open 150–178 ms (3 cycles, 2026-12-15); first paint immediate from cached history; detect off-thread via `WM_APP+11`; worker + history survive page switches; background poll while hidden +0.015–0.03 s CPU / 12 s idle (noise-level) | PERF-003 (2026-12-15), harness `cooling_perf.ps1` (open/re-open cycles + CPU before/after). Baseline detect cost measured with temporary `settings::log` timing, removed before commit. |

Historical poll intervals from the pre-module baseline are listed here for comparison:
`SetTimer 400 ms` (`cooling.rs:515`; re-open timer `:464`) and 2 000 ms (`:780`); LED dashboard `180 ms`
(`led_pages.rs:401`); resize debounce `16 ms` (`window.rs:832`). Since PERF-003 the cooling sensor
worker kept polling while the page was hidden in that baseline, at +0.015–0.03 s CPU
per 12 s idle. On the current modular branch, the passive Cooling monitor pauses
when the page is hidden. Active fan control stays in the module independently.
Older GUI and tray figures should be remeasured before comparing the current build.

## Rules

- Do not introduce background threads that touch `HWND` outside the UI thread.
- Keep enumeration on demand or on the saved-profile startup path. Keep editor initialization out of sign-in and tray work.
- Any polling-interval change must be recorded here with before/after CPU usage.

## Lifecycle rules

- `src/window.rs` owns Win32 dispatch. On the first page pass hide unused
  children. Later passes update only visibility changes. Inspect the child's
  own `WS_VISIBLE` flag because the viewport may be hidden. Relayout the
  destination on every transition. A null `InvalidateRect` target repaints
  the entire desktop. Skip absent handles.
- Keep inventory and HID enumeration on workers. Release discovery guards on
  panic and failed message posts. Reconcile missing completion messages on
  the existing timer. If Windows delivers a timer early, reschedule the
  remaining interval. Preserve the newest game rule while a worker is busy.
  Recheck the desired rule after slow work so desktop state wins on exit.
- `work.rs` sends immutable drafts across threads. Complete UI work on the
  owner thread, compare revisions and never overwrite newer edits. Reject a
  second commit. Keep painting and processing tray/device messages during a
  blocking save. Drain accepted work at shutdown without opening a dialog or
  committing a pending profile review.
- `background.rs` handles Explorer restarting. A `TaskbarCreated` broadcast
  can arrive while icons still exist. Keep a way back if icon creation fails.
  On reopen rebuild controls before showing the window and explicitly show
  a hidden window. Restore minimized state if foreground activation fails.
  Editor-only fonts, maps, graph and preview buffers expire with the view.
- `src/eq_shared.rs` maps the already-verified file handle. Setup exclusively
  creates control files, opening reparse points directly for inspection.
  Never take ownership of pre-existing files during repair. SYSTEM and
  administrators maintain them, Local Service reads, and the installing
  account receives data access without directory or ACL control. Serialize
  writers across account changes and validate both mappings before updates.
- `src/eq_apo.rs` processes audio in place with matching channel count,
  rate and sample size. Windows serializes format and lock changes with the
  real-time callback. Retry the newest coherent settings after a crossfade.
  Stable sequence numbers are even. Distinguish empty state from a concurrent
  write. A retained parametric curve takes precedence over the graphic EQ.
  The biquad shelf Q sets its center slope. Invalid boost settings bypass
  the boost.

### Headset and lighting work

The editor releases the 160 by 160 earcup mask and pixel buffer when it closes. This drops 153,600 bytes of pixel and mask storage, excluding allocator and object overhead. The two logos reuse one image. The tray retains the last successful battery sample and icon size. It destroys temporary icon handles immediately. Unchanged readings do not regenerate the icon. Clear the cache after Explorer restarts. Multiple device changes during a headset query schedule one fresh read if control is still needed. The new lighting simulation adds no polling thread. Measure real CPU and working set on an approved build later.
