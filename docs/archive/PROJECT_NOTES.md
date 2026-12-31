> Historical snapshot of `PROJECT_NOTES.md` at `f325adf`. Commands, priorities and approvals are historical. [Current routing](../../AGENTS.md).

# Project Notes

## Current task (Dec 2026): quality investigations, reports only, NO code changes

User asked to investigate 6 items one at a time (not in parallel), writing a report doc
for each into `docs/audits/`. No source code may be modified. Reports are for future
reference only.

### Progress checklist (update after each item)

- [x] Setup: docs/audits/ folder created, this notes file created
- [x] Item 1: Control-ID arithmetic audit — DONE. Report: docs/audits/01-control-id-arithmetic.md
      Verdict: no security issue; 1 minor bug (module show_editor doesn't hide VIEW button for
      pump/coolant channels like host does -> contained OOB panic in plan.preview(6)). No code changed.
- [x] Item 2: Test suite — DONE. Report: docs/audits/02-test-suite.md
      112 passed / 0 failed via GNU toolchain (NO MSVC linker on this machine!). Gaps:
      firefly=0 tests, keyboard/ram=1 each; no test for audit-01 pump-preview panic.
- [x] Item 3: Multi-instance — DONE. Report: docs/audits/03-multi-instance.md
      GUI has soft single-instance (FindWindowW class guard); RAZER_REPORT_LOCK is
      per-process only; CLI+GUI concurrency can interleave Razer reports (cosmetic worst
      case); settings atomic writes safe. Low severity.
- [x] Item 4: eq.rs asserts — DONE. Report: docs/audits/04-eq-selftest-asserts.md
      No issue: all asserts are in #[cfg(test)]; runtime install_dialog is Result+MessageBox.
      REDLINE_EQ_DLL env is per-build, runtime DLL is include_bytes!'d.
- [x] Item 5: Non-Windows paths — DONE. Report: docs/audits/05-nonwindows-paths.md
      ~40 lines of CLI-only shims (main.rs x7 + settings HOME fallback); handoff doc calls
      them compile-inclusion-only. No CI, untested branches. Recommend keep or add Linux CI.
