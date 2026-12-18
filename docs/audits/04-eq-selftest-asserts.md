# Audit 04 — eq.rs Install Self-Test: asserts/unwrap vs. error path

> The observations below record the audit at its stated date. See the
> current source cross-check at the end for later findings and verification limits.

Date: 2026-12-16 · Status: investigated, no code changed · Severity: none — concern did not
materialize; runtime path is already clean.

## Question

Does the EQ install flow use `assert!`/`unwrap` in a way that could panic in front of an end
user instead of showing the normal MessageBox error?

## Findings

1. **All asserts/unwrap live in `#[cfg(test)] mod tests`** (eq.rs lines 817–1027), including
   the LoadLibraryW COM self-test (`windows_loads_the_bundled_com_factory_without_installation`,
   lines 855–1027). Test-code panics are correct test behavior — they never ship in the
   release binary (`cfg(test)` strips the whole module).
2. **Runtime install path is fully `Result`-based**: `install_headset_eq()` (headset.rs:68) →
   `eq::install_dialog` (eq.rs:658) → `install()`. `install_dialog` formats `Ok`/`Err` into a
   `MessageBoxW` (info vs. error icon) and returns the outcome. Every registry call goes
   through `check(code) -> Result`. No panics reachable at runtime.
3. **`env!("REDLINE_EQ_DLL")` "baked path" concern**: build.rs (line 78) emits the DLL path
   into OUT_DIR *on the machine compiling*, and the env is re-emitted each build — it is not
   a stale original-build-machine path. It is only used by the test; the runtime DLL is
   embedded via `include_bytes!` (eq.rs:38), so installed binaries depend on no filesystem
   path. Worst case: someone copies test binaries to another machine without rebuilding —
   not a supported workflow.

## Verdict

No papercut. The test module's assert-heavy style is appropriate, and the user-facing install
already has a proper MessageBox error path. No action recommended.

## Current source cross-check

The native APO runtime install path returns errors through Result in the
reviewed branches. The embedded binary also has a compile-time include_bytes
using the build-provided environment path. The test opens that generated
path separately. This inspection is limited to the installer/self-test path,
with no claim about every audio callback or missing artifact at runtime.
