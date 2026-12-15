# Window Flash Investigation — Research Notes (handoff for Codex)

Date: 2026-12-15
Status: read-only investigation complete; no code changed. Prime suspect identified
with a concrete fix proposal, pending symptom confirmation from the user.

## Symptom

A transparent window flashes briefly at startup, before the Redline main window
appears. Exact trigger wording from the user was not captured (original instruction
was just `test` plus an ask-question answer), so the symptom description below is
inferred. If the flash is NOT at startup, see "Open questions".

## Scope investigated

Read in full (no edits made):

- `Cargo.toml`
- `src/main.rs`
- `src/window.rs`
- `src/window/appearance.rs`
- `src/window/background.rs`
- `src/window/dpi_toast.rs`
- `src/window/game_profiles.rs`
- `src/window/headset.rs`
- `src/window/panels.rs`
- `src/window/panels/macros.rs`
- `src/window/panels/naga.rs`
- `src/window/panels/resize_preview.rs`
- `src/window/panels/scale.rs`

Git state: working tree clean; HEAD is `8c33b8a` (PERF-002), the most recent commit.

## Ruled out

1. **PERF-002 (`8c33b8a`) adding a new window** — its `src/window.rs` diff adds no
   window creation calls. It is an optimization pass (async device scan, subsystem
   attribute). Not a direct source of a new window.
2. **`dpi_toast` (the only `WS_EX_LAYERED` window)** — `dpi_toast::show()` is only
   reachable from (a) `readback` handling inside the message loop and (b)
   `apply_profiles()` via a user click / naga DPI-apply path. Both occur strictly
   AFTER the main window is shown, so the toast cannot flash before the main window.
   It could still be a separate transient-frame issue if the symptom is "toast
   flickers", but not the startup flash.
3. **`WS_POPUP` windows in `panels.rs` / `scale.rs`** — test-only dialogs, not
   created during normal startup.
4. **`panels::viewport`** — a child window, not a top-level flicker source.
5. **Console window flash** — PERF-002 already switched the binary to the
   `windows` subsystem and `main.rs` calls `detach_private_console()`; any old
   console flash is fixed. The reported flash is transparent, not an opaque
   console window.

## Prime suspect: main window shown before its first paint

### Startup chain (from `run()` in `src/window.rs`, ~lines 276–460)

1. `install_saved_*` → `run()`.
2. `CreateWindowExW(WS_EX_DLGMODALFRAME | WS_EX_COMPOSITED, ..., WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, ...)`
   — window is created **hidden** (`WS_OVERLAPPEDWINDOW` contains no `WS_VISIBLE`).
   `WM_CREATE` runs heavy setup synchronously (ensure_controls, reload, macros,
   naga init, watch_devices, headset init, DPI monitor).
3. `background::show(window)` (`src/window/background.rs` lines 126–134):
   ```rust
   pub fn show(window: HWND) {
       hide_menu();
       super::ensure_controls(window);
       remove_icon(window);
       unsafe {
           ShowWindow(window, SW_RESTORE);
           SetForegroundWindow(window);
       }
   }
   ```
4. Control returns to `run()` and enters the message loop. The first messages are
   `WM_SIZE` → `relayout(window)` (`src/window.rs` ~line 1523), then `WM_PAINT`.

### Why this produces a transparent flash

- Between `ShowWindow` and the message loop's `WM_PAINT`, the window is **visible
  but unpainted**. `SetForegroundWindow` in between is a synchronous cross-process
  operation that can take several milliseconds, widening the window.
- `WM_ERASEBKGND => 1` (`src/window.rs` line 780) tells the system the background
  is already erased, so the class background brush (`appearance::background()`) is
  never used to fill the client area before `WM_PAINT`.
- With `WS_EX_COMPOSITED`, the window (and children) are composited by DWM from a
  redirect surface that is transparent/undefined until first paint. DWM can
  present that unpainted surface for a frame or two.
- The first real fill happens in `WM_PAINT` → `appearance::paint_client` →
  `paint_shell` (`src/window.rs` lines 781–783, 1445–1471), which fills the whole
  client rect with `appearance::BACKGROUND` plus the sidebar chrome. That is the
  moment the window "opens" visually.

Net effect: brief transparent/empty rectangle at the main window's bounds, then
the dark shell appears. This matches "a transparent window flashes for a moment
before the main window opens".

## Proposed fix (single call site)

Force a synchronous first paint immediately after `ShowWindow`, before
`SetForegroundWindow` and before returning to the message loop, so DWM never
presents an unpainted frame:

```rust
pub fn show(window: HWND) {
    hide_menu();
    super::ensure_controls(window);
    remove_icon(window);
    unsafe {
        ShowWindow(window, SW_RESTORE);
        // Paint the shell synchronously so DWM never composites an unpainted
        // (transparent) frame between show and the message loop's WM_PAINT.
        UpdateWindow(window);
        SetForegroundWindow(window);
    }
}
```

Notes / alternatives:

- `UpdateWindow` is safe here: after `ShowWindow` the entire client area is
  invalid, so it dispatches `WM_PAINT` synchronously; `paint_client`/`paint_shell`
  fill the full client rect. `UpdateWindow` is available via the existing
  `WindowsAndMessaging::*` glob import in `background.rs`.
- `UpdateWindow(window)` paints only the parent; child controls (viewport,
  buttons) paint in the message loop and will pop in over the already-dark
  shell one frame later. That reads as normal content-loading, not a flash.
- If the residual child pop-in is judged unacceptable, escalate to
  `RedrawWindow(window, null_mut(), (RDW_UPDATENOW | RDW_ALLCHILDREN | RDW_INVALIDATE).as_u32())`
  for a fully synchronous first frame (one-time startup cost; heavier).
- Do NOT try to paint while the window is still hidden (e.g. `UpdateWindow`
  before `ShowWindow`): with `WS_EX_COMPOSITED` the DWM redirect surface may not
  exist yet, the update region would be consumed, and the surface could composite
  unpainted anyway — making the flash worse.
- `background::show` is also the reopen path (tray double-click, tray menu
  "Open Redline"), so the fix covers those cases identically; they were likely
  flashing the same way.

## Verification steps for Codex

1. Apply the one-line change in `src/window/background.rs::show`.
2. `cargo build` (note: `build.cmd` exists at repo root for the full build).
3. Run the app and watch startup: expect the dark shell to appear immediately
   with no transparent flash; controls may populate a frame later.
4. Regression-check the tray flows: hide to tray → double-click tray icon and
   right-click → "Open Redline"; the reopen should also be flash-free.
5. If any flash persists, capture with a high-speed screen recording to confirm
   whether the flashing surface matches the main window's bounds (then the fix
   location is right and timing needs rework) or a different rect (revisit the
   ruled-out list, especially `dpi_toast`).

## Open questions

- Exact symptom confirmation: is the flash strictly at startup, only on tray
  reopen, or also on DPI change / profile apply? (Affects whether `dpi_toast`
  teardown needs its own fix — see "Secondary candidate".)
- Whether the user perceives residual child-control pop-in as acceptable.

## Secondary candidate (only if symptom is not startup)

`src/window/dpi_toast.rs` — the only `WS_EX_LAYERED` window. If the flash is
observed around a DPI change or after `apply_profiles()` (naga DPI-apply path),
inspect its show/hide and layered-window teardown for a transient unpainted
frame, and consider deferring `show()` until the toast has painted.