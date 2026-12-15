# 03_PERFORMANCE_AND_LIFECYCLE.md

Companion to `00_MASTER_HANDOFF.md`. Records performance measurements, known bottlenecks,
and the application lifecycle policy. Measurements marked TO MEASURE must be captured before
any optimization work begins.

## Lifecycle policy

- **Startup:** `src/main.rs` creates the main `HWND` (`src/window.rs`) and registers page
  command IDs. Hardware DLL backends (`hardware/{aura,firefly,keyboard,ram}`) are **not**
  loaded at startup; they load on demand by absolute path when the user touches the
  corresponding device page. Startup cost must stay allocation-light: no device enumeration,
  no DLL loads before first use.
- **Runtime:** message loop via `WM_COMMAND` dispatch; GDI painting is immediate-mode (every
  `WM_PAINT` redraws from state). No caching layer exists — repaint cost scales with control
  count, which is why the design system (01) introduces shared drawing helpers rather than
  retaining per-control objects.
- **Tray / exit:** `src/window/background.rs` hosts the tray icon (`Shell_NotifyIconW`).
  Closing the window hides to tray; exit happens only via the custom popup menu's "Exit
  Redline" (`QUIT` → `DestroyWindow` on the owner → WM_DESTROY → `cooling::stop_control` +
  `PostQuitMessage`). The menu window (class `RedlineTrayMenu`) is created lazily on first
  right-click and hidden (not destroyed) on dismiss; `show()` hides it first. All geometry
  constants are logical pixels (app is DPI-unaware; DWM scales the finished window).
  Any new lifecycle behavior must preserve the two-item menu (TRAY-002).
- **Persistence:** profiles are written to `%USERPROFILE%\Documents\Redline` (and `Presets`)
  by `src/settings.rs`; saves are user-triggered, not periodic.

## Known bottlenecks (qualitative)

1. `src/window.rs` (~62 KB) redraws the full page per paint; adding controls linearly
   increases paint cost.
2. Hardware DLL loads are synchronous on first page access; a slow/missing DLL blocks the UI
   thread (no async loading exists).
3. Sensor polling (cooling, `cooling/sensors`) runs on a timer; poll interval is hardcoded —
   TO MEASURE current interval before changing.

## Measurement protocol (to record results)

- Tool: `query performance counter` style manual timing or `Measure-Command` around paint
  loops; record on this machine (GNU toolchain build, release EXE).
- Baseline to beat: debug build from `build.cmd --windows-gnu`; release EXE
  `target/release/Redline.exe`.
- Record: cold start → first paint ms; page switch ms (per page); first device-page open ms
  (includes DLL load); tray hide/restore ms.

| Metric | Baseline | After change | Notes |
|---|---|---|---|
| Cold start → first paint | TO MEASURE | — | |
| Page switch | TO MEASURE | — | |
| First device-page open | TO MEASURE | — | includes DLL load |
| Tray hide/restore | TO MEASURE | — | |

## Rules

- Do not introduce background threads that touch `HWND` outside the UI thread.
- Device enumeration must remain lazy; do not "warm up" DLLs at startup.
- Any polling-interval change must be recorded here with before/after CPU usage.