# ASUS Aura motherboard implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/aura/src/editor.rs](../../../hardware/aura/src/editor.rs) | op 8 layout and op 9 status |
| [hardware/aura/src/protocol.rs](../../../hardware/aura/src/protocol.rs) | AuraTopology, channels, static_boot_packets and apply_aura |
| [src/hardware/aura/editor.rs](../../../src/hardware/aura/editor.rs) | decode_status and layout validation |
| [src/hardware/aura/boot.rs](../../../src/hardware/aura/boot.rs) | preview, consent, duplicate suppression and shutdown handoff |
| [src/window/lighting_layout.rs](../../../src/window/lighting_layout.rs) | slot-aware card geometry |

## Contract

On AULA3-AR32-0309 with two onboard LEDs and three headers, the logo uses effect 0 and direct 4. Header 3 uses effect 3 and direct 2. Normal-bank masks are 3 and 16. The handoff snapshot is outside presets. No automatic Off commit. Op 10 is temporary and op 11 commits. Both reach hardware.

[Operation details](../../modular/CONTRACT.md#motherboard-editor) / [Replacement guide](../../modular/MODULE_GUIDE.md#motherboard-module) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Add a simulated layout for the replacement board. Prove slot stability and independent effects. Disable unsupported firmware commands and leave runtime previews volatile. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
