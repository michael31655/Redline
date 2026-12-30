# RAM lighting on Astra

The editor scan worker requests op 3 on enabled builds. Only the slot summary
survives the editor. The page displays cached labels with op 16 and accepts late
results through op 17. Neither operation polls the device. The chip comes from
the selected LEDs or the active preview. Shared control 1302 was removed.
The original implementation report below describes the retired hardware path.

**Current v3.** See the [administrator RAM handoff](../audits/19-admin-ram-startup.md). Full Setup offers an unchecked Enable RAM startup option and can install signed PawnIO if absent on AMD. Existing registrations are preserved. The installed Settings action offers the same one-time transfer later. Standard and portable runs
keep on-screen editing and Save preset. Only the installed administrator
sign-in path enables op 31. The host validates `ram_ui03` and version 3
before use. It queues previews and sign-in restore in one process. Physical
results have not been tested. Keep legacy ops 0, 1, 2 and 4 rejected. Only
the scan worker calls op 3. The transport independently checks the current
SMBIOS data before each write. Keep picker and controls on their original
DLL handle. The CLI diagnostic never opens PawnIO.

The previous Astra build verified its module hash and hit access denied before
any bus traffic. Windows registered a shared PawnIO device through game
controller software. That observation says nothing about a dependency on the
game controller. Installing a second copy would not grant a standard account
driver access. Leave existing drivers, services, ACLs and startup settings alone.

## Dedicated driver milestone

