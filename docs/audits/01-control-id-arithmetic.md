# Audit 01 — Control-ID Arithmetic (underflow / OOB before indexing)

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: 1 minor functional bug, no security issue

## Scope

Every `subtraction-before-index` site in the cooling UI, both sides:

- Host: `src/window/cooling.rs` (`handle`, `paint_button`, `paint`)
- Module: `hardware/commander/src/ui.rs` (`command`, `paint_item_page`, `paint_page`),
  `hardware/commander/src/plan.rs` (`Plan::preview`)

## Method

Traced every control-ID constant (`FAN_CARDS=530`, `PRESETS=520`, `OPTIONS=550` host;
`FAN_CARDS=0x1010`, `OPTIONS=0x1020` module), every subtraction, and every array indexed
by the result, then verified each guard chain end-to-end.

## Verified safe

| Site | Guard | Verdict |
|---|---|---|
| host `handle` 847–861 | `.contains()` range checks before all three `id - CONST` | safe, results 0..7 / 0..5 |
| host `paint_button` 1175–1196 | routed only via `owns_button()` = exactly FAN/OPTIONS windows | safe |
| host `PRESET_NAMES[index]` | `[&str; 8]`, index 0..7 | safe |
| module `command` 604–608 | `.contains()` before subtraction | safe |
| module `paint_item_page` 1345–1412 | `owned` check restricts to same windows; `PRESET_NAMES` `[&str; 8]` | safe |
| module/ui.rs 1292 `index - 6` | inside `else` of `index < 6` in `0..8` loop | safe |
| `channel_name` / `measurement` (both sides) | match with fallback arm, no array indexing | safe for any usize |
| host `selected` writes | only fan-card click (0..7), PRESETS combo (0..5), presence reset (0..6) | bounded |
| `sample[channel]` | `[Option<u16>; 8]`, channel 0..7 | safe |

Initial concern (release-mode wraparound panic from unguarded `command_id - CONST`)
did not materialize: every subtraction is inside a `.contains()` range guard.

## Finding: module VIEW-button divergence → contained OOB panic

**Where:** `hardware/commander/src/ui.rs` `show_editor` (≈1005) vs host `cooling.rs`
`show_editor` (≈992).

**What:** Host hides the Preview/VIEW button for pump/coolant channels:
`for &item in self.options.iter().chain([&self.view])`. Module hides only the option
buttons (`controls[8..16]`); `controls[VIEW_INDEX]` (30) stays visible for channels 6/7.

**Repro (needs Corsair hub + pump attached):**
1. Select Pump card (channel 6) → fan-click handler sets `preview=false` (via
   `matches!(u8::MAX, ...)`), options hidden, VIEW still visible.
2. Click VIEW → `command()` lines 609–610 toggle `preview` unconditionally (it is false for pump/coolant, so the click
flips it true).
3. Next paint → `paint_page` skips the `!preview` early-return → line 1306
   `plan.preview(channel=6)` → `plan.rs:35 presets[6]` on `[u8; 6]` → bounds panic.

**Impact before the full fix.** The backend caught the paint panic, but the
panic could poison the module's page lock and leave Cooling unable to render
until the DLL reloaded.

**Resolution.** The first change hid Preview for Pump and Coolant. Both the
Commander page and the native fallback now reject Preview for those channels
in their command handlers and draw live history even if the preview flag is
stale. Workspace coverage exercises a stale flag on both sensor channels.
The headless dashboard diagnostic also sends Preview directly to both channels
and checks that the controls and renderer stay on live history.

**Related observation (not a bug):** module `apply_presence` never re-picks `selected`
when the selected fan disappears (host does, cooling.rs 978–981). Harmless: hidden card,
stale chart data at worst.

## Verdict

The fan-only preview is guarded at both entry points. Pump and Coolant
continue to show live history.

## Current source cross-check

The Commander DLL still rejects Preview for Pump and Coolant. The regression
test named pump_and_coolant_paint_live_history_even_with_stale_preview_state
covers drawing with stale preview state, and check_commander_dashboard
exercises the host routing. Audit-era line numbers describe the original tree.
