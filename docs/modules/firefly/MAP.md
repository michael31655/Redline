# Razer Firefly V2 implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/firefly/src/model.rs](../../../hardware/firefly/src/model.rs) | identity and layers |
| [hardware/firefly/src/protocol.rs](../../../hardware/firefly/src/protocol.rs) | interface selection and color bytes |
| [hardware/firefly/src/wire.rs](../../../hardware/firefly/src/wire.rs) | bounded model metadata |
| [src/hardware/firefly.rs](../../../src/hardware/firefly.rs) | layout decoder and dispatch |
| [src/window/lighting_stage.rs](../../../src/window/lighting_stage.rs) | draft preview |
| [src/window/lighting_layout.rs](../../../src/window/lighting_layout.rs) | slot-specific editing |
| [src/window.rs](../../../src/window.rs) | pad-only navigation |

## Contract

Setup key `firefly` maps to role `mousepad`. With no Naga, Mouse opens page 108. `Mousepad lighting.redpreset` updates just this selection. Missing metadata disables editing even if an older DLL can issue device commands.

[Operation details](../../modular/CONTRACT.md#mousepad-editor) / [Replacement guide](../../modular/MODULE_GUIDE.md#mousepad-module) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Add a pad descriptor and solid-color encoder for the replacement. Keep pad-only routing and assert that the mouse cannot match the new interface. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
