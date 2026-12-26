# Audit 03 — Multi-Instance / Concurrency Safety

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: low — no corruption, no
memory-safety exposure; worst case is a garbled device write or a redundant process.

## Scope

- GUI single-instance mechanism (`src/window.rs` `run`)
- `RAZER_REPORT_LOCK` (`src/main.rs:303`) — what it does and doesn't cover
- CLI subcommands vs. the running GUI (installed copy + portable copy scenario)
- Settings-file concurrent writes

## Findings

### 1. GUI single-instance: soft class-name guard (works, with caveats)

`window::run()` calls `FindWindowW("RgbToolSettings", null)`; if a window exists it
`PostMessageW(REOPEN)` to it and exits — a second GUI launch (even the portable copy) just
refocuses the first. Class-name lookup is per-session, so this covers installed + portable
couples on one desktop.

Caveats (all minor):
- TOCTOU: two simultaneous launches can both pass `FindWindowW` before either window exists.
  Two windows can coexist (class+null window-name allows it). Requires a double-click race.
- `--startup` goes through `window::run` too, so the guard covers it.
- The guard only covers the GUI. **CLI subcommands never touch it.**

### 2. `RAZER_REPORT_LOCK` is per-process only

`static RAZER_REPORT_LOCK: Mutex<()>` serializes Razer HID request/response exchanges
(`razer_exchange` in `hardware/naga.rs`, `apply_razer` in `main.rs`) **between threads of one
process**. It provides zero cross-process protection.

Exposure: `redline.exe apply RRGGBB ...` run while the GUI is live opens the same device and
writes reports through a *different* handle. Razer exchanges are write-then-read protocols;
interleaving two processes' sequences can mismatch responses, produce a wrong LED state, or a
device-side protocol error. Worst case is cosmetic/transient — next apply overwrites it. No
unsafety: HID buffers are fixed-size and validated (`razer::exchange` checks lengths).

### 3. CLI + GUI concurrency generally

- `check-*` diagnostics and `list` open HID devices read-only; a concurrent GUI poll is
  harmless on Windows (HID opens are shared, no exclusive claim).
- Hardware DLL modules are loaded into whichever process calls them; their statics are
  per-process by definition, so DLL state can't be shared across instances — correct by
  construction.
- Settings files (`settings.rs::atomic_write`, temp + rename): concurrent writers are
  last-writer-wins, never corrupt. Confirmed safe.

### 4. Installed vs. portable test copies

Both register the same window class, so only one GUI can be up (see #1). The realistic
multi-instance risk is **GUI up + CLI run from either copy** (#2), plus the portable-ZIP
trust-boundary note from the security audit (separate hygiene topic).

## Verdict & recommendation

No exploitable or corrupting issue. If the CLI is meant to be used while the GUI runs, the
clean fix is a **named mutex** (`CreateMutexW("Local\\Redline.Hardware")`) held around device
open/exchange in the CLI paths, with a short timeout — a per-process static cannot express
cross-process ownership. Otherwise: document that `apply` should not be run while the editor
is open. Low priority either way.

## Current source cross-check

[Astra](15-astra.md#isolated-build) defers automatic startup path repair
until after the GUI creates its own window. Test copies with a neighboring
.no-startup-sync file skip that repair entirely.
The GUI instance guard is best-effort. Windows sign-in calls start_at_sign_in
before the window-level single-instance check. Do not treat this guard or
the in-process Razer report mutex as a cross-process transaction lock.
Atomic settings writes avoid partial file replacement, but a capture and
restore across several files does not serialize multiple Redline copies.
Check each CLI command separately. The cooling firmware inspection can
temporarily acquire and return controller ownership, even when it does not
write settings.