The [Rust RGB core](../../drivers/redline-rgb/README.md) passed 13 tests.
Only test doubles implement `Endpoint`. `Session` checks exclusive scope
and the acquisition generation of every slot before and after transfers.
One time budget covers the whole frame. Failed sessions cannot be reused.
Keep completed slots separate from a partially changed or unconfirmed slot.
See the [offline results](../audits/16-offline-hardening.md#7-ram-driver-isolation).
There is still no evidence of an exclusive Windows lighting endpoint for
this system. No core code is linked into the app or shipped hardware DLLs.
No Windows driver, permission change, installer action or hardware test
belongs in this milestone.

### Driver and editor boundaries

`drivers/redline-rgb/src/lib.rs` is simulation only. Preserve a fixed 76-byte
request with version 1, a nonempty four-bit DIMM mask, two zero reserved
bytes and six RGB triples per slot. Keep unselected bytes zero. The editor's
76-byte reply instead starts with a 24-bit LED selection in a u32. Never
forward it as a driver frame.

Only trusted OS discovery may establish a device-specific exclusive binding.
Reject aliases across all slots, including unselected ones. Read metadata
only for unselected bindings. Never scan the bus or accept a raw address,
arbitrary transfer or firmware command from a caller. The adapter must serialize requests across callers,
enforce timeout and cancellation inside each operation, and retain the same verified endpoint
through commit. The normal-mode static packet follows Binho AN0016 §5.4
with full opacity. Require a matching device checksum first. Count only
fully acknowledged DIMMs. A failed DIMM may have changed partially.
Never retry implicitly or fall back to another device.

See the [editor handoff](../handoffs/07_MODULE_SPLIT_STRATEGY.md#replacement-rules)
and [verified Ctrl-drag fix](../handoffs/02_IMPLEMENTATION_PLAN.md#ram-selection-follow-up).

## Earlier plan for a dedicated endpoint

The steps below record the historical RGB-only proposal. The separate approved
[administrator path](../audits/19-admin-ram-startup.md) uses a shared controller
with narrower host and module checks. Keep physical testing deferred.

See the [offline interface investigation](../audits/17-ram-lighting-interface.md).
The controller identity came from SMBus. The historical HID inventory was
filtered and cannot establish whether a dedicated Windows endpoint exists.
The subsequent [Windows inventory and OpenRGB review](../audits/18-openrgb-ram-port.md)
found no exposed LampArray or verified isolated DIMM endpoint. Keep physical
output disabled. OpenRGB also uses the shared bus for these modules.

1. Keep the editor and device logic in hardware/ram. Retain the catalog opt-out.
   Windows identifies installed DIMMs via SMBIOS, which cannot change colors.
   No compatible Windows LampArray interface was identified on the test PC.
2. Look for a supported, signed lighting interface. If building one, start with
   a standard-user RGB-only request accepting a four-bit slot mask and exactly
   24 RGB triples. Keep bus addresses, identity checks, controller state,
   transaction limits and serialization in the trusted driver. Never expose raw
   register, firmware, IO port or arbitrary bus commands. A separate kernel
   package needs [Windows signing](https://learn.microsoft.com/windows-hardware/drivers/dashboard/driver-signing-offerings).
   A signed driver has no separate desktop process. No service or elevation
   during use. Do not install anything on the daily PC without approval.
3. Refer to revision 1465594 for the old static packet fixtures, CRC, bus
   restore, controller identity checks and latest-frame preview tests. Preserve
   the four-known-slot guard, competing-writer check and Cancel restore.
   Do not restore the old generic driver transport. Test malformed requests,
   unknown inventory, mismatched device identity and teardown offline first.
4. In an approved isolated test, verify all four sticks independently, color
   and brightness changes, prompt-free Cancel and Save and apply, then startup
   replay. Require actual output before reporting hardware success.

## Historical DLL report

The sections below describe earlier builds only. The final pre-removal host
used timer 952 for RAM, distinct from pump timer 950. Neither the old packaging
instructions nor the old hardware checks describe the current runtime.

Date: 2026-12-17 · Checkpoint: `677cca1` · Decision: D16 (supersedes D5's host-side RAM)

## 1. What was done

The host RAM Lighting page (page 178, 4 DIMM × 6 LEDs) was ported out of the
host into `RedlineRam.dll`, Cooling-style and fully siloed:

- **Module side** (`hardware/ram/src/`): owns the page UI (`ui.rs` — controls,
  fonts, marquee drag, owner-draw), the SMBIOS DIMM scan (op 3) and the SMBus
  writer (`protocol.rs`). It has no Commander or Cooling imports.
  `lib.rs` dispatches hardware ops 0–4 and UI ops
  14–30 with strict input validation (malformed inputs rejected before any
  hardware touch; covered by unit tests).
- **Host side** (`src/window/ram_bridge.rs`): keeps only shared infrastructure —
  color picker, apply worker thread, `ram-leds.txt` profile file, SAVE_APPLY
  remap. No native RAM fallback: a missing DLL leaves the page inert.
- **Wiring** (`src/window.rs`): dashboard pointer routing (WM_APP+0x100 → op
  26/27/28), WM_COMMAND (0x1040..=0x105D + SAVE → op 18/save), WM_DRAWITEM
  (→ op 22), paint (→ op 21 under identity transform, op 30 marquee after),
  show/resize/relayout. Current Astra uses cached inventory labels.
- **Docs**: CONTRACT.md RAM section + §7 id amendment, PROGRESS.md D16/task-12.

## 2. Handoff audit (host ↔ module, vs CONTRACT.md and code)

All ops checked three ways: contract table, module `dispatch`, bridge call
site. Little-endian throughout; handles cross the ABI only as per-call `u64`s.

| Op | Handoff | Audit result |
|----|---------|--------------|
| 0 verify | Empty/Empty | ✓ matches |
| 1 apply | `u8` selected, `u8` installed, 72 B frame → `u8` written | ✓ module guards `selected<=15`, `installed` 1..=15, exactly 72 B; host rejects `written>4` per contract |
| 2 driver | Empty/Empty | ✓ matches |
| 3 scan | → 4 state bytes | ✓ module requires 4-byte out buffer; host validates no 0/3, ≥1 two |
| 14 meta | `u32` → 17 B | ✓ bridge requires len 17, page 178, version 1, timer 0x4910..=0x491f |
| 15 create | u64 parent + NUL-terminated dir → u64 handle | ✓ bridge sends empty dir (len 1 + NUL); rejects null handle |
| 16 show | handle, u32 page, u8 flag | Astra reads cached inventory on show |
| 17 timer | handle → Empty | Astra updates labels once on scan completion |
| 18 command | handle, u32 id → u8 pick | ✓ matches; pick=1 opens host picker |
| 19 resize | handle, i32 w, i32 h | ✓ matches |
| 20 destroy | handle | ✓ called from `Bridge::drop` |
| 21 paint | handle, u64 hdc, rect, percent, origin → u8 | ✓ (see note 1) |
| 22 paint_item | handle, ctl, action, state, rcItem[l,t,r,b], hdc, hwnd → u8 | ✓ module: code≥2 = error, code 0 = handled, 1 = host generic button (ALL/GROUP); bridge guards ODT_BUTTON + id range + parent == dashboard |
| 23 export | handle → 76 B (u32 mask + 24×RGB) | ✓ both sides require exactly 76 |
| 24 import | handle + 72 B → 76 B | ✓ matches (seed + commit paths) |
| 25 set_text | handle, u8 slot, u32 len + NUL-terminated UTF-8 | ✓ matches; len ≤ 512 enforced module-side |
| 26 drag_begin | handle, i32 percent, u8 modifiers (MK_CONTROL=8), i32 x, i32 y → u8 | ✓ matches |
| 27 drag_update | handle, percent, x, y, u8 finished → u8 active | ✓ matches |
| 28 drag_cancel | handle | ✓ on WM_CAPTURECHANGED / page hide |
| 29 pick_preview | handle, u8 has (+3 RGB) → 76 B | ✓ module guards has ∈ {0,1} |
| 30 paint_marquee | handle, u64 hdc | ✓ after host page paint |

Message/ownership handoffs:

- **Control ids**: `owns_command` = 0x1040..=0x105D on both sides (bridge gate,
  WM_DRAWITEM filter, module `owned` check). The swatch now belongs to the RAM editor.
- **Pointer**: module LED buttons post WM_APP+0x100 with dashboard coords;
  bridge decodes lParam as two i16 → i32. ✓
- **Timers**: op 14 advertises 0x4910 as metadata. No RAM timer is armed.
- **Silo**: no commander/cooling imports; profile formats unchanged. ✓

### Notes (no action required)

1. Op 21 percent/origin: contract table says `u32`, bridge writes `i32`
   (100/0). Identical LE encoding — cosmetic doc wording only.
2. Bridge `meta` timer range check (0x4910..=0x491f) is deliberately looser
   than the contract's single id — tolerance, not drift.
3. Per-click and marquee logs have been removed. The worker keeps the driver
   and per-DIMM outcome logs.

## 3. Live-test status

Windows and Redline identify all four installed Corsair RGB DIMMs. PawnIO
denied access from a standard Windows session. The helper experiment in the merged checkpoint asked for Windows approval.
The single-process build removes that path.

With the earlier static-effect write path, the user saw red at the ends
and an unexpected center color or dark center on DIMMs 3, 4 and then 1
after successive saves. A diagnostic verified the three affected RGB
controllers in update mode (Corsair VID 0x1B1C, PID 0x0B00, protocol 1).
For each slot, a scoped diagnostic verified the controller information
checksum, issued the documented update-mode exit, confirmed PID 0x0B01
and protocol 4, and applied the saved colors. The diagnostics sent no
firmware images or SPD writes. The reason the controllers entered update
mode is unknown. [Binho application note, section 5.4](https://binho.io/api/download?file=pdf&id=AN0016&slug=an0016-ddr5-spd-hub-and-rgb#page=8)

The interim OpenRGB-compatible direct word transfer passed bus checks but
later left all DIMMs blue after Redline saved and acknowledged a red frame.
A single-slot test using OpenRGB's direct block variant produced the red
end LEDs and a blue center on DIMM 1. A later identity read independently
confirmed RGB update mode. Immediate bus acknowledgment and a protocol
check did not prove the correct LEDs lit or that the mode held.

The rebuilt backend follows the reference sequence for this model in
Binho AN0016 §5.4. It selects the static effect, checks the controller's CRC
before committing both the effect and pixel packets, waits for the busy
flag to clear, and verifies the normal controller identity again after the
colors settle. The app reports a controller in update mode rather than
sending a recovery command. The scoped test returned DIMM 1 to normal RGB
mode and a later static-packet test applied the saved #E11F00. The user saw
red through the center and described it as pastel red. The user then applied
red successfully in the regular editor.

The 136 enabled workspace tests passed with one test thread. A parallel
RAM module run hit a contention-dependent assertion in its UI lifecycle
test. The portable module UI and AIO diagnostics passed. The one-slot
diagnostic is under target/validation/ram-rgb-identity and is excluded
from release packages.
[Exact-model static lighting protocol](https://binho.io/api/download?file=pdf&id=AN0016&slug=an0016-ddr5-spd-hub-and-rgb#page=9)
[OpenRGB direct transfer reference](https://github.com/CalcProgrammer1/OpenRGB/blob/master/Controllers/CorsairDRAMController/CorsairDRAMController.cpp)

## 4. Live preview

The checkpoint 677cca1 included a temporary picker-scoped approval helper.
The single-process build removes the helper commands and pipe.
The RAM wheel, brightness, and typed color fields queue frames to a worker
inside Redline. It uses the newest pending frame. Cancel queues the original
colors, and Save and apply waits for the preview worker before writing its
frame. User-facing status distinguishes permission or hardware failure
from local preset storage. Automated tests cover the picker selection,
Cancel restoration, queue behavior and the Windows module UI harness.
Direct hardware preview and apply remain blocked in the tested normal
desktop session.

## 5. Single-process requirement

The user requires one Redline process and declined a separate Windows
service and runtime approval prompts. No service was added or installed.
The portable preview helper was an experiment and is not the accepted
architecture.

A read-only check of the archived December 15 modular release, the
December 17 executable and DLL saved before the RAM repair, and the
current release gave the same result from a standard Windows session.
Each verified the signed SMBus module, then Windows denied its attempt
to open PawnIO before any SMBus transactions. The older standard-session
configuration that the user remembers as working remains unidentified.
The fourth DIMM and RGB controller state cannot explain this early
permission failure.

## 6. GitHub main comparison and installed driver

GitHub main was fast-forwarded from 8c20ec2 to the modular checkpoint
677cca1. Both builds passed the signed SMBus module check and received
Windows access denied opening PawnIO in the same standard session.
The test sent no SMBus commands.

The registered PawnIO kernel image comes from Flydigi Space Station.
Windows logged Flydigi registrations on December 11 and December 12, before
Redline first added the RAM editor. The registered driver was running during
the comparison, which was repeated outside the Codex sandbox with a
verified standard desktop token.
It has a valid signature and no version resource. Static inspection of
the vendor's PawnIOLib version export returned 2.0.0. That value labels
the library and does not identify the exact kernel build. Redline Setup
recognizes the Flydigi driver registration and skips its bundled PawnIO
2.2.0 installer. The default official device ACL grants access to
administrators and System. The publisher discourages sharing general
PawnIO device access with non-administrator accounts.
[Official driver default](https://github.com/namazso/PawnIO/blob/2.2.0/PawnIO/PawnIO.inf.in)
[PawnIO release notes](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0)

The single-process build removes both RAM elevation commands and
the preview pipe. The color picker, brightness changes, Cancel and Save
and apply use the guarded direct RGB backend in the Redline process.
Windows continues to deny driver access on this setup. No service, driver
or startup changes were made. Normal-session hardware verification needs
a supported, appropriately scoped driver path. The single-process build
passed 137 enabled serial workspace tests, the Windows module UI check and
check-aio-module. The read-only RAM driver check verified the signed module
and reported access denied. See the [review](../audits/14-security-ui-performance-review.md)
for open UI and performance findings that affect future RAM validation.
