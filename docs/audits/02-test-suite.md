# Audit 02 — Test Suite Run & Coverage Assessment

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: run executed, no code changed

## Command

```
cargo +stable-x86_64-pc-windows-gnu test --workspace --locked -- --skip read_connected
```

Environment note: this machine has **no Visual Studio / MSVC linker** (`link.exe` not
found), so the default MSVC toolchain cannot build here. The GNU toolchain works and
matches `build.cmd --windows-gnu` (rust self-contained
`x86_64-w64-mingw32-gcc.exe` + `C:\msys64\mingw64\bin` on PATH). Compile ~30 s, tests ~3 s.

## Results — 112 passed, 0 failed, 3 ignored, 3 filtered

| Crate | Passed | Failed | Ignored | Filtered (`read_connected_*`) |
|---|---|---|---|---|
| redline (root) | 70 | 0 | 3 | 2 |
| redline-aio | 2 | 0 | 0 | 0 |
| redline-aura | 3 | 0 | 0 | 1 |
| redline-commander | 35 | 0 | 0 | 0 |
| redline-firefly | **0** | 0 | 0 | 0 |
| redline-keyboard | 1 | 0 | 0 | 0 |
| redline-ram | 1 | 0 | 0 | 0 |

Ignored tests are deliberate native/hardware probes (speech install check, live spatial
readback, SMBIOS DIMM inventory) — correctly marked `#[ignore]`.

## Coverage observations

**Strong:** root crate covers settings/startup registry logic, cooling plan validation
(`cooling_preview_rejects_unordered_curves`, preset round-trips), macros (escaping,
ordering, repeat), profile backup/restore, game profiles, EQ DSP/parametric math, Naga
DPI, module↔host mirroring tests (`modules::tests::*` pin duplicated tables), and
layout/resize geometry. Commander module is the best-tested crate (35 tests incl.
malformed-input rejection and paint dispatch).

**Gaps:**
1. `redline-firefly` has **zero tests**; `redline-keyboard` and `redline-ram` have one
   each. Their protocol/packet builders are untested beyond happy-path checksums.
2. No test exercises **preview painting on pump/coolant channels (6/7)** — precisely the
   module divergence found in audit 01. A test like "preview paint with selected=6 does
   not panic" would have caught it.
3. Root-crate window code (`window.rs` ~2000 lines) is covered only via extracted helpers;
   the raw WndProc glue is untested (typical for Win32 code, noted for completeness).

## Verdict

Suite is healthy and fast; mirroring tests between host and module are a genuinely good
pattern. Main actionable gap: firefly/keyboard/ram test depth, and a regression test for
the audit-01 VIEW-button state.

## Update (2026-12-17)

Gap 1 partly closed by the D16 RAM port: `redline-ram` went from 1 test to 16
(15 passed / 1 ignored hardware probe). Full-suite re-run on the port branch:
**133 passed / 0 failed / 6 ignored** — redline 74/0/4, aio 2/0/0, aura 5/0/1,
commander 36/0/0, firefly 0/0/0, keyboard 1/0/0, ram 15/0/1. Firefly still has
zero tests; the audit-01 VIEW regression test remains open (coverage noted in
audit 01's resolution covers the command-handler side).

## Current source cross-check

The serial workspace run on the local single-process RAM candidate passed
137 and ignored six. Totals are Redline 77/4, AIO 2/0, Aura 5/1, Commander
36/0, Firefly 0/0, Keyboard 1/0, and RAM 16/1 (passed/ignored).
The module UI diagnostic also passed. Pump/Coolant Preview now has a focused
regression test and host UI coverage. Tests and command diagnostics do not
verify live lighting or installation. A parallel RAM test previously exposed
contention between registry-lock tests, so the reported totals are serial.
