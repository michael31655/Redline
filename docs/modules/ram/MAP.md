# Corsair Vengeance DDR5 RGB implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/ram/src/ui.rs](../../../hardware/ram/src/ui.rs) | card geometry, inventory, marquee selection |
| [hardware/ram/src/protocol.rs](../../../hardware/ram/src/protocol.rs) | preflight and write sequencing |
| [hardware/ram/src/wire.rs](../../../hardware/ram/src/wire.rs) | command definitions |
| [src/hardware/ram.rs](../../../src/hardware/ram.rs) | role, metadata and inventory validation |
| [src/window/ram_bridge.rs](../../../src/window/ram_bridge.rs) | editor callbacks and frame validation |
| [src/window/ram_bridge/live.rs](../../../src/window/ram_bridge/live.rs) | preview coalescing, cancel and replay |
| [src/admin/setup.rs](../../../src/admin/setup.rs) | installed opt-in |

## Contract

Preserve `ram-leds.txt` and the 76-byte frame with 24 selection bits and 24 RGB triples. Four slots of six stay editable. Ctrl-drag unions the selection at mouse-down with the current rectangle. Never retry an uncertain write. Keep address and bus scope bounded to the approved adapter.

[Operation details](../../modular/CONTRACT.md#ram-lighting-module-astra-revision-to-d16) / [Replacement guide](../../modular/MODULE_GUIDE.md#ram-module) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Add fixtures for a new DIMM layout. Keep portable editing and signed transport separate. Reject unverified bus arrangements and version the frame if capacity changes. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
