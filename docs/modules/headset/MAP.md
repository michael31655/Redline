# Corsair Virtuoso SE implementation

[Handoff](HANDOFF.md) / [Tests](TESTS.md) / [Installer key](../../../hardware/catalog.txt) / [Host loader](../../../src/hardware.rs)

| Source | Responsibility |
|---|---|
| [hardware/headset/src/device/session.rs](../../../hardware/headset/src/device/session.rs) | HID session |
| [hardware/headset/src/device/recovery.rs](../../../hardware/headset/src/device/recovery.rs) | interrupted handback |
| [hardware/headset/src/audio_identity.rs](../../../hardware/headset/src/audio_identity.rs) | endpoint identity |
| [src/window/headset/mic_plan.rs](../../../src/window/headset/mic_plan.rs) | saved intent and retry policy |
| [src/window/headset/mic_light.rs](../../../src/window/headset/mic_light.rs) | button ownership and recovery |
| [src/window/headset/audio/playback.rs](../../../src/window/headset/audio/playback.rs) | wireless-first render selection |
| [src/window/headset/eq.rs](../../../src/window/headset/eq.rs) | binding, import and publication |
| [src/eq_dsp.rs](../../../src/eq_dsp.rs) | signal path |
| [src/window/headset/earcups.rs](../../../src/window/headset/earcups.rs) | both logos |

## Contract

Identify capture and playback independently. Prefer the receiver and fall back to verified USB. Reject duplicates and generic matches. Keep four-field `headset-preferences.txt` compatible. Local `headset-logo-control.txt` is separate. Both logos share a static color and brightness. Preserve clean link transitions and conservative mute on uncertainty. [Protective mute tracking](../../../src/window/headset/mic_hold.rs) may clear only a mute Redline added and nobody changed.

[Operation details](../../modular/CONTRACT.md#13-headset) / [Replacement guide](../../modular/MODULE_GUIDE.md#mouse-and-headset) / [Shared safety](../../handoffs/08_MODULE_SAFETY.md)

For audio-only work see [regular and private acceptance](../../../ACCEPTANCE.md#private-audio-follow-up) and [session consent](../../handoffs/04_FEATURE_BEHAVIOR.md#headset-session-and-consent). Keep the private C++ package and regular Rust audio engine distinct.

## Example agent task

Add synthetic receiver and wired identity cases for the new model. Reject ambiguous audio targets. Leave pairing, endpoint registration and hardware testing untouched. Use isolated fixtures, update the affected handoff and report unresolved live checks. Leave installed builds, profiles and hardware untouched.
