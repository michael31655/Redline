# Astra offline hardening

Work started at `d5f7579`. Builds and fixtures stay under `target/validation/astra`. No deployment, live testing or installation. Wireless EQ and the physical mute button remain first for owner testing.

## 1. Reliability and recovery

Profile batches check dimensions and keep restoring earlier changes even if one recovery write fails. Fault injection covers interruption at each file and multiple rollback failures. Recovery after a process kill or power loss still needs a durable journal for full transaction guarantees.

Cooling startup retries transient errors and absence for five attempts, aborts ambiguity and clears a disconnected result channel on completion. The worker now uses a directly tested fan guard. Synthetic cases cover missing pump, coolant or fan readings, invalid temperatures, thermal override, intentional zero duty, recovery and repeated stalls. No policy thresholds changed. 309 tests and strict target lint passed. Physical fan response and reconnection remain unverified.

## 2. Security

Hardware DLLs require a nonempty regular file and an immediate Hardware directory without Windows reparse attributes. Use a regular local copy for linked or placeholder folders. Dependencies resolve through System32. Continue checking the role after load. These checks cannot authenticate arbitrary DLLs or defeat concurrent replacement. Only use trusted packages and protect the installation directory. Marker reads are bounded on the opened file.

Current and legacy macro, game rule, mouse binding and cooling plan reads share the 2 MiB per-file backup limit. Macro labels and program fields reject hidden direction overrides and unsafe names. Scripts reject embedded NUL. No macro-count limit was added. The optimized workspace build, 312 tests, 17 isolation configurations and strict lint passed. Windows policy, installation permissions and signed distribution remain separate checks.
