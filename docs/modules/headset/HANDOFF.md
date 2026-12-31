# Corsair Virtuoso SE

`headset` / Headset / Device, Lighting, Audio and EQ / [`redline-headset`](../../../hardware/headset/src/lib.rs) / `RedlineHeadset.dll` / role `headset_`

## Scope

Virtuoso SE owns HID, link classification, model data, presets and mic/LED sessions. The host owns Windows audio, local consent, playback EQ, boost, tray UI and recovery coordination.

## Preserve

Firmware mute is the default. With local software control enabled, the physical button must still toggle mute. Keep red when muted. Never grant control via imported settings. No pairing writes. Never guess an audio endpoint.

## Next verification

Wireless EQ plus physical mute is first when the owner is ready outside a call. Earlier wireless and USB mute successes apply only to their tested builds. Shared static logos, native audio and reconnect need separate acceptance.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
