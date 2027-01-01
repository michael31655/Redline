# Astra offline hardening

Work started at `d5f7579`. Builds and fixtures stay under `target/validation/astra`. No deployment, live testing or installation. Wireless EQ and the physical mute button remain first for owner testing.

## 1. Reliability and recovery

Profile batches check dimensions and keep restoring earlier changes even if one recovery write fails. Fault injection covers interruption at each file and multiple rollback failures. Recovery after a process kill or power loss still needs a durable journal for full transaction guarantees.

Cooling startup retries transient errors and absence for five attempts, aborts ambiguity and clears a disconnected result channel on completion. The worker now uses a directly tested fan guard. Synthetic cases cover missing pump, coolant or fan readings, invalid temperatures, thermal override, intentional zero duty, recovery and repeated stalls. No policy thresholds changed. 309 tests and strict target lint passed. Physical fan response and reconnection remain unverified.

## 2. Security

Hardware DLLs require a nonempty regular file and an immediate Hardware directory without Windows reparse attributes. Use a regular local copy for linked or placeholder folders. Dependencies resolve through System32. Continue checking the role after load. These checks cannot authenticate arbitrary DLLs or defeat concurrent replacement. Only use trusted packages and protect the installation directory. Marker reads are bounded on the opened file.

Current and legacy macro, game rule, mouse binding and cooling plan reads share the 2 MiB per-file backup limit. Macro labels and program fields reject hidden direction overrides and unsafe names. Scripts reject embedded NUL. No macro-count limit was added. The optimized workspace build, 312 tests, 17 isolation configurations and strict lint passed. Windows policy, installation permissions and signed distribution remain separate checks.

## 3. Performance and lifecycle

Macro drafts and repeat playback now share immutable compiled steps and advance a cursor. A weak-reference test verifies release after the last draft drops. Cooling uses fixed-size stack packets for drawing and telemetry, skips redundant op 17 calls, borrows the current controller and only clones changed or refreshed status. The 250 ms UI timer is still needed for scan completion. The existing profile worker test blocks a simulated save and checks input responsiveness, serialization and exit cleanup. The Cooling-only fixture creates and destroys the actual page 12 times and checks for leftover child IDs before the resize pass.

Optimized build, 313 tests, all 17 selection cases and strict lint passed. These tests cover ownership and behavior. Measure tray memory, GDI counts, CPU, navigation and slow physical saves separately.

## 4. UI consistency

Editing a saved value clears stale Saved! feedback across device and macro editors. The macro repeat label fits its control. Audio separates the Windows Sonic action from its state. Checked 15 host layouts at 267 window sizes and five synthetic spatial audio states. Optimized build, 314 tests, 17 module selection cases and strict lint passed. Geometry checks do not certify physical screen rendering, contrast or live audio.

## 5. Game profiles, inputs and reconnects

Rapid foreground changes retain the desktop baseline and suppress stale DPI feedback. Worker launch failures retain the recovery request and get at most three scheduled retries. A failed mouse input registration leaves the prior bindings intact. Synthetic cases exercise every enabled-slot mask at one to five profiles, shortcut truncation, release order and failed cleanup. Repeats stop on trigger release between input batches or on a failed release. Windows can still refuse input. Test real buttons and focus changes separately.

Receiver identity and wireless-link flags are checked together. USB and lost-link simulations reset retry backoff without taking ownership of mute. Voice prompts currently use Windows speech for connection and falling to 15% or lower while discharging. The local protocol implements endpoint checks, with no verified receiver-pairing write or firmware prompt switch. Require a verified device-specific procedure and recovery plan before adding writes. The RAM core now covers interrupted commits at every selected slot for every mask. The project still lacks an exclusive Windows resource for each RGB endpoint and a signed adapter. Follow `drivers/redline-rgb/README.md`. Keep RAM preset-only, never use generic SMBus access.

Optimized build, 324 tests, all 17 isolated module selections and strict lint passed. No real keystrokes, receiver pairing, audio playback or RAM writes were needed.

## 6. Installer and release

Verified a disposable regular package built from `0028fee` in `target/validation/astra/hardening-f1261639/target/astra`. All eight choices, 19 MSI files and their 19 source metadata comparisons, 30 registry rows, installation paths, uninstall cleanup, upgrade order, bundle and 11 ZIP entries passed. Supplied the matching build output `RedlineHeadsetEq.dll` via `-AudioComponent`. Source comparisons use Windows Installer file hashes to catch stale inputs. Keep trusted release hashes independently. Offline Cargo reported no duplicate versions for the Windows target. No dependencies changed.

