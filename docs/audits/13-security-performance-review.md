# Audit 13 — Full-Codebase Security & Performance Review

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-17 · Scope: entire codebase incl. the uncommitted D16 RAM port ·
Method: four parallel read-only sweeps (host core, UI layer, hardware DLLs,
build/packaging), cross-checked against audits 01–12 to report only new
findings. Every severity-changing claim below was then re-verified by the
reviewer directly in the code (marked ✓). No code changed.

Severity legend: `M` medium, `L` low, `C` confirmed in code, `S` speculative.

## Findings

### M1 (M, C✓) — Headset worker has no panic guard; wedge is permanent
`src/window/headset.rs` `request()`: the `redline-headset` thread runs
`run(action, owner)` with no `catch_unwind`. On panic the thread dies before
`send`/`PostMessageW(READY)`, and `complete()` is called **only** from the
`headset::READY` arm (window.rs), so `TASK` stays `Some` forever — every later
headset request fails "still reading the headset" until restart. New instance
of the audit-09 gap-2 class (scan/detect workers were fixed; this one wasn't).
Cheap fix: wrap the thread body in `catch_unwind` and send an error reply.

### M2 (M, C✓) — Commander `session::stop()` blocks the UI thread on `join()`
`hardware/commander/src/session.rs` `stop()` holds SESSION across
`task.join()`; the worker checks `stop` only between loop iterations and can be
mid-HID-I/O with 350 ms-per-query retries (multi-endpoint sensor reads make the
worst case ~3 s). Reachable from the UI thread via SESSION_TIMER reap and
window teardown. The lock-across-join is deliberate (documented in-code: no new
session before device release) — report as a freeze-risk tradeoff, not a bug.

### M3 (M, C✓) — Game-profile apply does HID enumeration on the UI thread
`game_profiles::apply_pending` fires from WM_TIMER (window.rs); `apply_profile`
→ `apply_lighting` → `crate::apply` (`HidApi::new()`, main.rs) plus Naga DPI
(`hardware/naga.rs`, a **second** full enumeration) — ~0.5–1 s freeze per game
focus switch on a 101-device machine. PERF-003 moved the identical cooling
path to a worker; this path was missed.

### M4 (M, C✓) — Cooling SAVE blocks on snapshot join + session start
`cooling::apply_plan` → `begin_session` → `sensors::collect_snapshot(true)`
does a blocking worker `join()` over HID round-trips, then starts the monitor
— all synchronously inside WM_COMMAND. Likely by design; the only un-noted
blocking UI-thread hardware wait of its kind.

### M5 (M, C) — Naga panel synchronous DPI/file I/O on the UI thread
`panels/naga.rs` `apply_profiles` does an HID write + profile file save inline;
`profiles()` may HID-read on the UI thread; the raw-input handler runs
`SendInput` per mouse event. Brief freezes per user action, not per paint.

### M6 (L, C) — Commander ops 2/3/28/29: `HidApi::new()` + retry sleeps inline
Per-call full enumeration (~0.5 s-class) on whatever thread the host calls
from; attachment capture adds up to 8×35 ms sleeps and firmware-return
round-trips. The heavy host paths are worker-offloaded; these are not.

### M7 (L, C) — aura/firefly/keyboard: enumeration per dispatch; aura blocks
`HidApi::new()` per op in all three; `AURA_REPORT_LOCK` is a blocking mutex
held across identify + USB round-trips (350 ms read timeout), so a second
apply waits on the first.

### M8 (L, C) — RAM `BusLock` is a global named mutex (local DoS)
`Global\Access_SMBUS.HTP.Method` with an 800 ms wait: any local process can
hold it and make every RAM apply fail BUSY. Inherent to cross-tool mutual
exclusion; abandoned-mutex case handled. Design tradeoff.

### M9 (L, C) — RAM `verified_module` chain aborts on a corrupt first file
`read_module` returns `Err` (not `None`) on hash mismatch, so a corrupted
`Ram Driver\SmbusPIIX4.bin` next to the exe bricks RAM lighting instead of
falling through to `Components`/ProgramFiles. Impact is self-DoS only — the
SHA-256 pin means a planted file can only ever be the official module.

### M10 (L, C-code / unreachable-today) — Latent slice panic in RAM `Bus::call`
`request` is `[u8; 72]`; a 6th input word panics at `&request[..32 + 48]`,
and the `zip` silently drops the 6th word before the panic. All current
callers pass ≤5 words and host frames are always 24 LEDs. Worth a length
guard in the RAM port before commit (uncommitted code — free to fix now).

### M11 (L, C) — Commander PoC marker write to a host-supplied dir
`ui.rs` BUTTON_ID click does `fs::write(dir.join(MARKER_FILE))` on the UI
thread with an arbitrary host-supplied (≤512 B) directory; interior NULs
truncate at the Windows file layer. Same trust domain as the host, marker-only.

### M12 (L, S) — PAGES mutex poisoning is permanent-BUSY (ram + commander ui)
All UI ops use `try_lock`, which keeps failing on a poisoned lock until DLL
reload. No reachable panic inside a PAGES critical section found in release
(i32 coordinate arithmetic wraps, not panics); debug/dev builds only.

### M13 (L, S) — `percent = 0` window can divide by zero in `logical_point`
`scale.rs` append path sets `page.percent = 0` until relayout; a synchronous
owner-draw landing in that window panics. Narrow, speculative.

### M14 (L, S) — Shared timer 950 across pump editor and RAM apply poll
Page switch mid-apply can kill the poll or tick the wrong page; transient
stall at worst (dispatch is gated on `active_page()`).

### M15 (L, C-minor) — Color picker: `settle()` blocks Save; re-click is a no-op
One-time UI-thread wait on the preview worker (by design); a second
"Choose color" click while open only foregrounds and drops the callback.

### M16 (L, S) — Battery tip slice in `update_gauge`
`data.szTip[..label.len()]` would panic if a label ever exceeded the tip
buffer; today's labels are safely short. Defensive only.

### H1 (hygiene, C✓) — TEMP DIAGNOSTIC logging in the uncommitted RAM port
`ram_bridge.rs`, `ram_hardware.rs`, `protocol.rs` log every click/drag/save
synchronously (marked "remove after diagnosis"). Remove before commit —
already on the next-actions list in 00_MASTER.

### Build / packaging / supply chain — no new high/critical
- Downloads are SHA-256-pinned and re-verified on cache hits; the PawnIO
  installer additionally requires an Authenticode signature pinned to
  `namazso.eu` (verified ✓). Nothing executes pre-verification.
- Dependencies: crates.io only, lockfile committed, `--locked` builds, no
  git/path deps or patches, no typosquat-lookalikes; no secrets tracked.
- `LoadLibraryExW` uses absolute paths with `DLL_LOAD_DIR|SYSTEM32` — no
  CWD/PATH hijack surface. EQ DLL embedded via `include_bytes!`; no
  build-machine paths in shipped binaries.
- Low nits: APO DLLs staged in a user-writable dir at build time (transient,
  GUID-named); dev scripts write PNGs to predictable %TEMP% paths; stale
  `hardware/commander/target/build-cache` (gitignored, disk waste only);
  `build.cmd` prepends a hardcoded mingw PATH (build-machine-local).
- Prior notes unchanged: portable ZIP ships `Hardware\*.dll` user-writable;
  `redline-ui-check-{pid}` predictable temp path.

## Checked and found clean (highlights)

- `backend.rs` ABI macro: length/null checks before slicing, 16 KiB caps,
  error-length underflow guard, panic containment — all six DLLs.
- RAM dispatch ops 0–3/14–30: every length validated before slicing; op-1
  masks bounded; SMBus scan/parse fully bounds-checked; port-ambiguity and
  Corsair identity checks before writes.
- settings: atomic_write create-only temps + rename retry + cleanup; registry
  read buffer math; log sanitization/rotation; documents() FFI NUL scan.
- profile_backup: magic/size/bounds/trailing checks, rollback + snapshot order,
  full validation before restore.
- CLI: exact arg matching; bounded color/count parsing; export create-only;
  private-audio re-validated in the elevated copy (GUID must match the live
  endpoint; reparse-point checks before writes).
- UI: macros hook teardown on all paths; EQ registry RAII + 64 KiB import cap;
  COM refs Drop-paired; paint paths use `try_borrow`; resize_preview GDI paired.
- Control-id arithmetic (commander + ram): all subtractions inside
  `.contains()` guards — consistent with audit 01.

## Recommended cheap fixes (owner's call, none applied)

1. M1: `catch_unwind` around the headset worker body (matches the audit-09
   fix pattern; makes the wedge impossible).
2. M10: length guard in RAM `Bus::call` (uncommitted code — fix now or carry
   the note).
3. H1: strip TEMP diagnostics before the RAM commit (already planned).
4. M3: worker-offload the game-profile apply path the way PERF-003 did cooling.

## Current source cross-check

This was a static review before the D16 checkpoint 677cca1. The temporary
per-click RAM diagnostics cited in H1 were removed. The RAM worker join is
off the GUI thread. [Astra](15-astra.md) moves shared preview settling
off the editor save path, checks call lengths and defers cooling startup
until an in-flight snapshot confirms return. Exit and suspend still join
for safe cleanup. The shared SMBus mutex can contend
with processes that can open it. Module validation deliberately fails closed
when a higher-priority copy fails its hash check.

The generic dispatch macro covers AIO, Aura, Commander and RAM. Keyboard and
Firefly have separate legacy entry points and guards. The old report's marker
directory claim verified a bounded, final-NUL field, not Windows truncation
on this machine. Package integrity claims refer to the named pinned assets;
the code review did not establish a general absence of vulnerabilities or a
measured desktop performance baseline.
