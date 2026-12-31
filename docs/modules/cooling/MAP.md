# Corsair Commander ST cooling implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/commander/src/ui.rs](../../../hardware/commander/src/ui.rs) | page controls and rendering |
| [hardware/commander/src/plan.rs](../../../hardware/commander/src/plan.rs) | plan encoding and presets |
| [hardware/commander/src/session.rs](../../../hardware/commander/src/session.rs) | active control, guards and pump requests |
| [hardware/commander/src/wire.rs](../../../hardware/commander/src/wire.rs) | device protocol |
| [src/window/commander_bridge.rs](../../../src/window/commander_bridge.rs) | page lifetime and editor calls |
| [src/window/cooling/startup.rs](../../../src/window/cooling/startup.rs) | retry and cancellation policy |
| [src/window/cooling.rs](../../../src/window/cooling.rs) | plan file and session coordination |

## Contract

Preserve `cooling-plans.txt` with 14 values and the 12-value compatibility path. A key contains a model and enumeration suffix, not a serial. Ambiguous devices or malformed plans must block auto-apply. The host owns timers. Keep the controller worker alive until handback completes.

[Operation details](../../modular/CONTRACT.md#10-commander-implemented--phase-2-backend--ui-ops) / [Replacement guide](../../modular/MODULE_GUIDE.md#controller-and-page-maintenance) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Adapt controller discovery using fake readings. Prove no plan runs on the wrong controller and that the AIO transport remains usable without the Cooling page. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
