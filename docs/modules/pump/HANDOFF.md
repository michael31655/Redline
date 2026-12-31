# Corsair Elite Capellix XT AIO

`pump` / System / Pump Lighting / [`redline-aio`](../../../hardware/aio/src/lib.rs) / `RedlineAio.dll` / role `pump____`

## Scope

The AIO module describes the pump face, LED addresses and accepted frames. Commander owns the physical connection. A pump replacement need not change the fan algorithm.

## Preserve

Check the pump role before requesting Commander. Pump-only needs both DLLs. Cooling-only must work without AIO. Never open a second controller session or overwrite fan LEDs.

## Next verification

Per-LED control exists. Owner deferred fine physical mapping. Verify startup replay and simultaneous fan control separately. A Windows preview cannot establish firmware persistence.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
