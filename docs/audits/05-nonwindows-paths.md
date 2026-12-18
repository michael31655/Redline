# Audit 05 — Non-Windows `cfg(not(windows))` Code Paths

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: none — dormant scaffolding,
low maintenance cost, but unverified and undocumented.

## Inventory

The non-Windows shims are small and all in the root crate:

| Site | What it does |
|---|---|
| main.rs:17–20 | On non-Windows, `mod aura` = `#[path]`-included `hardware/aura/src/protocol.rs` (hidapi-based, cfg-agnostic) so `list` and `apply` keep compiling |
| main.rs:112–115 | `list`: topology via `aura::identify()` instead of `aura::open()` |
| main.rs:159–163 | `--startup`: applies saved profile instead of launching the (Windows-only) GUI |
| main.rs:226–229 | `startup()`: stub returning `Err("startup registration requires Windows")` |
| main.rs:259–262 | `apply`: 0x19af via `identify()`/`apply_aura()` instead of the DLL module |
| main.rs:288–290 | `apply_firefly`: skips the DLL dispatch, falls back to legacy |
| main.rs:406–408 | `apply_saved`: settings variant without the Windows lighting path |
| settings.rs:86–89 | `documents()` falls back to `$HOME/Documents` |

Everything Windows-only (GUI, module DLL loading, EQ, headset) is `#[cfg(windows)]`-gated;
`hardware/ram` and `hardware/commander` crates are `#![cfg(windows)]` whole-crate. hidapi is
built with `linux-native-basic-udev`, so a Linux build was at least contemplated.

## Assessment

- **Intent:** `docs/handoffs/07_MODULE_SPLIT_STRATEGY.md:46` calls it out explicitly: the
  aura inclusion is "a non-Windows compile inclusion, not runtime" — i.e. keep `cargo
  check`/`cargo test` green on non-Windows dev machines (WSL etc.), producing a CLI-only
  binary there.
- **State:** no CI, no docs promising Linux/macOS support, and nothing in this project has
  ever (verifiably) compiled those branches. They are plausible-but-untested: the branches
  can rot silently since no job exercises them.
- **Cost/risk:** tiny. ~40 lines of shims; zero runtime cost on Windows; zero security
  surface (the branches are hidapi/CLI logic already audited on the Windows side).

## Options (for a future decision, not applied)

1. **Keep as-is** (recommended): cheapest; useful if anyone ever builds on WSL/macOS.
2. **Make it real**: add a `cargo check --target x86_64-unknown-linux-gnu` CI job so the
   branches stay honest. Only worth it if non-Windows builds are actually wanted.
3. **Delete the shims** if non-Windows is definitively out of scope: removes ~40 lines but
   breaks anyone's WSL `cargo test`.

## Verdict

Dormant, low-risk scaffolding. No action needed; pick option 1 or 2 deliberately if the
question resurfaces.

## Current source cross-check

This is a Windows-only editor. cfg(not(windows)) retains some CLI and
hardware code paths, while the window, installation and device-support
paths differ or are unavailable. No current Linux or macOS build was
verified in this audit. Those paths remain in scope for normal review.