- EXE SHA-256 `C34E84AD3D4CCE1CA732207A536BA99FCC1790816214F29096B4DEF0C96BDDB3`
- Setup SHA-256 `96C34C0D160561EE40ACE65D669D1EFE1BDA0DCB880C1CA151340E5FFEA1DB22`
- ZIP SHA-256 `33289BB7A5A894B9A5B98716E64302C081D995BF6878461C18401A3E8BAD8FE3`

Rejected a one-byte staging change to the RAM DLL, an unrelated audio input and duplicate, unknown and missing catalog entries. The restored package passed again. The original wireless EQ beta predates the RAM DLL and the current portable instructions. Its documented read-only check passed with the exact approved Setup and EXE digests and original Read Me. The same package was rejected without its explicit Setup hash.

Keep both deployed and beta folders as they are. The scratch package is for inspection only. No live installation, upgrade, permissions test, playback, hardware test or resource measurement took place. Start live work with the [wireless EQ checklist](../handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first) only when the owner is ready.

## 7. RAM driver isolation

The Rust-only driver core now requires an exclusive lighting binding for each supplied slot. A session retains the original resource and acquisition generation, compares every binding around endpoint calls and refuses further frames after an in-flight failure. One request deadline covers the full frame. An uncertain slot is recorded separately from confirmed completions. A dropped or stale frame must never trigger a blind retry.

All 13 core tests passed, including 512 simulated cancellations and expirations across every nonempty slot mask. Covered resource reuse, aliasing an unselected slot, lost exclusivity, partial acknowledgements and repeated color frames. The optimized offline workspace build, 330 enabled tests, 17 isolated selections, Rust formatting for the core and strict target lint passed. The reverse Cargo dependency tree contains only `redline-rgb-core`. No shipping module links it.

The simulated endpoints cannot prove real Windows exclusivity or interrupt a blocked device call. There is no physical adapter, installer change or new driver service. Do not probe, bind or claim a shared bus. A future adapter needs a dedicated OS-assigned lighting endpoint or a documented equivalent, independently enforced authorization, generation pinning, bounded waits and removal handling. Keep the editor preset-only until those can be established and separately tested. See the [driver handoff](../../drivers/redline-rgb/README.md).

## 8. Astra release verification

Application source `ac0eff3` on Astra. The following verifier update did
not change the application. Windows GNU release and strict lint passed.
361 tests passed, 10 ignored in the normal run. The separately selected
module fixture passed 297 cases. Synthetic tests include both timer orders
for the first cooling reading, RAM transaction and recovery failures,
interrupted playback state publication and macro foreground changes.

Disposable packages are under `target/validation/astra/hardening-<id>/target/astra`.
All used eight current DLLs, 30 registration rows and 11 ZIP entries.
The verifier checked all MSI files with and without an explicit Cargo
audio DLL. The full setup included 96 simulated RAM installation scenarios.
The archived wireless EQ validation copy passed 18/18 with its pinned
hash. Three incorrect audio metadata cases and two invalid module markers
were rejected.

| Validation copy | Matched MSI files | Setup SHA-256 | ZIP SHA-256 |
|---|---|---|---|
| Full 58b54c7c | 23/23 | `5E11C57D4A86ADDA14859ED0974EE5312EE7D9732B93B0DE42BF17851908AC91` | `9F916882E82DC3F0BB87B18218B7D2FB57CF82BD31AADD75019DFBDCA5ED88CB` |
| Empty cache 2ef38896 | 19/19 | `EE209500FB5EC246EBE7A2A6CAA7CD68CD9809473EE00A925E8774EB8B19D834` | `FE07D47D41F0761A9E24B9A18A85674A1C822E79A99D53F31FD75DB260755E71` |
| Missing driver setup 9c553bad | 19/19 | `916B4DF2A7B381FC7696A703766340FD70B2970F62D4BB5FBD22B94F3EA71995` | `49D7E5B72F25E3B2C74C9449080E107D4EEF209CDE32420B1D9A58A8FA790477` |

Host SHA-256 for all three copies is
`5696BC7142BBD901DCC50D5D22A7725AAC35253EE8880B496BE5C02AD1ED8F4D`.
Windows Installer file metadata is a build consistency check. Signing,
private audio packaging, live installation, listening, physical controls,
cold boot and actual process memory still need separate verification.
No deployment, installer execution or promotion occurred.

## 9. Static headset and catalog verification

