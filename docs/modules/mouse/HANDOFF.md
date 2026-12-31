# Razer Naga Trinity

`mouse` / Mouse / DPI, Hot Keys, Lighting / [`redline-naga`](../../../hardware/naga/src/lib.rs) / `RedlineNaga.dll` / role `mouse___`

## Scope

Naga owns model limits, button maps, artwork, packet planning and hardware sessions. The host owns native editing, hotkey dispatch, persistence and recovery coordination.

## Preserve

Keep the physical mouse identity, backup, write, readback and rollback in one verified session. DPI readback must not overwrite drafts. Preserve Firefly slot 3 when changing mouse slot 2.

## Next verification

Offline editing checks pass. Intermittent desktop typing remains a live regression check. Verify actual switches, remaps, startup and rollback separately.

[Source map and replacement task](MAP.md) / [Offline regression names and live limits](TESTS.md). Default to fixtures. Update this file when the boundary, decision or next check changes.
