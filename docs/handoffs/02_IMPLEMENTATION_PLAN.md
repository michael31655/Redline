# 02_IMPLEMENTATION_PLAN.md

## Current Astra priorities

The [OLED editor pass](../audits/15-astra.md#editor-pass) is implemented and
offline-tested. Owner review is still required. Compare actual input-to-display
latency and tray memory before treating either target as validated.

**Installer checkpoint.** [Current regular packages](../audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial) passed offline validation with the wired and static logo changes. Use a separate development profile for logo control. Keep the held builds unchanged.

**Source checkpoint.** [Module cleanup](../modular/PROGRESS.md#modular-cleanup)
passed offline. Validate a clean install, feature removal and startup before
closing the hardware milestones. Preserve the staged EQ candidate.

**Next acceptance gates.** The owner accepted the persistent headset fix in `7c11489`.
Check [wireless playback EQ first](05_TEST_AND_VALIDATION.md#wireless-eq-first).
The user reports USB-only EQ. The new routing is implemented and has passed
offline checks. Keep the physical mute default and optional LED preference
independent of EQ. Follow the [remaining work order](../../PROJECT_HANDOFF.md#current-work-order).
Then retest [DPI entry](05_TEST_AND_VALIDATION.md#dpi-typing-regression),
Mobo resizing, all side plates and picker consistency. Use a matching owner-approved candidate only. Never overwrite a held beta.
After higher-priority acceptance work, verify both headset earcup logos
with the existing shared color picker and brightness control.

1. Preserve the working build and the owner's settings. Reproduce defects
   against isolated fixtures before changing product behavior.
2. Protect recoverable settings. Validate each included field before save,
   keep unrelated settings intact and reject stale restore approvals.
3. Exercise missing modules, unsupported devices, focus loss and cancellation
   using simulated inputs. Keep physical RAM testing blocked until the owner approves the [administrator RAM handoff](../audits/19-admin-ram-startup.md) checks.
4. Run [offline validation](05_TEST_AND_VALIDATION.md#offline-validation).
   Keep release packaging, Windows UI behavior, live hardware and installation
   as separate acceptance steps. Track current evidence in the
   [Astra audit](../audits/15-astra.md).

> **Note (audit 11, 2026-12-16):** line-number citations in this document reflect the code as of its writing and have drifted since; trust symbol names over line numbers.

Status values: `Identified` → `Specified` → `Implemented` → `Validated`.
`Validated` requires build + tests + (for UI/behavior) user review. Hardware-dependent
requirements may never exceed `Implemented` without an official hardware session
(spec §18/§21; PROJECT_HANDOFF official checklist).

## Requirement register (from spec audit)

| ID | Area | Requirement (short) | Status | Files (evidence) |
|----|------|--------------------|--------|------------------|
| DS-001 | Design system | Token module + shared GDI helpers | **Implemented** (2026-12-14; spec finalized in 01, tokens consolidated in `appearance.rs`, build+tests green, user-reviewed 2026-12-14) | `src/window/appearance.rs:526–549` + literal swaps in `draw_button`/`color_button`/`status`/`swatch`/`card` |
| COOL-001 | Cooling | Device selector removed per DEC-001 | **Implemented** (pending user manual test) | `cooling.rs` — `SELECT`=510 deleted; `select_source()` retains the draft key across scans. Modular: `hardware/commander/src/ui.rs` page shows fan cards only for detected channels (`apply_presence`, step 5d) |
| COOL-002 | Cooling | Show only fans detected on the Commander (DEC-004) | **Implemented** (2026-12-14; pending user manual test) | `hardware/commander/src/ui.rs` owns `presence()` and `apply_presence()`. See `presence_masks_the_sample_channels`. |
| KB-001 | Keyboard | "Choose color" button malformed vs neighbors; button size varied per page | **Implemented** (2026-12-14, committed `e3f44be`+`34c5558`: canonical 140×46 stacked chip+caption "Choose color" button standardized at every call site; header stack shifted up 12px to keep the gutter above the key-grid card; capture-verified on Mobo/Keyboard/RAM pages) | `appearance.rs color_button`, `panels.rs`, `window.rs`, `led_pages.rs` |
| UI-STD-002 | Design system | Empty Choose-color chip uses the same chip slot (fill + outline) as assigned chips; toolbar siblings top-flush with the picker | **Implemented** (2026-12-14, committed `b8b853b`; capture-verified on Mobo Lighting) | `appearance.rs color_button`, `window.rs` |
| UI-STD-003 | Design system | Page-top tab/nav rows standardized to canonical 140×46 with 8px gaps (system row, mouse tabs, headset tabs); Save firmware color 159×46 for label fit | **Implemented** (2026-12-14, committed `18e1aad`; capture-verified on Lighting + Mouse pages; headset row code-identical, not capturable without a device) | `window.rs`, `panels/naga.rs MOUSE_TABS`, `headset.rs` |
| UI-STD-004 | Design system | Canonical 24px vertical gutter between each page's top tab row (y=117, `TAB_ROW_Y`) and the first content element (y=187, `TAB_ROW_Y + 46 + TAB_CONTENT_GAP`); page content shifted per page, painters untouched | **Implemented** (2026-12-14, committed `1904a17`; capture-verified on System, Mouse, Keyboard; headset verified by code math only — no device). Follow-ups: `7ea6f34` (mouse card double-offset + Hot Keys callout band), `c20c8b2` (`MOUSE_TOP` 241→269) | `appearance.rs`, `window.rs`, `panels.rs`, `panels/naga.rs`, `headset.rs` |
| APP-001 | Mouse | App profile combo removed from the Mouse page (user: "causing more of a headache than its worth") | **Implemented** (2026-12-14, committed `4be77e4`; capture-verified DPI + Hot Keys) | `panels/naga.rs` (const/field/combo/handler deleted), `panels.rs` (routing entry deleted) |
| KB-002 | Keyboard | "Lighting" button behavior/label per spec | **Implemented** (2026-12-14 per user: button + `KEYBOARD_LIGHTING` page removed; per-key editing stays on the keyboard page) | `window.rs`, `panels.rs` — id 174 and page deleted |
| MAC-001 | Macros | Hold to repeat with a single key or assigned mouse button | Implemented, live test pending | `panels/macros.rs`, `configure_repeat` and `draft_edit` |
| AUD-001 | Headset | Windows Sonic action and state in Audio | Implemented, listening test pending | `headset.rs`, `update_spatial` and injected display states |
| TRAY-001 | Tray | Tray menu = exactly Open + Exit per user instruction (2026-12-14) | **Implemented** (pending user manual test) | `background.rs` — menu trimmed; PAUSE/REAPPLY/FIRMWARE removed |
| TRAY-002 | Tray | Exactly two menu items (Open/Exit) | **Satisfied (enforced by TRAY-001, 2026-12-14)** | `background.rs` — Open/Exit only |
| TRAY-003 | Tray | Tray behavior validation (reopen, exit, gauge) | **Reopen/exit verified (2026-12-14 harness)**; gauge icon unit-tested, hardware review pending | menu hover+click path; `perf.ps1`; gauge = headset battery icon (unit test) |
| TRAY-004 | Tray | Tray menu renders unclipped at 125% DPI (custom popup geometry + xywh paint arrays) | **Implemented** (2026-12-14, commit `91da7be`; capture-verified 3× zoom; user desktop review pending) | `background.rs` `MENU_*` constants + paint loop |
| PERF-001 | Navigation | Page-switch performance | **Baseline recorded (2026-12-14, 03 table)**; optimization work pending decision | `window.rs` routing; harness `perf.ps1` |
| MEM-001 | Memory | Window-vs-tray resource lifecycle | **Baseline recorded** (2026-12-14, `mem.ps1`; no leak — 03 table) | `background.rs`; measure per 03 file |
| UI-001 | Window | Shared Save button painted white on every has_save page | **Implemented** (2026-12-14; pending user visual review) | `panels.rs` `viewport_proc` — `WM_DRAWITEM` arm → `appearance::draw_button` |
| UI-002 | Window | Mobo-lighting page missing the shared Save button | **Implemented** (2026-12-14; pending user visual review) | `window.rs` `save_apply_command` LIGHTING⇒APPLY, `Group::LightingApply`; `panels.rs` has_save |
| UI-003 | Window | Build/test recipe + hands-free window capture documented so agents never lose the toolchain knowledge | **Implemented** (2026-12-14) | `docs/handoffs/00_MASTER_HANDOFF.md` build block; `docs/handoffs/05_TEST_AND_VALIDATION.md`; `scripts/capture_window.ps1` |

> The register above records the earlier requirements. During the modular
> work, the 35% Cooling plan passed Windows Restart and the one-click
> save build passed automated checks. Astra uses a selectable RAM preset DLL while physical lighting awaits a signed RGB-only path. The original plan records a firmware-logo picker that has since been removed. See [modular START](../modular/START.md)
> and [PROGRESS](../modular/PROGRESS.md) for current status.

## Traceability matrix (first pass)

Spec section → requirement IDs → docs:
- UI design system (spec §UI): DS-001, KB-001, KB-002, MAC-001, AUD-001 → 01, 04
- Defect fixes: COOL-001, KB-001, KB-002, MAC-001, AUD-001, TRAY-001/002/004 → 04
- Navigation performance: PERF-001 → 03
- Memory management: MEM-001, TRAY-003 → 03
- Handoff docs: this file set → all

## Earlier phase plan and current review references

Use [Astra](../audits/15-astra.md) for remaining work.
[Audit 14](../audits/14-security-ui-performance-review.md) is the baseline.
It records the observed trust-boundary, UI and performance issues and the
limits of the current evidence. The single-process RAM work addresses the
runtime architecture. A signed RGB-only interface and physical acceptance remain open.

1. Phase A: audit + baseline + docs (DONE — see 05 file for evidence)
2. Phase B: design decisions + token module; representative page; user review
3. Phase C: defect fixes (KB-001 first — pure geometry, test-covered)
4. Phase D: PERF-001 measurement-driven work
5. Phase E: MEM-001 lifecycle work
6. Phase F: full re-validation + changelog updates

## Rules

- Group related changes with a regression test and the relevant handoff.
  Use build-astra.ps1 and the isolated GNU test environment in 05.
- Never mark `Validated` on package inspection alone (PROJECT_HANDOFF rule).
- DEC-001 resolved 2026-12-14; COOL-001 implemented. Any future control removal (selector
  or otherwise) requires a recorded user decision first (precedent: DEC-001, APP-001).

## RAM selection follow-up

- [x] Reproduced and fixed loss of the previous LED selection on Ctrl-drag.
  The host now passes the Windows `MK_CONTROL` bit through op 26. Both
  `pointer_down` and `drag_begin` use the named flag. The existing
  [contract](../modular/CONTRACT.md#ram-lighting-module-astra-revision-to-d16)
  and preset format are unchanged. The [offline regression](05_TEST_AND_VALIDATION.md#ram-editor-selection)
  passed. This source change has not been deployed to the daily build.
