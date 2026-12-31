# Razer Firefly V2

`firefly` / Mouse / Mousepad / [`redline-firefly`](../../../hardware/firefly/src/lib.rs) / `RedlineFirefly.dll` / role `mousepad`

## Scope

Firefly provides its own hardware identity, solid-color command and preview layers. Mousepad shares the Mouse navigation group but can be installed on its own.

## Preserve

Use lighting slot 3 and preserve the mouse in slot 2, the board and header counts. Never infer hardware presence from layout availability. Do not fall back to the mouse when the mat is missing.

## Next verification

Offline isolation is covered. Confirm physical static color, black, cancel, disconnect, startup and reconnect on the mat separately.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
