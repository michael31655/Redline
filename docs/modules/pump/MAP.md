# Corsair Elite Capellix XT AIO implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/aio/src/lib.rs](../../../hardware/aio/src/lib.rs) | manifest, position and verify_frame |
| [src/hardware/aio.rs](../../../src/hardware/aio.rs) | decode_manifest, verify_frame |
| [src/window/led_pages.rs](../../../src/window/led_pages.rs) | pump UI, selection, tagged presets and preview |
| [hardware/commander/src/session.rs](../../../hardware/commander/src/session.rs) | set_pump_frame during fan control |
| [hardware/commander/src/attachments.rs](../../../hardware/commander/src/attachments.rs) | connected RGB inventory |

## Contract

Binding 1 uses Commander. Model `capellix-xt` accepts firmware major 2 and 29 or 24 addresses. Positions and zones come from the descriptor. Address count is not a count of visible lights. Reject any other active RGB port or mismatched frame. Preserve model tags in `pump-leds.txt`.

[Operation details](../../modular/CONTRACT.md#aio-rgb-descriptor-v1) / [Replacement guide](../../modular/MODULE_GUIDE.md#worked-example-replace-the-aio-rgb-module) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

## Example agent task

Replace only the pump model. Supply descriptor fixtures, reject cross-model presets, and prove pump-only and cooling-only installation behavior. Escalate if the transport changes. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
