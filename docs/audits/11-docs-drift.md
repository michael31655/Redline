# Audit 11 — Documentation Drift

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: medium (docs only) —
handoff docs' line-number citations are ~80% stale; substance still largely accurate.

## Method

Extracted every `file.rs:NNN` citation from `docs/` and verified ~34 representative spots
against current code (handoffs 00/01/03/07, modular/PROGRESS). USER_GUIDE.md contains no
code citations — unaffected. The audits (01–10) are fresh and accurate by construction.

## Spot-check results

**Accurate:** `main.rs:303` (RAZER_REPORT_LOCK), `main.rs:112–115` (list topology cfg
branches), `main.rs:159/226/288/406` (cfg-region citations), `devices.rs:7/11`,
`panels.rs:291` (CONTENT_WIDTHS), `hardware.rs:168–171` (impl Library region).

**Stale line numbers (content moved, claim usually still true):**
- `handoffs/07`: `main.rs:285` cites `razer_exchange` → now ~305 (the known example);
  `main.rs:296` (lock_razer_reports) → `match pid {`; `main.rs:32` (DEVICES table) →
  `mod eq_shared;`; `hardware.rs:203–223` (keyboard dispatch) → blank/`entry()`;
  `hardware.rs:184–200` (firefly dispatch) → ~200; `hardware.rs:153` (Library::load) → ~169.
- `handoffs/01` (UI design system): the entire token table (`appearance.rs:17–19`,
  `:330`, `:406–407`, `:513–516`) points at wrong lines — constants live elsewhere now.
  Color values themselves match the current `appearance.rs` constants.
- `handoffs/03` (perf): `cooling.rs:515/464/780`, `led_pages.rs:401`, `window.rs:832`
  timer citations all land on unrelated lines.
- `handoffs/00`: `macros.rs:1150` (validation) → `Ok(())`; `:835` region roughly right.
- `modular/PROGRESS`: `cooling.rs:229/238–244`, `ui.rs:105–106`, `window.rs:784–812` off.

**Dead reference:** `modular/PROGRESS` cites `drive.rs:225` — that file no longer exists.
Correction (audit-of-audits): this report originally said "merged into `hardware/aura/src/lib.rs`"
— wrong. It was host-side `cooling::sensors::drive`; the pump logic now lives in
`hardware/commander/src/wire.rs` (pump detection at wire.rs:166) plus host `sensors.rs`.
Fixed in PROGRESS.md 2026-12-16.

## Pattern

Every stale citation drifts forward by 20–100+ lines — consistent with code growth since
the handoffs were written, not with wrong content. The prose claims spot-checked
(pump-over-HID, timer values, keyboard/firefly bypass of Device::module) still describe
reality; only the coordinates rotted.

## Recommendations (owner's call, not applied)

1. Cheapest: banner on each handoff — "line citations reflect code as of <date>; trust
   symbol names over numbers."
2. Better: cite symbols (`razer_exchange in main.rs`) instead of line numbers in docs that
   will outlive commits.
3. `modular/PROGRESS.md` `drive.rs` reference needs a path fix regardless.

## Verdict

Docs are directionally trustworthy, coordinate-wise fossilized. Fix before the next
contributor reads them, or accept the banner approach.

## Update (2026-12-17)

Recommendation 1 was applied: every `docs/handoffs/*.md` carries the audit-11
banner ("trust symbol names over line numbers"). New docs follow recommendation
2 (`docs/modular/RAM_MODULE_REPORT.md` cites symbols, not line numbers).

## Current source cross-check

This report records a spot-check, not a guarantee for all line citations.
The current documentation review checked source identifiers, package paths,
and status wording. Prefer named functions and headings. The older reference
to the Commander drive module describes a historical layout. Current wire
and sensor paths live in the Commander DLL and host cooling bridge.
