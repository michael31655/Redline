# Redline project status

**8 of 8 hardware modules are separate.** The latest Astra development build has passed offline checks. The biggest remaining step is verifying the modules together on Windows. Wireless EQ and the physical mute button come first when the owner is ready.

This copy, `E:\Local AI Projects\Redline Opus`, is maintained by Claude Opus. It is the same Redline app, not a separate product.

The initial estimate of 85–90% covered development only. Track release readiness by the checks below.

✅ Implemented or passed at the level stated · 🟡 Needs verification or more work · 🔴 Outstanding · ⏸️ Deferred

## 1. Hardware modules

| Module | Separate | Remaining checks |
|---|---|---|
| Motherboard | ✅ | ARGB headers 1 and 2, [static boot trial](docs/handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial) pending |
| Commander | ✅ | Cold boot, reconnect, fan modes and safe return to firmware |
| AIO pump | ✅ | Individual LED mapping and startup replay over the Commander connection |
| RAM | ✅ | Driver setup, live color changes and saved colors on all four DIMMs |
| Keyboard | ✅ | Physical key mapping and onboard memory support |
| Mouse | ✅ | DPI editing, remapping, lighting and profile recovery |
| Mousepad | ✅ | Lighting, reconnect and startup on hardware. Synthetic replay passed |
| Headset | ✅ | Reconnect bursts tested offline. Live EQ, boost, switching, tray recovery and receiver pairing pending |

