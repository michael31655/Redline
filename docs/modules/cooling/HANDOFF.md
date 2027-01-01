# Corsair Commander ST cooling

`cooling` / System / Cooling / [`redline-commander`](../../../hardware/commander/src/lib.rs) / `RedlineCommander.dll` / role `cooling_`

## Scope

Commander owns fan telemetry, the cooling editor, plan logic and control sessions. The host schedules startup and persists plans. Pump lighting shares the connection.

## Preserve

Keep control independent of editor lifetime. Do not target pump or coolant as fan channels. Preserve sensor-loss, stall and thermal guards, explicit Use firmware and safe shutdown. No automatic firmware programming.

## Next verification

Fixed percent and firmware handback have previous hardware evidence. The saved 35% plan passed Windows Restart. Cold power-on is still pending and comes first in the [test order](../../../TESTING.md#cool-01). Fixed RPM, custom curves and reconnect need live acceptance.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
