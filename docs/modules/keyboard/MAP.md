# Corsair K70 RGB MK.2 implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/keyboard/src/layout.rs](../../../hardware/keyboard/src/layout.rs) | physical slots, full and compact labels |
| [hardware/keyboard/src/protocol.rs](../../../hardware/keyboard/src/protocol.rs) | frame encoding and firmware playback |
| [src/hardware/keyboard.rs](../../../src/hardware/keyboard.rs) | descriptor decode and command bridge |
| [hardware/keyboard.rs](../../../hardware/keyboard.rs) | host profile logic |
| [src/window/panels.rs](../../../src/window/panels.rs) | grid, hit testing and toolbar |

## Contract

Backend op 32 returns up to 4096 bytes for a 1128 by 273 canvas. Reject overlapping, duplicate, missing or invalid records. Keep `keyboard-0.txt` through `keyboard-3.txt` and `keyboard-mode.txt`. The legacy export takes a 144-key RGB frame. A larger layout needs a migration.

[Operation details](../../modular/CONTRACT.md#keyboard-editor-descriptor) / [Replacement guide](../../modular/MODULE_GUIDE.md#replace-a-keyboard-with-a-compatible-layout) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Replace the key layout and protocol for the new board. Test slot uniqueness and old profiles. Stop before reusing a differently mapped onboard slot. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