Astra source `6862bf2` passed an optimized offline Windows GNU workspace build, strict lint, 381 normal tests with 11 ignored, and a separate run of `hardware::isolation::astra_selection` with 297 cases. The normal suite includes synthetic reconnect, recovery, tray and hidden layout tests. See [validation notes](../handoffs/05_TEST_AND_VALIDATION.md#static-earcup-development-checks).

Regular setup variants were built under `target/validation/astra` from isolated copies with the new catalog reader. Each one contains the current eight modules. The host ran only the file export for embedded audio. WiX 6.0.2 built the packages using cached tools. Each verifier run checked all source files, audio metadata, eight choices, 30 registration rows and 11 ZIP entries. Each passed with the explicit Cargo audio component and again using embedded audio. Full Setup passed all 96 simulated startup scenarios. Empty cache and missing driver installer both selected preset-only RAM.

| Validation folder | MSI matches | Setup SHA-256 | ZIP SHA-256 |
|---|---|---|---|
| `package-full-f7e26b6c` | 23/23 | `CEC6AF42F77F1BB7E0114F6F8818F91B2D170DD96043FF77C3BE7572B7B2F3FE` | `F2A0FD7EFB31F65015E3E53CDC78DE349E1D21E2520F1154073616758D38AD4B` |
| `package-empty-be42bff4` | 19/19 | `37630E2A2F842A22414DC6C8A0C54D1DF38BFEAA4CFEF68B00129AEE2C7FA799` | `3E675F5B14BF1C7E90AA7047D566A28AAC9B025E17185E4C95944A691AA72553` |
| `package-partial-b20ba3b5` | 19/19 | `DBF0EFA03D1F6A12DBCBE0C66FF772B439E89EBCBAD33384E98B526BACF2EADA` | `A5519308A2242A08E6283D2A5524966E03D3A2956CA889918A9F98458136F3B8` |

Host SHA-256 `1261F0505EF5F21A4C74623FB4CA4ADC9145B6FE365BD7695817F4D644AB7AF4`. Hashes identify local copies only. No installation, elevated enrollment, hardware, private audio engine, signing or live playback tests were performed. The daily release, held beta and separate archived wireless EQ package remain unchanged.

## 10. Offline readiness and boot trial

Implementation `4b08c62` follows the ordered checkpoints in [project status](../../PROJECT_STATUS.md#offline-readiness). The release gate built the GNU workspace offline and passed 394 normal tests with 12 ignored. Two of those ran separately and passed, including all 297 module scenarios and the repeated editor lifetime check. Strict target lint passed. Graphics and window counts stayed at four and two after 64 measured closes. These counters do not measure resident bytes or live device latency.

On the full regular package, all 96 simulated startup scenarios passed. All three packages passed both explicit audio and embedded audio checks. Each covered 30 registry rows, eight choices, 11 ZIP entries, version ranges, five feature states and four failure positions. The test examined MSI metadata without installing anything. Real rollback, hardware response and power cycles remain unknown. Setup and the daily, beta and archived audio releases were left alone.

| Validation folder | MSI matches | Setup SHA-256 | ZIP SHA-256 |
|---|---|---|---|
| `package-full-b54ad71f` | 23/23 | `00FC3D800BD34D33BE2B05227290907FFE534949E9E9C0554FA20234DC90A503` | `5AF53C8A6F4F38F184E54A6DAB788FEA97BC8FC7B6DFDA19DD877771F3A35244` |
| `package-empty-c764f8d8` | 19/19 | `7778492165F23107A8AAA7A916D45A46F43F6991569678BA9286466C8E13D398` | `C345CED1B904DD5EED8274E36D065196845A6ED62077FCF0520FAB8451AEF5DB` |
| `package-partial-aef5ce63` | 19/19 | `5E587AA4E5FD5BBAFD8AF37D8A6B56CCAF33FEF615F40DE3346E56171D985C87` | `8E73749E5225F073690EA107D1124FE2B2A5F4DCAF609D49116377FB7FF17ADA` |

Host SHA-256 `AE39E2D1F83165272D9F7CC9C35CCA89DC5512A4753E75B29CF072C15504037B`. These hashes identify disposable validation copies only. The hardware-free board tests covered normal-bank effect and color reports, controller and profile mismatch, interrupted saves, no repeated commit during handoff and disabled paths. The [live procedure](../handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial) starts with a temporary preview. No boot command ran.

On 2027-01-01 `verify-offline.ps1` was repeated at `bba8735`, which changes only documentation after `4b08c62`. The normal run again passed 394 tests with 12 ignored, and both isolated tests passed. Lint and packages were not repeated.
