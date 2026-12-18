# Audit 07 — GDI / Handle Leak Audit

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: none found (static
analysis; runtime profiling not performed — needs a live session with the app running).

## Method

Inventoried every GDI/kernel handle creation site in `src/` (`CreateSolidBrush`, `CreatePen`,
`CreateFontW`, `AddFontMemResourceEx`, `GetDC/GetWindowDC`, `CreateCompatibleDC`,
`GetIconInfo`, `CreateFileMappingW`, `CreateToolhelp32Snapshot`, `ShellExecuteExW` process
handles, COM allocs, tray icon, timers, subclasses) and checked each against its release call.

## Findings — all paired

| Class | Pattern | Verdict |
|---|---|---|
| Shared fonts/brushes (appearance.rs) | created once in `resources()` behind `OnceLock`, freed by `release_editor_resources()` (DeleteObject + RemoveFontMemResourceEx); callers: window.rs WM_DESTROY (1127), tests | clean |
| Menu font (background.rs `menu_font` 258–281) | AddFontMemResourceEx + CreateFontW once, cached in statics, never released | bounded one-shot, process lifetime by design — not a leak (audit-of-audits addition; original table omitted it) |
| Per-paint brushes/pens (`block`, `beveled_width`, `rounded_width`, fields.rs pen, dpi_toast) | create → use → DeleteObject in the same function | clean |
| Memory DCs (window.rs icon load, panels.rs macro grid, dpi_toast) | GetDC/CreateCompatibleDC → ... → DeleteDC + ReleaseDC, all paths incl. early returns | clean |
| GetIconInfo bitmaps (window.rs:51–60) | hbmMask/hbmColor both DeleteObject'd | clean |
| Tray icon (background.rs) | NIM_ADD (118) / NIM_DELETE (165) paired | clean |
| Process snapshot (background.rs visit_processes) | CloseHandle on every exit path (401, 408) | clean |
| ShellExecuteExW process handle (private_audio.rs) | SEE_MASK_NOCLOSEPROCESS → CloseHandle (120) | clean |
| COM (audio.rs CoInitializeEx/CoUninitialize; CoTaskMemAlloc/Free in spatial.rs, eq.rs, settings.rs) | paired, guard-struct pattern | clean |
| Timers | KillTimer paired at each stop path (window.rs, cooling.rs, commander_bridge.rs) | clean |
| Popups/tooltips/toasts | DestroyWindow on every close path (color_picker, dpi_toast, hover_tips, panels dialogs) | clean |
| Subclasses | SetWindowSubclass with fixed subclassID (replace-not-append); comctl32 drops entries on window destroy | no accumulation |
| Threads | `thread::spawn` sites are one-shot jobs (scan, sensor poll), detached by design | no leak |

HWND lifecycle: controls are created once inside the `CONTROLS` struct and shown/hidden per
page — no per-page-switch window churn; main window destroyed once at WM_DESTROY.

## Residual risk

Static pairing looks textbook, but leaks hide in error paths only hit on real hardware
(e.g. a paint failure mid-draw). If desired, verify empirically: run the app, flip pages for
an hour, watch `Handle Count` / `GDI Objects` in Task Manager (Details tab) — flat lines =
confirmed. That check wasn't possible here (no live session).

## Verdict

No leak found; the codebase consistently pairs create/free, including early-return paths.
Lowest-priority of the round-2 items unless runtime numbers show drift.

## Update (2026-12-17)

The new GDI-heavy RAM module (`hardware/ram/src/ui.rs`, D16 port — outside the
original `src/` scope) was reviewed with the same method: page fonts are
created once in `theme_fonts`/`create`, released in `destroy` (DeleteObject ×3
+ `release_fonts` → RemoveFontMemResourceEx), and the create error paths clean
up too; per-paint brushes/pens/memory bitmaps are paired in-function; the
module never calls SetTimer. No new leak found. The runtime Handle-Count/GDI
profiling suggestion still stands, unperformed.

## Current source cross-check

Host shared fonts are stored in a thread-local Cell, and release_controls
cleans them up when the editor is released, including close-to-tray and
reload paths. The RAM DLL owns its own page resources. Pairing resource
creation and cleanup in source is not a runtime leak measurement.
Repeat resource-count comparisons across editor open/close and with a live
device session separately.
