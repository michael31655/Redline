# Razer Naga Trinity implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/naga/src/model.rs](../../../hardware/naga/src/model.rs) | model limits |
| [hardware/naga/src/button_map.rs](../../../hardware/naga/src/button_map.rs) | physical targets |
| [hardware/naga/src/art.rs](../../../hardware/naga/src/art.rs) | mouse art |
| [hardware/naga/src/protocol.rs](../../../hardware/naga/src/protocol.rs) | HID and readback |
| [hardware/naga.rs](../../../hardware/naga.rs) | onboard transactions, model bridge and files |
| [src/window/panels/naga.rs](../../../src/window/panels/naga.rs) | native DPI and button editing |
| [src/window/panels/naga/dpi_save.rs](../../../src/window/panels/naga/dpi_save.rs) | queued changes and save outcomes |
| [src/window/dpi_toast.rs](../../../src/window/dpi_toast.rs) | notifications |

## Contract

Keep `naga-dpi.txt`, `naga-profiles.txt` and `naga-buttons.txt`. One to five DPI stages share both axes. Hide unused rows without losing stored values. Typing and slider use one scale. Shift-drag adjusts one DPI per pixel. Match a unique enabled stage. Do not replay a replacement alongside the original action.

[Operation details](../../modular/CONTRACT.md#12-naga) / [Replacement guide](../../modular/MODULE_GUIDE.md#mouse-and-headset) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Replace Naga descriptors and artwork while preserving DPI drafts, button maps and rollback checks. Prove Firefly-only navigation still works. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
