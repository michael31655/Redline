# RAM Lighting module (RedlineRam.dll) — port report & handoff audit

Date: 2026-12-17 · Branch: `qwen-modular` · Decision: D16 (supersedes D5's host-side RAM)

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
  show/resize/relayout, apply poll on the host's own timer 950.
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
| 16 show | handle, u32 page, u8 flag | ✓ matches; host re-arms timer 950 if an apply is in flight |
| 17 timer | handle → Empty | ✓ never called — module never self-arms (contract §10) |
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
  WM_DRAWITEM filter, module `owned` check). Hidden swatch stays host-owned at
  1302, never crosses the ABI. ✓
- **Pointer**: module LED buttons post WM_APP+0x100 with dashboard coords;
  bridge decodes lParam as two i16 → i32. ✓
- **Timers**: host owns all SetTimers; op 14's 0x4910 is metadata only, the
  apply poll rides host timer 950 (armed in show/save, killed in tick). ✓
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
denied access from a standard Windows session. Save and apply now saves the
preset and asks for Windows approval for a RAM-only helper when needed.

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

The RAM color wheel, brightness slider, and numeric fields use the same
guarded static RGB transport as Save and apply. Redline starts a worker only
for an open picker, and merges pending edits by taking the newest frame.
At standard Windows privileges the first live edit requests approval for a
RAM-only helper. The helper accepts one fixed-size color frame per request
over a local named pipe. Both sides check the Windows-reported peer process
ID. Cancel queues the original colors, and Save and apply waits for the
preview worker so its final update cannot overwrite a saved frame.

The workspace tests cover packet decoding and the local pipe handshake
without sending SMBus commands. Verify live color wheel, brightness, Cancel,
and worker exit in the portable Windows build.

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
