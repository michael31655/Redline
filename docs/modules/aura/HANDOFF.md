# ASUS Aura motherboard

`aura` / System / Mobo Lighting / [`redline-aura`](../../../hardware/aura/src/lib.rs) / `RedlineAura.dll` / role `aura____`

## Scope

Board topology, effect routing, status and boot experiments. Shared window controls, profile storage and dispatch stay in the host.

## Preserve

Keep the logo in profile slot 0 and headers in 4–6. Unknown occupancy is editable. Never write disabled zones or convert missing Gen 2 evidence to a disconnect. Save and apply is temporary on the controller.

## Next verification

Runtime independence was observed on the logo and ARGB 3 in older builds. The automatic Off release still showed rainbow during POST. Static boot is an untested opt-in experiment. Headers 1 and 2 still need physical checks.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