- [x] Item 6: Repo/artifact hygiene — DONE. Report: docs/audits/06-repo-hygiene.md
      The original worktree lost its parent repository and Git commands failed.
      The link was later repaired. At the time, target/ = 2.24 GB (888 MB of it was
      today's cargo test debug dir). Phantom modular/ not reproducible; docs/modular is real.

---

## Audit queue round 2 (added 2026-12-16, same rules: one at a time, reports in docs/audits/, no code changes)

- [x] Item 7: GDI/handle leaks — DONE. Report: docs/audits/07-gdi-handle-leaks.md
      No leaks found statically: every GDI/handle/COM/tray/timer creation is paired incl.
      early-return paths; fonts cached once + released at WM_DESTROY. Runtime check (GDI
      Objects in Task Manager over an hour) recommended but not possible here.
      -> docs/audits/07-gdi-handle-leaks.md
- [x] Item 8: Hot-plug races — DONE. Report: docs/audits/08-hotplug-races.md
      Clean: all device paths Result-propagated, cooling auto-recovers via 2s detect retry,
      headset degrades to status text. Minor nit: monitor thread keeps polling dead device
      every 6s until page closes.
      -> docs/audits/08-hotplug-races.md
- [x] Item 9: Panic boundaries — DONE. Report: docs/audits/09-panic-boundaries.md
      All 6 DLL exports + commander session thread guarded (contained). Gaps: host WndProc
      has no catch_unwind (panic = process crash); worker panics can wedge SCAN_BUSY/
      DETECT_BUSY forever. EQ APO is panic=abort by design (trades host-audio crash for
      no-unwrap-through-COM).
      -> docs/audits/09-panic-boundaries.md
- [x] Item 10: Settings corruption recovery — DONE. Report:
      docs/audits/10-settings-corruption-recovery.md
      All writes atomic (temp+rename, tested); all decoders panic-free and degrade safely
      (backup decoder is textbook: bounds-checked, 7 legacy + current formats, restore rollback).
      Nits: duplicate plan keys collapse last-wins. (CORRECTION: the GUI fallback on
      corrupt lighting.txt is NOT silent — window.rs logs it + shows UI feedback.)
      -> docs/audits/10-settings-corruption-recovery.md
- [x] Item 11: Docs drift — DONE. Report: docs/audits/11-docs-drift.md
      ~80% of handoff line-citations stale (drift +20–100 lines); prose claims still
      accurate; drive.rs in modular/PROGRESS no longer exists (pump logic now in
      commander/wire.rs — audit-11's "merged into aura lib.rs" claim was wrong, fixed).
      USER_GUIDE unaffected. Recommended: symbol-based cites or staleness banner.
      -> docs/audits/11-docs-drift.md

## STATUS: ROUNDS 1–2 COMPLETE (2026-12-16); audits 01–11 written
## FIXES APPLIED 2026-12-16 (authorized): busy-flag panic guards (refresh, detect_async),
## parse_plans leniency comment, staleness banner in all 8 docs/handoffs. Audit-10's
## "silent fallback" nit was retracted — the GUI already logs + shows feedback (window.rs
## 1376–1383). Tests: 112 passed / 0 failed after changes.

## AUDIT-OF-AUDITS 2026-12-16: re-verified every load-bearing claim in reports 01–11.
## CONFIRMED: 01 VIEW-divergence chain (ui.rs 609–610/1019–1024/1306, plan.rs presets
## [u8;6]); 03 (class guard window.rs:352/356, RAZER_REPORT_LOCK main.rs:303 + naga.rs:39);
## 04 (all asserts inside #[cfg(test)] eq.rs:817); 05 (gating notes already accurate:
## ram+commander #![cfg(windows)], others unverified — audit said so); 06 (dangling gitfile,
## no .github); 08 (flag reset on PostMessage fail cooling 895–897/window 1486–87, monitor
## loop sensors.rs 201–227 no device-exit); 09 (all 6 guards + attachments.rs:83 found);
## 10 decoders (decode 67–88, read_entries 90–111, restore rollback 440–447); 11 spot cites.
## ERRORS FOUND & FIXED IN REPORTS: 10 claimed "8 legacy formats" (actually 7 legacy +
## current) and called probe_folder a "unit test" (it is a runtime startup probe,
## settings.rs 266–274); 07 omitted the process-lifetime menu font (background.rs 258–281,
## intentional — added with note); 01 step-2 wording (toggle, not "= true"); 08/09 got
## line-drift notes post busy-flag fix; 09 gap 2 marked fixed. No verdict changed anywhere.
## FOLLOW-UP (same pass): fixing PROGRESS.md's dead drive.rs cite exposed ANOTHER audit-11
## error — it claimed drive.rs merged into aura lib.rs; actually pump logic now lives in
## hardware/commander/src/wire.rs (wire.rs:166) + host sensors.rs. Audit-11 corrected,
## PROGRESS.md annotated. TODO/FIXME scan of all .rs: clean, zero markers.

Deferred to 1.0 state: runtime profiling (GDI object count over ~1h page-flipping,
CPU% of 1400ms/400ms timers, paint cost — Task Manager/ETW). Audit-07 residual risk
is the only static-analysis blind spot it would close.

Reports: docs/audits/01..11. Source edits limited to the fixes above.
## Review follow-up

- Guarded Cooling Preview at command and paint boundaries for Pump and Coolant.
- Lighting Save and apply now preserves an unreadable shared profile.
- Corrected the Cooling reconnect and repository recovery audits. Runtime
  reconnect and Git worktree recovery remain deferred.

## RAM Lighting page port (D16) — 2026-12-17

This section records the early port and diagnostic build. The shipping branch
checkpoint now removes the runtime approval helpers. Follow current RAM
testing and access status in the [RAM report](../modular/RAM_MODULE_REPORT.md).
The [current review](../audits/14-security-ui-performance-review.md) supersedes
the earlier security and performance snapshots for the issues it covers.

- Full page ported into `RedlineRam.dll` (ops 3, 14–30; `hardware/ram/src/ui.rs`),
  host bridge `src/window/ram_bridge.rs`, `led_pages.rs` now pump-only,
  `ram_hardware::apply` validates module op 3 before writing.
- Details in `docs/modular/PROGRESS.md` (D16, task board row 12, validation log).
- Gate: workspace tests 133 passed / 0 failed; `build.cmd --windows-gnu` exit 0.
- Live test (2026-12-17, user machine): selection/picker/frame/scan all log-proven
  working. SMBus write needs an **elevated** session (PawnIO denies non-admin).
  With the newest 4th DIMM installed the write fails `os error 433` (0 slots
  written) — hardware-level, not the port (`protocol.rs` committed state =
  origin/main). Per-address bus diagnostics staged in `protocol::send_buffer`.
- At the time, the remaining tasks were an elevated diagnostic run, cleanup
  of temporary logs in `ram_bridge.rs`, `ram_hardware.rs` and `protocol.rs`,
  and validation before committing. Four existing documentation edits were left untouched.
  Handoff audit: `docs/modular/RAM_MODULE_REPORT.md`.

### Report files (docs/audits/)

- 01-control-id-arithmetic.md
- 02-test-suite.md
- 03-multi-instance.md
- 04-eq-selftest-asserts.md
- 05-nonwindows-paths.md
- 06-repo-hygiene.md

## Session handoff (2026-12-17)

- Wrote `docs/audits/13-security-performance-review.md` (full-codebase
  security/perf sweep; no exploitable holes; top item = headset worker lacks
  catch_unwind → permanent wedge; four UI-thread freeze risks; RAM low notes).
  No fixes applied — user declined, Codex taking over.
- Updated handoffs 00/02/04/05/07 + audits 02/06/07/11 (staleness notes,
  append-style) and `docs/handoffs/06` changelog (RAM port entry).
- Diagnostic build published at `target/release/Redline.exe` (TEMP logging
  active); `Ram Driver\` staged beside it manually — build.cmd does not stage it.
- Log: `%USERPROFILE%\OneDrive\Documents\Redline\Logs\redline.log`.

### Key context

- Current checkout instructions are in [Starting a session](../../PROJECT_HANDOFF.md#starting-a-session).
- Rust workspace: root crate `redline` + hardware/{aio,aura,commander,firefly,keyboard,ram}
- Prior work: malware scan (clean) + security audit (clean, minor notes only)
- If resuming: read this file, find first unchecked item, do that item, write its report,
  check it off here. One item per pass. Do not touch source code.