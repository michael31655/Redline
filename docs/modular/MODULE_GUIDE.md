# Redline hardware module guide

## Replacing a device after the split

For Aura, Keyboard or Commander, change the module's `src/identity.rs` and
the matching transport guards together. Check the metadata against the
model's actual supported capabilities. Commander has separate pump and full
lists. Maintain existing saved key numbering. Keep model-specific IDs out
of the Windows host. Update the expected names and IDs in
`src/hardware/isolation.rs`, then run the [offline matrix](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks)
with newly built DLLs. Keep the [inventory format](CONTRACT.md#usb-model-inventory)
compatible. Update the installer catalog separately for visible name changes.

For a replacement controller, keep the shared plan format compatible or
provide a migration. Update the editor, simulation and control policy inside
Commander. Preserve page 173 and the bridge metadata, or version them
together. Keep the AIO model separate and test Pump alone, Cooling alone,
both selected, missing transport and unexpected controller keys.

Start with [current status](START.md), the [ABI contract](CONTRACT.md), and the
[official test checklist](../../PROJECT_HANDOFF.md). Work in the active
`astra` checkout. Read `git status --short --branch` before editing.
Preserve user changes and keep generated packages, profiles, and device captures out of Git.

When changing the module catalog, update the expected feature mapping in
`verify-astra.ps1`. Run it against the regular Astra MSI and portable ZIP.
Check an upgrade with that module added and removed in a test VM before release.

## Offline module template

Start with [hardware/template](../../hardware/template) for a new backend
with no known protocol. For a model change within an existing role, extend
that role's model and tests first. Avoid replacing a working transport just
to change an identity or an LED map.

The example is an independent Rust workspace with no dependencies. Its
eight-byte role is deliberately unrecognized. It only returns the synthetic
USB inventory for op 33. It never opens a device or ships with Redline.
Use the Windows Rust toolchain and linker described in the
[validation guide](../handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks).

```powershell
cargo test --offline --locked --manifest-path hardware/template/Cargo.toml --target-dir target/validation/astra/module-template
cargo build --offline --locked --release --manifest-path hardware/template/Cargo.toml --target-dir target/validation/astra/module-template
```

1. Copy the crate to a sibling under `hardware`. Rename the package, role,
   and example tests. Replace the fake identity only with verified data.
   Keep the example itself outside the shipping workspace.
2. Specify the model descriptor, supported operations, reply lengths,
   version negotiation and how older saved settings map to the new model.
   Keep metadata independent of discovery. Validate every input before
   touching a device. Add tests for short buffers, unknown commands,
   malformed descriptors and selection without any transport.
3. For a new role remove the copied `[workspace]` section, add the crate
   to the main workspace and review the lock file. Follow the contract
   and safety guide. A ninth simultaneous feature requires widening the
   eight-bit selection mask, updating count assertions, installer layout,
   hardware catalog, packaging, release checks and selection fixtures.
   For an existing role keep its established filename, marker and exports
   if compatible. Never reuse a role tag for incompatible requests.
4. Exercise the full matrix with the proposed DLL in isolated output.
   Confirm all unrelated roles and presets survive omission or a bad
   module. Require approval before any live test or deployment.

Example prompt for the next maintainer

> Add support for [model] in place of [old model]. Begin with the existing
> role contract and offline template. Identify which data and transport
> actually change. Preserve the other seven choices and existing profiles.
> Demonstrate safe rejection of wrong or missing modules and unsupported
> operations. Run the isolated matrix and package checks. Record limits
> and pending hardware tests in the handoffs. Do not open a real device,
> replace a daily build or change Windows settings.

## Mousepad module

1. For a replacement single-color mat keep the `firefly` feature, `mousepad`
   role, `RedlineFirefly.dll` filename and profile slot 3. Update the setup
   label in `hardware/catalog.txt` and its packaging checks. A second
   simultaneous mat or independent LED zones need a new profile contract.
2. Change `hardware/firefly/src/model.rs` for identity, labels, ownership
   hint and geometry. Use the [descriptor](CONTRACT.md#mousepad-editor).
   Keep the host free of model-specific IDs or drawing coordinates.
3. Implement the documented device protocol under `hardware/firefly/src`.
   Reject zero or multiple matching interfaces. Keep probes free of writes.
   Preserve `redline_firefly_v1` and the read-only `redline_backend_v1`
   metadata operation. Never open hardware to draw a preview.
4. Adapt the packet and interface fixtures. Run the [offline checks](../handoffs/05_TEST_AND_VALIDATION.md#mousepad-offline-checks)
   with the new EXE and DLLs. Verify a mousepad-only install, the inverse
   selection and different saved mouse and mousepad colors. Roll back the
   entire matching folder if needed. Live checks require separate approval.

## Replace a keyboard with a compatible layout

1. Keep the keyboard role tag and the existing 144-slot RGB wire format.
   Update hardware/keyboard/src/protocol.rs for verified identity, reports and
   firmware return. Never guess at a firmware command.
2. Change hardware/keyboard/src/layout.rs for name, positions, compact
   legends and slot mapping. See the [layout contract](CONTRACT.md#keyboard-editor-descriptor).
   Keep the same slot meanings for saved profiles. For incompatible models
   add profile ownership or migration before permitting a write.
3. Update the installer catalog and inventory captions. The host grid handles
   DPI, marquee selection, shortcuts, accessibility and color editing.
4. Update fixture expectations in src/hardware/keyboard.rs and the grid test.
   Run [offline validation](../handoffs/05_TEST_AND_VALIDATION.md#offline-validation)
   with all matching modules. Confirm physical mapping and firmware return
   separately after permission.

Example prompt for a compatible keyboard replacement

> Work on astra in isolated validation. Start from the K70 layout contract.
> Replace only the verified keyboard model and protocol. Keep old presets safe,
> prove omitted and swapped DLL behavior, compare compact and wide key grids,
> and document what still needs physical testing. Leave daily and beta intact.

## Worked example: replace the AIO RGB module

The current Capellix XT AIO is a separate optional `RedlineAio.dll`. The AIO
supplies LED coordinates, zones, and validation. The shared Pump Lighting page
renders those values and keeps the color picker, marquee selection, and saves
consistent across models. Commander still owns the only hardware session for
this physical cooler. Its pump tach and coolant inputs protect fan control and
remain available when the AIO editor is omitted.

| File | What to change |
|---|---|
| `hardware/aio/src/lib.rs` | Model ID, transport binding, LED address order, zones, and verified RGB rules |
| `src/hardware/aio.rs` | Generic descriptor and frame validation. Change only when the module contract needs a new capability |
| `src/window/led_pages.rs` | Shared layout, selection and presets. Add a generic UI capability only if the existing editor cannot express it |
| `src/hardware.rs` | Select the DLL and allow access to the required transport. Keep feature gates on every hardware path |
| `hardware/catalog.txt`, `package-installer.ps1`, `installer/redline.wxs` | Give the user a matching installer choice. Include a shared dependency once |
| `Cargo.toml`, `Cargo.lock`, `build.cmd`, `package-portable-test.ps1` | Wire up a new crate or DLL name and publish a matching executable and DLL |

1. Identify the exact model, transport/interface, real channel order, and
   supported settings from device evidence. Ask for the new model when it is
   unknown. Use a fixture for undecided topology. Keep runtime writes disabled
   until there is evidence for identity, layout, coexistence and recovery.
2. Choose a new stable ID for incompatible profiles. Two models with the same
   LED count can have different address order. Keep `accepts_legacy` exclusive
   to the model that produced the legacy settings. Always retain the old files.
3. For a compatible Commander-connected AIO, reuse the Commander binding.
   Its shared lock and all firmware transitions stay with Commander. For a
   standalone USB AIO, add a new versioned transport capability and route it
   to that module. The current host recognizes binding 1 only and rejects
   unknown bindings. Verify independent omission before moving the host path.
4. Change the generic host only for capability gaps. Preserve IDs, saved
   formats and error feedback. Use bounded ABI fields and reject malformed
   input before opening hardware.
5. Test an old untagged file, a new tagged file, a same-count wrong-model file,
   each layout and its hit targets, missing DLL, and all four installer
   combinations. Check the exported payload as well as the feature XML.
6. Update START, PROGRESS, and the ABI contract. Put measured results and
   untested cases in different sentences. Push the verified commit to the
   agreed branch using a normal push and compare the remote SHA.

## Controller and page maintenance

The [module lifecycle](../handoffs/07_MODULE_SPLIT_STRATEGY.md#replacement-rules)
and [hardware exports](../handoffs/08_MODULE_SAFETY.md) cover UI handle
lifetimes, reentrant drawing and buffer ownership.

For Commander, preserve the following behavior across replacements.

- `attachments.rs` reports counts without guessing models. A firmware
  table that can be read says nothing about whether it runs or persists.
  Inspect each selector independently. Bound waits for a passive reader
  and never force a mode change after ownership has changed.
- `session.rs` and `cooling/sensors.rs` share one controller session.
  Signal stop, then join through op 5 before unloading. Keep the session
  slot locked until the worker releases the device. On older modules use
  the verified blocking stop. Keep cleanup on unwind. Failure to update
  pump LEDs alone must not terminate cooling. Pump RGB uses the existing
  transport without selecting a new pump speed. Channel zero is excluded
  from fan writes.
- `cooling/startup.rs` skips discovery when no saved plan exists. Recheck
  the plan after enumeration and publish control readings only after a
  successful write. Never loop automatic takeover after a sensor fault.
  A readable entry can seed startup from a partially damaged file.
  A save must preserve other controllers and refuse a partial rewrite.
- The live session's cached topology and RPM take priority over earlier
  passive samples. Forward each reading once and preserve presence on
  read failure. Page navigation pauses chart refresh. It must not end
  an active fan plan. Keep history for 60 seconds. Pump and coolant are
  display-only. Never use their indices to address the six fan presets.
- `plan.rs` stores six preset IDs, three temperature/duty pairs and an
  optional fixed duty/RPM pair as 12 or 14 little-endian u16 values.
  Seed the editor once and parse its current fields on export. In `demands`,
  reject missing/out-of-range coolant, pump below 300 RPM or no fan data.
  The normal minimum is 30%. Only Zero RPM at or below 30 °C may go lower.
  The thermal floor rises from 40 °C to 100% at 45 °C, including fixed
  modes. Treat these as current implementation limits for this model.

## Motherboard module

The existing `aura` installer choice includes `RedlineAura.dll`. The DLL owns
USB identity, topology, runtime RGB packets, one-time dark-boot configuration,
editor zones, device wording and per-zone status interpretation.
The host wrapper serializes requests. Mobo Lighting uses the host's controls,
shared picker, and profile storage.

| File | What it owns |
|---|---|
| `hardware/aura/src/lib.rs`, `hardware/aura/src/protocol.rs` | ABI dispatch, supported identities, logo and header addressing, firmware transaction |
| `src/hardware/aura.rs` | Typed host calls and report serialization |
| `hardware/aura/src/identity.rs` | USB product identity shared with the read-only CLI inventory |
| `hardware/aura/src/editor.rs` | Stable zone slots, captions, header order and presence decisions |
| `src/hardware/aura/editor.rs` | Bounded host decoder for [ops 8 and 9](CONTRACT.md#motherboard-editor) |
| `src/window/lighting_layout.rs`, `src/window.rs` | Common cards, draft scope, discovery worker and page save |
| `src/modules.rs`, `src/hardware.rs`, `hardware/catalog.txt` | Tab routing, module gating, installer entry |
| `package-installer.ps1`, `installer/redline.wxs`, `package-portable-test.ps1` | Setup feature and portable payload |

For a replacement, update the identity and exact HID interface filters first.
Declare supported zones in `ZONES`. Leave absent slots unused. A fourth header
or another logo needs a versioned profile and editor contract. Never borrow a
mouse, keyboard or mousepad slot. Implement status from documented evidence.
Keep op 8 independent of discovery and use synthetic topology in tests.
Preserve existing profiles and keep effect-selection and direct-RGB IDs
separate. Confirm the logo and each ARGB
header can change independently. Use **Connected** only for a positive topology
report. Verify live preview, save, sign-in replay, and the omitted-module path.
Serialize setup and replay under the same report lock so the most recent
preview wins. The tested Off preset uses the normal bank. Runtime direct
RGB stays volatile. The legacy effect format uses a 16-bit onboard LED
mask and a low-power flag for shutdown. The two-onboard-LED layout places
one static color slot per header after those LEDs. Keep the OpenRGB Aura
USB protocol reference separate from physical evidence on this board.

For firmware `AULA3-AR32-0309` with three headers and two onboard LEDs, the
verified logo path uses effect channel 0 and direct channel 4. Header 3 uses
effect channel 3 and direct channel 2. Keep this controller-specific mapping
separate from the older AR32 order. Normal-bank Off kept the logo and header 3
dark during shutdown and boot in the isolated test. The automatic build stayed dark when off, but rainbow returned before Windows. The sign-in path restored
both. With Aura On in BIOS, Redline configures this policy automatically for
the supported firmware and layout. The checked controller identity is recorded
in `.aura-dark-boot-v1` after the lighting-settings commit. Its record lives
outside profile export and restore. The app reapplies the running colors after
first-time setup. Subsequent previews, saves, and launches use volatile RGB
commands. A controller memory reset can require clearing the setup record so
Redline configures the policy again. [Validation log](PROGRESS.md#validation-log)

## RAM module

Build `hardware/ram` as `RedlineRam.dll`. Keep role `ram_ui03` and the
[editor protocol](CONTRACT.md#ram-lighting-module-astra-revision-to-d16)
together. The DLL owns slot parsing, the LED grid, hit testing and preview.
The host validates metadata and caches four slot bytes across DLL unloading.
The host bridge owns the shared picker and the local preset. Only the [administrator path](../audits/19-admin-ram-startup.md) may submit the fixed slot frame. Keep the standard editor and all offline fixtures driver-free.

**RAM replacement prompt.** "Implement the new kit in `hardware/ram` using
synthetic SMBIOS tables. Preserve all four editable slots and the six RGB
triples per slot. If the layout changes, design an explicit profile migration
and version the contract first. Run the RAM-only, omitted, missing and
wrong-role fixtures. Confirm delayed labels preserve edits, Ctrl-drag works
at all scales, cancellation restores the draft and the DLL unloads on close.
Keep physical commands disabled without a separately approved transport."

## Verification commands

Start from the [isolated validation recipe](../handoffs/05_TEST_AND_VALIDATION.md#offline-validation).
Use an empty validation root outside the daily release and beta. Confirm
`LOCALAPPDATA` targets fixtures with `Redline/.local-storage`. Keep ignored
hardware tests off. From the isolated checkout and configured GNU environment run

```powershell
git diff --check
cargo +stable-x86_64-pc-windows-gnu build --workspace --release --locked --offline
cargo +stable-x86_64-pc-windows-gnu test --workspace --locked --offline -- --test-threads=1
```

Stage every fresh DLL in `target/validation/astra/split/modules` using
the expected `Redline<Role>.dll` name. Set `REDLINE_TEST_SPLIT` to `1`.
Run only the isolated matrix out of the ignored tests.

```powershell
cargo +stable-x86_64-pc-windows-gnu test --offline --locked -p redline --bin redline -- --ignored --exact hardware::isolation::astra_selection
```

## Replacement acceptance

1. Identify which capabilities, operation numbers, files and persistent
   device settings differ. Keep existing presets readable or provide a
   tested migration. Reject unrecognized model keys before physical operations.
2. Exercise included, omitted, missing and mismatched modules. Test discovery
   arriving after page teardown. Simulate a failed save and a reconnect.
   Exercise the other roles unchanged, including Pump without Cooling and
   Cooling without Pump.
3. Use a disposable staging tree for packaging. The `-Astra` scripts read
   `target/astra/release` relative to the script location. Do not package
   from the daily folder while validating new source. Keep the matching host,
   eight DLLs, `.no-startup-sync` marker, assets, catalog and installer inputs.
4. Run the [read-only checks](../handoffs/05_TEST_AND_VALIDATION.md#offline-installer-verification).
   A replacement within an existing role keeps the installer ID. Changing
   the number of roles requires updating the catalog, checkbox layout,
   package count guard, MSI mappings, portable file list and verification
   matrix together. Invalid or duplicate entries must fail before export.
5. Record the revision, dependency changes, package hashes and outstanding
   tests. Defer installation, real device access, startup tests, daily
   promotion and firmware acceptance until explicitly approved.

## Example module tasks

**Replace an AIO**

> Replace the existing AIO RGB module with [exact model]. Use this guide and
> the active handoff. Identify which protocol and layout facts are verified.
> Preserve Commander fan behavior and older presets. Implement only the verified
> capabilities, run the workspace and package checks, and record live tests still pending.

**Extend Commander attachments**

> Add [fan, sensor or RGB attachment] behind the existing Commander transport.
> Locate the actual channel identity and current ownership checks. Keep one
> hardware session. Preserve pump and coolant safety data, and refuse a frame
> if it would overwrite unverified ports. Add fixture tests for absent, unknown
> and connected channels before proposing live writes.

**Review or replace the motherboard module**

> Use the latest Mobo Lighting feedback and this guide. Trace host and DLL
> ownership. Start with identity.rs, editor.rs and protocol.rs under hardware/aura/src.
> Check ops 8 and 9 against CONTRACT.md. Test a missing logo and reordered
> headers offline, preserve saved slot IDs and keep firmware settings
> separate. Check isolation with the Aura feature omitted. Record the
> remaining physical tests explicitly.

**Review before a milestone**

> Review this compact diff and test output. Trace module omissions, start and
> stop, profile readback and cleanup. Report claims with file and symbol
> evidence. Separate verified behavior from questions and do not mark live
> hardware checks complete based on mocks.

Verify findings against the code and tests. Keep credentials, serials, raw
device paths and profiles out of Git and review material. Leave vendor apps
and their startup settings alone. Obtain explicit approval before testing
firmware takeover or RGB writes on live hardware.

## Mouse and headset

Use [the v1 contract](CONTRACT.md#12-naga) for the hardware boundary and
[offline validation](../handoffs/05_TEST_AND_VALIDATION.md#offline-validation)
for the 17 selection fixtures. The host supplies common UI and storage. The
[mouse checkpoint](PROGRESS.md#astra-mouse-checkpoint) covers a single
selectable model using the current slot and packet sizes. Keep the mouse
and mousepad independent. A new device with different capabilities may
need new host controls and a configuration migration.

- **Mouse replacement prompt.** “Inspect hardware/naga/src/protocol.rs and
  wire.rs. Implement model.rs for limits, defaults, allowed controls,
  stage packing and recovery validation. Provide offline operations 14
  through 21. Match the model to raw input op 11. Implement button_map.rs
  and art.rs for ops 12 and 13. Keep picker IDs and map IDs consistent.
  Check narrow and wide layouts and compare the actual DLL output to
  reviewed reference frames. Add a separate module for the new device. Limit discovery to its
  exact interface. Expose its raw input identity. Keep its serial-bound
  recovery files separate from Naga backups. Test every changed report with
  fixtures, reject unsupported slots before writes, and exercise a failed
  write and restore without touching physical devices.”
- **Headset replacement prompt.** “Read the [offline headset operations](CONTRACT.md#offline-headset-operations).
  Update `identity.rs`, `metadata.rs` and `audio_identity.rs` in the headset
  crate for verified IDs, limits, competing apps and Windows audio labels.
  Provide zero presets if exact-model measurements are unavailable. Test
  conflicting interfaces and compare every preset against its source in
  `src/hardware/headset.rs` and the standalone DLL fixture. Implement HID
  and recovery in `device.rs` and `device/session.rs`. Keep Windows handles,
  consent and EQ processing outside the module. Preserve firmware mute by
  default. Never import pairing credentials or live session state. Simulate
  lost acknowledgements, interrupted takeover and failed handback. A new
  connection type or a different session protocol needs a contract review.”
- Update workspace, catalog, loader, build, installer, portable ZIP, verifier
  and isolation fixtures together. Keep prior device support until explicit
  replacement is requested. Separately verify live behavior after approval.

## Packaging a replacement

Use `key|display name|Backend` in `hardware/catalog.txt`. For example `pump|Corsair Elite Capellix XT AIO|Aio` keeps the pump key and maps `redline_aio.dll` to `Hardware/RedlineAio.dll`. Preserve key, role and backend stem for compatible replacements. Only the middle field needs to change for a new display name. Run `hardware/read-catalog.ps1` to inspect the resolved list.

For a new independent feature, append its catalog entry and `Device` variant in the same order. Extend `Device::ALL`, `id`, `binary`, the Cargo workspace, routing, DLL role validation, `build.cmd` and the matching component in `installer/redline.wxs`. Astra staging, portable ZIP and default MSI component references read the catalog. Declare any extra transport or audio dependencies explicitly in setup. Review the eight-row layout guard, private audio and RAM positions before increasing the count. Keep `verify-astra.ps1` independent, including its seven-DLL archive exception.

Run `catalog_matches_runtime_crates_and_packaging`, then the offline matrix and installer checks. The internal host mask has 16 bits. Exhaustive selection tests double with each added role. For the current eight expect 256 combinations plus 41 failure and targeted cases. Never assume a passing package proves hardware behavior.
