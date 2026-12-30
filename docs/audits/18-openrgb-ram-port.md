# Corsair RAM lighting and the Windows access decision

**Historical constraints.** This research predates the owner approval for an opt-in elevated process. See the [new decision and limits](19-admin-ram-startup.md). Hardware tests remain deferred.


**Decision for Astra at `b2593b9`.** Keep the current preset editor. Use
OpenRGB as a protocol reference. No supported path was identified that
combines physical output here with one normal Redline process, no helper
service, no Windows prompts during use and no general motherboard access.

## What the earlier Windows inventory established

The [initial file-only review](17-ram-lighting-interface.md) left the HID
question open. In a separate approved read-only check, Windows identified
four matching Corsair DIMMs. The Windows [LampArray selector](https://learn.microsoft.com/en-us/uwp/api/windows.devices.lights.lamparray.getdeviceselector)
returned zero devices. The control query returned 31 enabled HID interfaces.
All HID families mapped to other peripherals or motherboard functions.
The 245 present nodes, including 45 ACPI entries, and 267 enabled interfaces
showed no identifiable dedicated DIMM lighting endpoint. No direct child
was reported under either the AMD SMBus or I2C controller. This does not
exclude undocumented hardware capabilities. Do not repeat a hardware
check under the label of offline research.

## Source comparison

Reviewed the [published release](https://openrgb.org/releases) tag
`release_1.1` and the retrieved GitLab `master` sources as text. Compared
numbered lines for the six controller, detector, model and UI files below,
the Windows PawnIO backend and SMBus instructions. No differences were
found in those files. This was not a build or a test of upstream binaries.

- [Model IDs](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/release_1.1/Controllers/CorsairDRAMController/CorsairDRAMDevices.h)
  and [layout table](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/release_1.1/Controllers/CorsairDRAMController/CorsairDRAMDevices.cpp)
  list Vengeance RGB RS DDR5 with six LEDs in normal order. Regular Vengeance
  RGB DDR5 uses a different layout. The table includes both 0B00 and 0B01.
  Keep Redline's stricter historical normal-mode checks for 0B01 and protocol
  4. Reject the previously observed update mode rather than trying to exit it.
- The [detector](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/release_1.1/Controllers/CorsairDRAMController/CorsairDRAMControllerDetect.cpp)
  checks multiple candidate addresses. The
  [controller](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/release_1.1/Controllers/CorsairDRAMController/CorsairDRAMController.cpp)
  selects an information buffer with writes. Do not port this discovery path
  or treat it as an inventory-only check.
- The [mode definitions](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/release_1.1/Controllers/CorsairDRAMController/CorsairDRAMController.h)
  and [mode dispatch](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/release_1.1/Controllers/CorsairDRAMController/RGBController_CorsairDRAM.cpp)
  distinguish Direct from Custom. Direct is offered for protocol 4 or newer.
  Custom uses a static effect and is marked automatic-save. That flag does
  not prove actual retention or write endurance on these sticks. Do not send
  effect commits for every picker movement.
- The [existing Rust core](../../drivers/redline-rgb/src/lib.rs) already
  encodes the corresponding static effect and six four-byte color entries.
  The field layout and checksum approach agree. This does not establish
  matching device behavior. The separate Direct format needs its own
  validation. [Historical results](../modular/RAM_MODULE_REPORT.md#3-live-test-status)
  show that successful transfers could still leave mismatched colors.

## Where access is blocked

The [current Windows backend](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/i2c_smbus/Windows/i2c_smbus_pawnio.cpp)
uses PawnIO's AMD PIIX4 module and shared SMBus operations. Coordination
between cooperating programs does not establish exclusive lighting access.
[OpenRGB's Windows guide](https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Documentation/SMBusAccess.md)
describes elevated execution or a privileged background service. Neither
meets the requirements. [PawnIO's publisher](https://github.com/namazso/PawnIO.Setup/releases)
discourages wider access. Leave third-party permissions unchanged. Do not
elevate Redline, restore legacy drivers or run privileged startup helpers.
The [Corsair SDK](https://github.com/CorsairOfficial/cue-sdk/blob/master/docs/index.html)
depends on running iCUE. It is not a standalone replacement.

## If a supported access path becomes available

1. Require a documented, already authorized RGB-only interface mapped to
   these DIMMs. A [Windows peripheral connection](https://learn.microsoft.com/en-us/windows-hardware/drivers/spb/connection-ids-for-spb-connected-peripheral-devices)
   must be assigned by the platform. A hardware ID or driver signature
   alone cannot supply it. A separate driver would need new review,
   signing and installation approval, and remains out of scope.
2. Keep the editor independent. Convert its 24 individual selection bits
   to a four-slot mask, with one bit per affected six-LED group. Preserve
   other LEDs on each targeted stick. Never pass the editor's 76 bytes
   directly to the [driver core](../../drivers/redline-rgb/README.md).
3. Model volatile preview independently of persistence. Keep only the newest
   pending preview, discard earlier requests on Cancel, and restore the
   original colors only while the same verified session is healthy. Save
   the local profile separately. Report physical confirmation separately.
   Never automatically retry an uncertain write.
4. Simulate rapidly changing colors, one LED per slot, first and last LEDs,
   cancellation during a transfer and lost ownership. Verify physical color,
   orientation, persistence and behavior on interruption only with separate
   authorization. No upstream code was imported, executed or installed.
