# Hardware modules

Choose by installer key. Click a key for the minimal handoff, a DLL name for its source map, or Checks for tests. For a change spanning two devices read each affected handoff. Pump and Cooling share a transport. Mouse and Firefly share navigation only.

| Key | Device | Crate folder | DLL suffix | Evidence |
|---|---|---|---|---|
| [aura](aura/HANDOFF.md) | ASUS Aura motherboard | [aura](../../hardware/aura/src/lib.rs) | [Aura](aura/MAP.md) | [Checks](aura/TESTS.md) |
| [pump](pump/HANDOFF.md) | Corsair Elite Capellix XT AIO | [aio](../../hardware/aio/src/lib.rs) | [Aio](pump/MAP.md) | [Checks](pump/TESTS.md) |
| [ram](ram/HANDOFF.md) | Corsair Vengeance DDR5 RGB | [ram](../../hardware/ram/src/lib.rs) | [Ram](ram/MAP.md) | [Checks](ram/TESTS.md) |
| [cooling](cooling/HANDOFF.md) | Corsair Commander ST cooling | [commander](../../hardware/commander/src/lib.rs) | [Commander](cooling/MAP.md) | [Checks](cooling/TESTS.md) |
| [keyboard](keyboard/HANDOFF.md) | Corsair K70 RGB MK.2 | [keyboard](../../hardware/keyboard/src/lib.rs) | [Keyboard](keyboard/MAP.md) | [Checks](keyboard/TESTS.md) |
| [mouse](mouse/HANDOFF.md) | Razer Naga Trinity | [naga](../../hardware/naga/src/lib.rs) | [Naga](mouse/MAP.md) | [Checks](mouse/TESTS.md) |
| [firefly](firefly/HANDOFF.md) | Razer Firefly V2 | [firefly](../../hardware/firefly/src/lib.rs) | [Firefly](firefly/MAP.md) | [Checks](firefly/TESTS.md) |
| [headset](headset/HANDOFF.md) | Corsair Virtuoso SE | [headset](../../hardware/headset/src/lib.rs) | [Headset](headset/MAP.md) | [Checks](headset/TESTS.md) |

## Maintaining module context

- `HANDOFF.md` covers scope, constraints and remaining proof. Keep this first read below 2 KiB. Use exact package, DLL and eight-byte role from the code.
- `MAP.md` links to the owner of each behavior, shared dependencies, compatibility limits and a replacement prompt.
- `TESTS.md` identifies source-backed test functions and separates simulated results from live acceptance. The module's `hardware/<crate>/AGENTS.md` is a pointer for agents starting inside the crate.
- For a new device copy these three files into its catalog key directory. Update the source pointer, index, [contract](../modular/CONTRACT.md), [isolation checks](../../src/hardware/isolation.rs) and [release selection](../modular/START.md). Check paths and test names with `.\docs\check.ps1`. Preserve old preset semantics or document a migration. If a device is retired, retain its historical evidence.
- Host services including macros, game profiles, audio engine, settings and packaging use [shared task routing](../handoffs/00_MASTER_HANDOFF.md). The simulated driver and example module are not installable hardware choices.