All eight passed offline isolation checks. A [standalone template](docs/modular/MODULE_GUIDE.md#offline-module-template) is available for future hardware. Redline still provides shared controls, storage and Windows integration for the modules. See [replacement limits by device](docs/modular/PROGRESS.md#replacement-status).

## 2. Core functionality

Keep lighting static across all devices. Both headset logos share one color
and brightness setting. Existing per-key and per-LED controls stay in scope.

| Feature | Status |
|---|---|
| Individual device lighting profiles | ✅ Implemented |
| Live color wheel previews | 🟡 RAM hardware verification outstanding |
| Automatic profile creation | ✅ [18 preset categories including the separate logo choice](docs/audits/12-preset-creation.md#partial-repairs) |
| Interrupted multi-file save or restore | Passed offline recovery, corruption and conflict checks. Real power loss untested |
| Rotating preset history and local diagnostics | Three previous valid presets per changed category except the local logo permission. Settings > Export report shows module and preset health. |
| Individual preset import and export | ✅ Implemented |
| Automatic game detection | ✅ Implemented |
| Macro creation and playback | ✅ Focus and cancellation checks passed offline |
| Mouse button remapping | 🟡 Final hardware verification |
| DPI switching and notifications | ✅ Previously worked on hardware |
| Headset resizing | 32 hidden tab and size checks passed. Desktop scaling review pending |
| Exact DPI text entry | 🟡 Focus and slider tests passed offline. Retest desktop typing and saving |
| Fan control and live monitoring | ✅ Fixed percentage and firmware return tested on hardware |
| Automatic 35% cooling profile | ✅ Windows Restart passed. Cold power-on still pending and now first in the test order |
| Headset battery tray indicator | ✅ Implemented |
| Hide active microphone LED | ✅ Wireless approved on daily build. [USB button and LED](docs/handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led) passed in an isolated live test |
| Physical microphone mute button | ✅ Wireless on daily build and USB in isolated test. Verify speech and silence after EQ installation |
| Wireless headset EQ | 🟡 Audio engine installation and listening test pending |
| AutoEQ presets | ✅ Implemented |
| Microphone boost | 🟡 Real recording and mute checks pending |
| Headset receiver pairing | 🔴 Identity checks exist. Pairing and recovery remain incomplete |
| Headset earcup RGB lighting | 🟡 Shared static preview and separate software control in source. Verify both logos on USB and wireless |
| Windows Sonic | 🟡 Compatibility check pending |

## 3. Installer and startup

| Feature | Status |
|---|---|
| Select individual hardware modules | ✅ Catalog-driven setup, eight selections verified offline |
| Automatically install missing PawnIO | ✅ Offline checks passed for opt-in on supported AMD systems |
| Preserve existing PawnIO installations | ✅ Simulated detection passed. Partial installations block enrollment |
| Enable RAM startup checkbox | ✅ Off by default in full Setup |
| Automatic administrator startup | ✅ Simulated task checks passed |
| Automatic transfer of existing settings | ✅ Current settings and saved presets tested separately offline |
| One Windows approval during installation | 🟡 Count actual prompts during a clean install |
| Single resident Redline process | 🟡 Confirm after sign-in with RAM enabled |
| Automatic audio engine installation | 🟡 Verify on Windows |
| Upgrade, repair and uninstall | 🟡 Acceptance tests pending |

See [installer behavior and RAM test plan](docs/audits/19-admin-ram-startup.md). Standard and portable sessions remain local RAM editors. The dedicated RGB driver is an offline simulation.

## 4. Quality and optimization

| Area | Status |
|---|---|
| Security review and hardening | ✅ Offline pass complete |
| Performance optimization | ✅ Offline pass complete |
| UI consistency improvements | ✅ Offline pass complete |
| Profile validation and rollback | ✅ Recovery checks passed. Load and transfer errors name damaged presets. Headset saves protect unreadable preferences |
| Hardware communication safeguards | ✅ Implemented. Validate device behavior separately |
| Crash recovery | 🟡 Further live testing |
| Responsive resizing | 🟡 51 layout scales checked. Desktop inspection pending |
| Background RAM and CPU measurements | 🔴 Outstanding |
| Documentation and handoffs | ✅ Linked to this checklist |

## 5. Automated testing

| Last recorded check | Result |
|---|---|
| Rust workspace | ✅ 403 passed, 12 ignored in normal run, two passed separately |
| Hardware module isolation | ✅ 297 cases passed, including all 256 module combinations |
| Simulated installer choices and registrations | ✅ 96 combinations now run automatically for each full package |
| Installer variants | ✅ Full 23/23 and both fallback 19/19 MSI source checks passed, including audio |
| Negative packaging checks | ✅ Rejected wrong driver arguments, installer files, audio metadata and module markers |
| Standalone module example | ✅ 2 tests passed, outside the release workspace |
| Strict code linting | ✅ Passed |

On 2027-01-01 `verify-offline.ps1` passed in this copy at `bba8735` with 394 tests and at `acc2b19` with 397 at `8098a82` with 400 and at `36c1d61` with 403, as nine regression tests were added. Each run ignored 12, passed two separately and covered 297 isolation cases. Linting was attempted at `acc2b19` but could not run because Clippy is not installed for the GNU toolchain. Linting, installer, packaging and standalone example results above date from `4b08c62`.

The startup simulation also checks interrupted switches, repeat cleanup and conflicting entries. See [offline hardening](docs/audits/16-offline-hardening.md) and [latest installer evidence](docs/audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial). Hardware acceptance is tracked separately.

## Offline readiness

- **1. Headset compatibility** New saves retain four readable fields and a separate local logo permission with its own reviewed preset. Legacy restore preserves newer slots. 25 profile and 50 headset checks passed.

- **2. Stress testing** 10,000 headset reconnect cycles, 10,000 simulated game and manual DPI changes and 2,048 interrupted in-memory batches passed. These exercise logic without USB or live input.

- **3. Native audio engine** Six DSP checks and the stream recreation test passed. Playback keeps the newest edit during a fade and gently limits peaks above 98% of digital full scale. Wireless listening and mute remain pending.

- **4. Automatic backup rotation** Before replacing a changed preset the previous validated copy is retained in Backups. Three slots per category. Explicit Import Preset review. Local logo grant excluded. 27 profile tests and strict lint passed.

- **5. Page responsiveness** Headset tab changes skip unchanged controls and avoid per-widget visibility reads. Three hidden debug runs of 21 transitions each across three sizes passed, median per run 0.448 to 0.470 ms versus 0.465 to 0.476 before. Small difference, no claim about live devices. Headset layout and lint passed.

- **6. Editor resource lifetime** After three warmups, 64 open / navigate / close cycles retained exactly four GDI and two USER objects each. Font and scale maps were empty each close. This measures Windows objects in the isolated fixture, not live tray RAM. Strict lint passed.

- **7. Installer failure and upgrade policy** Verified read-only MSI upgrade ranges and downgrade rejection, five headset feature states including repair, and four failure positions before commit. All three package variants passed both audio checks. These are metadata simulations. Real rollback, external audio state and permanent driver or task effects remain live gates.

- **8. Local diagnostic export** Settings > Export report writes only fixed labels, version, eight module selections and 18 preset health states. 28 profile tests including private marker exclusion, navigation, two tray tests and strict lint passed.

- **9. Automated pre-beta checks** verify-offline.ps1 builds in validation, checks DLL copies, runs locked workspace tests and requires both named isolated tests. At this step 389 passed, 12 ignored in the normal run. Later steps raised the [total](#5-automated-testing). The two selected tests passed separately including 297 module scenarios. Parsed build-astra.ps1 without staging or publishing.

- **10. Profile decoder cleanup** Replaced ten header branches with a bounded version table and a compile-time check for new fields. Truncation, extra data and unsupported versions are rejected. All 29 profile tests and strict lint passed.

**Additional boot experiment.** Temporary static logo and header 3 packets and a separate preview-confirmed save passed offline checks. No live test yet. New builds leave controller memory alone at launch.

## 6. Next steps

Use the [pending tests and reviews](TESTING.md#queue) for case IDs and evidence requirements. Record completion in [acceptance](ACCEPTANCE.md).

- [ ] **First. Cold power-on** — Once the owner has tried the new build and updated the startup entry, check the saved lighting and 35% fan plan after a full shutdown. Needs nothing from items 1 to 5. Repeat it if the way Redline starts changes. [COOL-01](TESTING.md#cool-01)
- [ ] **1. Wireless EQ** — When approved and outside a call, follow the [headset test](docs/handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first). Verify audible changes, physical mute and unmute, then USB fallback if available. Check [USB mic LED reconnect and saved settings](docs/handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led) separately on a matching development build.
- [ ] **2. RAM lighting** — Test the [opt-in installer](docs/audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates), prompt count, sign-in, four DIMMs, live colors, brightness, Cancel and Save and apply.
- [ ] **3. Mouse** — [Retest DPI typing](docs/handoffs/05_TEST_AND_VALIDATION.md#dpi-typing-regression), saving, button switching, active highlight and remaps.
- [ ] **4. UI inspection** — Resize every page. Check motherboard alignment, color buttons and mouse maps.
- [ ] **5. Modular acceptance** — Verify that omitting each module leaves other devices functional. Test reconnect and startup replay.
- [ ] **6. Cooling** — Verify fixed RPM, custom curves, recovery and pump lighting. Cold power-on is listed first.
- [ ] **7. Installer lifecycle** — Check fresh install, upgrades, repairs, disabling RAM startup and removal. Preserve shared drivers and profiles.
- [ ] **8. Performance profiling** — Measure RAM, CPU and startup time with the editor open and closed to tray.
- [ ] **9. Headset extras** — Verify the shared static logo color, brightness, Cancel and both mute states. Receiver pairing remains open.
- [ ] **Motherboard boot** — Run the [static trial](docs/handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial) before release. Observe Restart and cold power-on separately.
- [ ] **10. Release candidate** — Run final regressions and merge Astra into main only at an approved milestone.

### Review findings

Found on 2027-01-01 by reviewing `ca5085a..bba8735`. Fixes are checked offline only.

- [x] **Save recovery file lock** — The recovery file is now held from creation, so a reader cannot interrupt a save. A leftover record is recovered on the next save without a restart. If it is still locked about 2.5 seconds into startup, settings load, saving pauses until the lock clears, and the log says so. Settings stay in the OneDrive Documents folder.
- [x] **Locked backup slot** — The preset now saves and the backup problem is logged.
- [x] **Hidden mic restore error** — The original causes are now logged and the closed session is not asked twice. The old log cannot show why handback failed.
- [ ] **Mic left muted after a lost link** — Redline mutes the Windows mic when it loses the headset, then treated that mute as the owner's on reconnect. It now clears its own mute once control returns, unless anyone unmuted or pressed mute meanwhile. Offline checks passed. A [live check](TESTING.md#mic-02) is pending. The memory is not kept after Redline closes, so a mute from before a restart still needs one button press.
- [x] **Lost headset save message** — The message now survives a device change during the save.
- [x] **Damaged logo preset advice** — The error now points to Headset Lighting.

## 7. Current builds

The daily, beta and EQ builds below are in the original `E:\Local AI Projects\Redline` folder, which is read-only. This copy has its own `target/release`, built from `36c1d61` on 2027-01-01. It has not been opened or accepted on hardware. All copies share the same settings and startup entry, so do not run two together.

| Build | Status |
|---|---|
| Daily Astra `7c11489` | ✅ Owner-approved working version in `target/astra/release` |
| Beta `ca5085a` (implementation `93165cd`) | 🟡 [Wired mic LED](docs/handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led) staged in `target/astra/beta`. Owner reports it works. Promotion on hold until joint testing is complete and the owner approves |
| Preserved EQ build `d2d6b3f` | Seven-DLL backup and [matching Setup](docs/handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first) retained separately |
| Latest implementation | ✅ Source `4b08c62` includes all ten offline steps and the opt-in static boot experiment. [Installer evidence](docs/audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial) covers all three regular variants. No installation or promotion |
| [GitHub Opus](https://github.com/michael31655/Redline/tree/opus) | Working branch of this copy, cloned from `astra` at `bba8735`. On 2027-01-01 `astra` was merged into [main](https://github.com/michael31655/Redline/tree/main) and removed from GitHub |

Keep each executable with its matching DLLs. The daily and EQ builds have seven hardware DLLs. The wired mic beta has eight. Leave the daily build, hardware, drivers and startup settings alone until the owner approves live work.

## Keeping this list current

Use the [module index](docs/modules/README.md) for ownership. Update the affected handoff for a changed boundary or next verification. Check navigation and named tests with the [documentation checks](docs/README.md). Documentation changes alone do not advance a hardware status or change the last implementation build.

Use this file for project status requests. Present the current list directly in chat. At each milestone, update the affected rows, next steps, build references and test evidence alongside the technical handoffs. Keep completed checkboxes checked. Reopen a check if a regression appears. Record the last implementation commit separately from documentation-only changes. Verify the branch and working tree before reporting. This copy does not synchronize with GitHub. Never carry an older build’s hardware approval over to a newer build.
