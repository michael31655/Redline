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
