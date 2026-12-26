# Audit 09 — Panic-Boundary Sweep

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: low — DLL side fully
contained; two host-side gaps (WndProc, worker busy-flags) plus one documented tradeoff (EQ).

## Boundary map

Every place a panic could cross an FFI/thread boundary, and what contains it:

| Boundary | Guard | Verdict |
|---|---|---|
| aura/commander/ram/aio DLLs → host | `export_backend!` wraps dispatch in `catch_unwind` (backend.rs:19–37), panics → "The hardware module failed unexpectedly." | contained |
| firefly DLL (`redline_firefly_v1`) | own `catch_unwind` (firefly lib.rs:45–49) | contained |
| keyboard DLL (`redline_keyboard_v1`) | own `catch_unwind` + length validation (keyboard lib.rs:29–43) | contained |
| commander session worker thread | `catch_unwind` inside the thread (session.rs:228) | contained |
| commander attachment worker | `catch_unwind` (attachments.rs:83) | contained (audit-of-audits addition) |
| color-picker worker | `catch_unwind` (color_picker.rs:64) | contained |
| **Host WndProc / paint callbacks** | **none** | gap 1 |
| **Host worker threads (scan/detect)** | **none** | gap 2 |
| EQ APO DLL (runs in Windows audio process) | `panic=abort` (build.rs:69), no guard possible | tradeoff |

## Gap 1 — host window proc has no panic guard

A panic in host UI code (e.g. an indexing bug like audit 01, a `RefCell` double-borrow)
unwinds out of the `extern "system"` window proc into user32 frames — in practice a hard
process crash, killing the tray app and all pages. The DLL side is bulletproof; the host
side relies entirely on "we wrote the bounds checks correctly." Audit 01's host/module
divergence shows this class of bug exists. A `catch_unwind` wrapper around the window proc
(standard Win32-in-Rust practice) would turn any future panic into a contained error.

## Gap 2 — worker panics can wedge busy flags

`refresh()` (window.rs:1467–1480) and `detect_async()` (cooling.rs:874–886) set
`SCAN_BUSY`/`DETECT_BUSY`, and only reset them in the worker after `PostMessageW`. If the
worker panics before posting, the flag stays `true` forever → scans/detection silently stop
until restart. Probability is low (workers are `Result`-based; `scan_devices`/`detect`
don't obviously panic), but the failure is silent and permanent. Fix: `catch_unwind` the
worker body, or reset the flag on the drop path.

**Fixed 2026-12-16 (authorized):** both worker bodies now `catch_unwind` (window.rs 1475,
cooling.rs 883) and release the flag on panic. Line cites above predate that edit.

## Tradeoff — EQ APO DLL is `panic=abort`

build.rs compiles the APO with `-C panic=abort`: any internal panic aborts the *Windows
audio process* hosting it, not just Redline. No `catch_unwind` is possible in that mode.
Context: the DSP/param parsing was reviewed in the earlier security audit and is
input-validated (`unwrap_or_else` fallbacks only, no bare `unwrap`). Whether "abort beats
unwinding through COM vtables" is the right call is a design decision, not a defect — flag
it if system-audio collateral damage would be unacceptable.

## Verdict

The modular architecture's most safety-critical surface (host↔DLL) is consistently
contained — six DLLs, six guards. The two host gaps are cheap hardening opportunities, not
active bugs; no known panic trigger found in current code.

## Current source cross-check

The discovery workers in Controls::refresh and cooling::Controls::detect_async
now catch panics and report completion. [Astra](15-astra.md) applies
the same rule to headset jobs and recovers missed completion messages
on active headset timer ticks. A backend dispatch catch does not
cover unrelated window callbacks or repair a poisoned mutex. A panic reaching
a Rust non-unwinding extern system callback may terminate the process.
