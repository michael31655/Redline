# RAM lighting interface investigation

**Historical constraints.** This research predates the owner approval for an opt-in elevated process. See the [new decision and limits](19-admin-ram-startup.md). Hardware tests remain deferred.


**Decision at `b2593b9`.** Keep physical output disabled. The saved evidence
supports a separate RGB controller on the memory. It does not establish a
Windows interface restricted to that controller. The only demonstrated path
uses a shared bus. A separate address on that bus does not prove exclusive
control. Lack of a recorded endpoint is also insufficient to rule one out.

## Evidence from local records

| Record | What it establishes | Limit |
|---|---|---|
| Historical inventory at `24f25b6` and [RAM module report](../modular/RAM_MODULE_REPORT.md#3-live-test-status) | The first inventory predates the fourth stick. Later tests identified four installed modules and reported normal and update-mode RGB controller identities. | Do not infer that all sticks have identical hardware revisions. The cause of update mode was never established. |
| [Current slot parser](../../hardware/ram/src/ui.rs) in `parse_dimms` | Firmware memory records, slot labels, memory type and a part-number pattern supply the editor labels. | These records supply no lighting handle, permissions or exclusive resource. |
| Archived `ram-rgb-identity` diagnostic source and saved `readout.txt` under local validation | A targeted static-color test recorded the expected controller identity and protocol 4 before and after. It read the IDs from a controller information block over SMBus. | Those IDs do not establish USB enumeration. The identity path includes selector writes and the test also checks nearby DIMMs. Do not run this as a discovery tool. |
| Retired `hardware/ram/src/protocol.rs` at `1465594` and cached PIIX4 module source | The old transport selected a port on the motherboard SMBus controller and addressed individual RGB controllers. | Port restoration, a lock and device checks do not give Windows-enforced per-device isolation. Never reinstate this fallback. |
| Saved `aura-route` inventory and `src/main.rs` at `fcbae93` | The list command filtered HID devices against known vendor and product pairs. The allowlist omitted RAM. | The saved list cannot rule out a lighting device. Do not run `list` for offline review. It also queries hardware. |
| [Prior LampArray finding](../modular/RAM_MODULE_REPORT.md#earlier-plan-for-a-dedicated-endpoint) | The earlier review did not identify a compatible Windows lighting interface. | No comprehensive lighting enumeration or dedicated OS peripheral resource assignment was found in the project records reviewed. |

## What would change the decision

1. Prefer an existing supported Windows lighting interface or documented
   vendor interface restricted to lighting. Require evidence linking the
   endpoint and its zones to these DIMMs, independent of the motherboard,
   keyboard and other RGB devices. Verify that the required six LEDs per
   stick can be addressed. Check standard-user access and ownership rules.
2. For a dedicated driver, require an OS-assigned resource specific to the
   lighting peripheral, a trustworthy slot mapping and a documented
   ownership model. A generic SMBus controller, a DIMM part number or the
   RGB controller ID alone fails this test. Follow the
   [core safety requirements](../../drivers/redline-rgb/README.md).
3. A future, separately approved investigation should start with saved or
   OS-reported device metadata, including lighting interfaces, device
   relationships and assigned resources. Keep device paths and serials
   private. No bus scan, direct identity probe, mode change, driver install
   or light test is necessary for that first review. If the evidence is
   inconclusive, retain local presets and stop.

This review used local files and Git history only. No device enumeration,
live tests, downloads or package changes were performed.
