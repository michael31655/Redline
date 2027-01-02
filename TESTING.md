# Redline pending tests and reviews

**First live priority** is [wireless EQ and physical mute](#eq-01). **Without approval** do [offline preparation](#pre-01) only. This guide grants no permissions and records no new passes. At Astra revision `2c748b4`, implementation `4b08c62`, 40 acceptance items were open and seven had historical evidence. One item may require several runs.

[Queue](#queue) · [Safety](#safety) · [Builds](#builds) · [Results](#results) · [Agent prompts](#agent-prompts)

## Agent entry

1. Read [AGENTS.md](AGENTS.md). Confirm checkout, branch, HEAD and local changes. The branch is `opus`, tracking `origin/opus`. Do not switch branches, reset, pull or publish during inspection. If the checkout is missing, ask for the relevant files. Never infer test results from this guide.
2. [Acceptance](ACCEPTANCE.md) owns completion. [Status](PROJECT_STATUS.md#6-next-steps) owns priority and build identities. This file owns case IDs, dependencies and expected results. Its labels are a baseline. Check newer evidence against the specific build and owner instructions before acting.
3. Read Safety, Builds, one case and the linked protocol. For one device read `docs/modules/<key>/HANDOFF.md`. Add `TESTS.md` for reproduction and `MAP.md` for source ownership. Shared issues route through [the master handoff](docs/handoffs/00_MASTER_HANDOFF.md). Avoid reading the archive by default.
4. Leave a [result](#results) even for an incomplete session. Explain the block and the one next decision. Do not jump to another live operation.

These lookups only read local files. Without PowerShell search for a heading such as `### DPI-01` and stop at the next heading of equal or higher level.

```powershell
.\docs\context.ps1 -File TESTING.md -Section Safety
.\docs\context.ps1 -File TESTING.md -Section Builds
.\docs\context.ps1 -File TESTING.md -Section DPI-01
.\docs\context.ps1 -Module mouse -View Tests
```

## Safety

- **Default scope is offline.** Local source, documents and isolated synthetic fixtures only. Review third-party code before download or execution. No unreviewed binaries, blanket ignored tests, release builders, installs, desktop automation or device diagnostics during review.
- **Separate consent for each boundary.** Get the owner's current go-ahead for launching, observing devices, each change, installation, administrator startup, recording, disruptive exit, reboot or device memory. Earlier approvals, “solo” labels and screenshots grant none. Confirm readiness before audio or button cues. Stop audio work if a call starts.
- **A launch can write.** Startup, profiles, game rules, previews and reconnects can change devices. Use disposable profiles, isolated Windows environments and matching test bundles. A different folder alone does not isolate settings. Never run two interactive copies. Leave daily, held beta and archived packages untouched unless the owner explicitly approves the exact action.
- Preserve vendor apps and startup, shared drivers, unrelated audio effects, defaults, Windows policy, BIOS, controller memory and pairing. Agree on recovery before changes. Never force power loss, unplug internal components or deliberately interrupt cooling. Fault injection stays in fixtures.
- **Stop immediately** on an unexpected target, missing backup, surprising elevation, unintended output, mute disagreement, stuck input, controller error or missing thermal data. Stop input or sound. Keep mute safe and never force an unmute. Use only agreed recovery. If recovery needs extra access, a new write or an uncertain target, pause and report the changed state. Never retry blindly.
- Keep recordings, identifying screenshots, device serials, account IDs, personal paths, raw reports, profile contents, macro text, pairing data, backups and logs private. Commit only sanitized evidence.

## Builds

DAILY, USB, EQ7 and the packages are kept in the original `E:\Local AI Projects\Redline` folder. Their `target` paths do not exist in this copy. That folder is read-only. Every copy uses the same settings, startup entry and installer identity.

| Key | Identity at baseline | Scope |
|---|---|---|
| DAILY | `7c11489` in `target/astra/release` | Owner-approved wireless LED and mute. Protected reference. |
| USB | `ca5085a`, implementation `93165cd` in `target/astra/beta` | Owner reported wired LED success. Promotion on hold. No independent logo permission. |
| EQ7 | `d2d6b3f`, matching seven-DLL bundle and regular Setup | First wireless investigation only. Never mix with USB, current full Setup or private engine. |
| DEV | `4b08c62` at baseline or explicitly identified later source | Eight modules, earcup lighting, updated DSP and boot trial. Offline evidence only. Use a separately approved isolated candidate. |
| FULL | Current regular full installer and matching portable ZIP | Optional administrator RAM startup in full Setup on supported AMD systems. Distinguish fallback packages. |
| PRIVATE | Separate private audio package | Disposable Windows only. Regular playback evidence does not transfer. |

For EQ7 verify [original hashes](docs/audits/15-astra.md#wireless-eq-restore-beta) and [bundle history](docs/handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led) locally. The staging path predates the revision. Files may be absent from a clone.

- Regular Setup `target/validation/astra/eq-restore-0eb70c4/target/astra/setup/Redline-Setup.exe`
- Setup SHA-256 `5331C2FE35943C1EDEE9AFC4928C2D18D860FAB338A767DAE1A745A49D92BDD8`
- Matched beta EXE SHA-256 `3E89797A4CD102761C9A630800D1E731A4C30840755B0355AC38626C68AE883F`

Record actual EXE, installer and module identities. Stop for missing files, mixed generations, wrong package or unverified identity. Never reconstruct an archive in place. [Installer verification](docs/handoffs/05_TEST_AND_VALIDATION.md#offline-installer-verification) distinguishes legacy and current packages.

## Queue

Use the links to retrieve individual cases. **Pending** needs direct evidence. **Partial** has earlier or narrower evidence. **Review** requires inspection. **Deferred** stays parked. **Blocked** needs a prerequisite or explicit decision. Every live row also requires Safety and PRE-01.

| Order | Work | Cases |
|---|---|---|
| Before each | Baseline and coexistence | [PRE-01](#pre-01), [PRE-02](#pre-02) |
| First | Cold power-on | [COOL-01](#cool-01) |
| 1 | Wireless audio, routing, presets, speech | [EQ-01](#eq-01), [EQ-02](#eq-02), [EQ-03](#eq-03), [EQ-04](#eq-04), [EQ-05](#eq-05), [EQ-06](#eq-06) |
| 2 | Local RAM, optional enrollment, protected state, live output | [RAM-01](#ram-01), [RAM-02](#ram-02), [RAM-03](#ram-03), [RAM-04](#ram-04) |
| 3 | DPI, button maps, pad | [DPI-01](#dpi-01), [DPI-02](#dpi-02), [DPI-03](#dpi-03), [MSE-01](#mse-01) |
| 4 | Desktop, save behavior, profiles, tray | [UI-01](#ui-01), [UI-02](#ui-02), [DATA-01](#data-01), [DATA-02](#data-02), [TRAY-01](#tray-01) |
| 5 | Isolation, replay, keyboard, macros, game rules, Aura | [MOD-01](#mod-01), [MOD-02](#mod-02), [KEY-01](#key-01), [AUTO-01](#auto-01), [AUTO-02](#auto-02), [AURA-01](#aura-01) |
| 6 | Fan modes, AIO | [COOL-02](#cool-02), [PUMP-01](#pump-01) |
| 7 | Setup, lifecycle, portable, private audio | [SET-01](#set-01), [SET-02](#set-02), [SET-03](#set-03), [PRIV-01](#priv-01) |
| 8 | Startup time, memory and CPU | [PERF-01](#perf-01) |
| 9 | Mic control, recovery, lighting, battery and receiver | [MIC-01](#mic-01), [MIC-02](#mic-02), [LOGO-01](#logo-01), [BAT-01](#bat-01), [LINK-01](#link-01) |
| Before release | Separate motherboard trial | [BOOT-01](#boot-01), [BOOT-02](#boot-02) |
| 10 | Regression and release decision | [REL-01](#rel-01), [REL-02](#rel-02) |

## Session review

### PRE-01

**Prepare a recoverable baseline · Review before each run**

1. Offline, identify the build, module, store, owner actions, allowed observations, stop conditions and restoration method. For a code change trace UI → saved data → module call → returned status → UI refresh. Identify a negative case that would expose false success.
2. Within approval capture the relevant startup choices, app count, driver or effect presence, levels, route, mute, cooling plan and idle readings. Mark unrelated fields out of scope. If approved save the current profile and privately back up settings and presets before changes. Keep ordinary and protected stores distinct. Check recovery files without loading them onto hardware.
3. Require a usable recovery path, a written before/after comparison and agreement on any intentional change. Missing recovery material blocks modifying originals. Never delete owner data to manufacture a test.

### PRE-02

**Preserve other applications · Review throughout**

The owner reported removing iCUE, Synapse and Armoury Crate. Preserve the actual present or absent state, shared drivers and startup entries. Never reinstall a utility for comparison. Compare approved inventory before and after.

If a setting briefly changes then reverts, log timing, target and action order. Distinguish another writer from Redline replay or endpoint switching. Pause a competing app only by prior agreement, restore it and rerun separately. Any unrelated change fails isolation.

## Playback and capture

### EQ-01

**Wireless baseline and physical button · Pending · EQ7 · together**

Read [Wireless EQ first](docs/handoffs/05_TEST_AND_VALIDATION.md#wireless-eq-first). The earlier read-only check found wireless endpoints and an enabled parametric preset without a registered playback engine. It did not test sound.

1. Confirm readiness outside calls. Use receiver alone with USB unplugged. Identify playback and matching wireless capture independently. Note EQ, LED preference, bypass, mute and levels. Keep the current defaults.
2. With read-only approval use `check-headset-eq` for playback. Record registration, link, route, status and exit separately. Missing engine before Setup is a baseline. `check-headset-audio` includes capture and needs separate approval.
3. With consent to observe Windows mute, cue two physical presses a few seconds apart. Require original → opposite → original on the intended input, once per press. Record LED separately. No recording or forced changes. Stop before Setup if it fails, changes spontaneously or affects another endpoint.

### EQ-02

**Install the matched regular headset feature · Pending · EQ7 after EQ-01 · installation approval**

1. Check [Builds](#builds). Select only Virtuoso SE in regular Setup. Deselect the other seven choices. Keep security, startup and defaults intact. No automatic launch or restart. Pause if required.
2. Record installer outcome, installed choices, helper and library identity, playback registration and endpoint link separately. Capture boost ships too. Keep it at zero. Do not enable LED control to test EQ. If daily is open use only the permitted standalone diagnostic until the owner agrees to exit via tray.
3. Repeat the button check before playing sound. Installation without an active link leaves EQ unverified. Record disabled enhancements or occupied slots without overriding them. No audio service restart. Use only agreed installer rollback.

### EQ-03

**Prove audible filtering and restoration · Pending · EQ7 then DEV separately · playback approval**

1. After EQ-02 inspect native preset and route in one approved copy **before the first manual save**. Note whether restoration was automatic. Preserve original settings. Use a quiet familiar local sample at comfortable volume.
2. At fixed levels compare bypass → obvious midrange cut → bypass on the same passage. Keep volume safe for the loudest state. Stop on distortion. Record listener observations, route, effect link and bypass state at each transition.
3. Save an approved curve. Reopen and reconnect separately. Require repeatable audible change and automatic restore each time. A graph or Saved! alone cannot pass. Repeat EQ-01's physical check. Restore original preset, bypass and levels.
4. Repeat independently on DEV. Consult [DSP limits](docs/handoffs/05_TEST_AND_VALIDATION.md#offline-eq-limits) for clipping, stale output or switch noise. Record silence, pops and imbalance separately.

### EQ-04

**Separate charging from USB audio · Pending · approved route changes after EQ-03**

Compare receiver alone, charging while wireless, true USB mode with receiver present, both outputs if available, then wireless again. Observe actual audio routing. Leave disabled endpoints disabled and mark that row blocked.

For each state record output, matching capture, label, link, preset, audible bypass difference and physical button behavior. Include tray reconnect and editor reopen. Require the curve on the intended endpoint without forced defaults or stale USB override on radio return. Restore route and levels. Keep LED takeover separate.

### EQ-05

**Presets, imports and Windows Sonic · Pending · DEV**

Compare flat, Virtuoso parametric, fixed-band and gentle presets. Import a known supported text fixture with preamp, peaking and shelf filters. Compare every active filter, preamp, graph and saved selection after restart. Exercise ten-filter limit, unsupported and malformed inputs in fixtures. Require clear refusal without partial replacement.

After EQ-03 compare the same preset in stereo and an active spatial title using Sonic only where available and approved. Record actual spatial state and endpoint. Check for bypass, clipping, dropouts or double processing. Stereo alone leaves spatial compatibility pending. Restore spatial state and EQ. Leave mute, boost, app notifications and device voice prompts alone.

### EQ-06

**Speech, silence and capture boost · Pending · separate recording approval outside calls**

1. Agree on a private short recording, destination and disposal. Pin the intended mic. Keep phrase, distance and Windows volume constant. Compare zero boost with a modest agreed nonzero level. Stop on clipping or feedback. Require an audible level change on that mic alone.
2. Physically mute and unmute at each setting. Compare actual silence and returning speech against Windows state, with editor open, in tray, exited and after wireless reconnect. USB requires separate consent. Watch for spontaneous mute, missed second press or unintended unmute.
3. Restore boost, levels and agreed mute state. Keep recordings out of Git. Report LED, endpoint flag and speech separately. A flag alone leaves recording verification pending.

## RAM and protected startup

### RAM-01

**Prove standard mode stays local · Pending · DEV or portable with RAM startup off**

Use [RAM tests](docs/modules/ram/TESTS.md). Confirm four editable slots of six points, all 24 initially selected, including empty slots. Distinguish known occupancy from unavailable inventory. A late scan must preserve edits.

1. At 67%, 100% and 125% layout scales where available select two on DIMM 1. Reverse Ctrl-drag four on DIMM 4, then shrink that same rectangle to two. Expect six during the first extent and four on release, retaining the original two. Check Ctrl-click, Shift alone replacing the selection, canceled drag and late release.
2. Assign distinct colors to all 24 positions. Vary brightness and cancel a wheel edit. **Save preset**, reopen and compare every value, including empty slots. Local success must not claim a hardware update. Require no elevation, enrollment, device write or new service. Physical output belongs to RAM-04.

### RAM-02

**Check one-approval enrollment · Pending · FULL · isolated administrator installation**

Use [the enrollment gates](docs/audits/19-admin-ram-startup.md#offline-verification-and-remaining-gates) with a supported AMD configuration, signed-in administrator and trusted disposable settings. Use separate clean snapshots with no driver and with a valid shared installation. Never remove a driver to produce a test.

1. Confirm the choice starts unchecked, requires RAM and is unavailable in unsupported packages. With separate consent select RAM and Enable RAM startup. Count and identify prompts. Expect one Setup approval. Require the absent signed prerequisite only on this path. Existing driver files, registration and permissions stay intact.
2. Restart if required and approved. Otherwise test sign-out and sign-in. Count one resident Redline tray process for that account, no competing normal launch, no Redline service or sign-in prompt. Verify the protected copy via that tray instance, including distinct active settings, saved presets and trusted macros. Compare original files.
3. Repeat next sign-in and a new-account case in isolation. Task registration alone is insufficient. Before teardown disable through the protected instance as in RAM-03.

### RAM-03

**Protected settings, failures and removal · Pending · fixtures then disposable FULL**

Compare task, marker, protected files, ordinary startup and driver state after each attempt. See [administrator lifecycle](docs/audits/19-admin-ram-startup.md).

- Enroll later through Settings on an eligible install with the driver present. Check one separate approval, Documents and fallback stores, trusted macro assignments and distinct presets. Reinstall after protected edits. Require no reimport that overwrites them.
- Use fixtures for missing or partial prerequisites, uninstall-only records, refused elevation, blocked scripts, alternate account, duplicate startup, untrusted writable paths, partial failure and restart-required responses. Expect refusal or explicit pending status without fallback privilege changes, unrelated overwrite, repeated prompts or orphaned active startup. Inspect residual state before recovery.
- With permission use Disable RAM startup in the protected session and exit. Verify task and marker removed, profiles and driver preserved and normal startup off until deliberately enabled. MSI removal alone does not remove the per-account task. Repair and unchecked installs must not silently enroll or disable an existing registration.

### RAM-04

**Prove four-stick live preview and persistence · Pending · after RAM-02 · separate physical approval**

1. Verify controller compatibility, driver readiness and slot identities first. Never guess addresses or probe unrelated devices. Stop on unexpected identity, busy bus, rejected transaction or partial update. Record slot and step. Exercise refusal and recovery in simulation.
2. Observe one point per populated slot, then contrasting center and ends, then uniform red → blue → green across all four. Check for stale centers, dim segments, mismatched ends or changes on another stick. Compare six logical positions per slot. Note physically indistinguishable points.
3. Move the wheel and brightness before saving in the protected tray session. Require prompt live changes, last edit winning after a rapid sweep, Cancel restoring the prior frame and Save and apply surviving reopen. Verify cold sign-in separately when approved. Record disk persistence and physical replay independently. Restore approved colors. Check no extra prompts or processes. Repeat tray, hotkeys, audio and cooling regressions only within their separate permissions.

## Mouse and mousepad

### DPI-01

**Intermittent typing and slider drift · Pending · desktop edits only**

Read [DPI typing](docs/handoffs/05_TEST_AND_VALIDATION.md#dpi-typing-regression) and [mouse tests](docs/modules/mouse/TESTS.md). Click center and painted border on each visible field. Ctrl+A and type 1234. Check caret, selection, first digit and final value. The thumb belongs about 7.13% along the usable 100–16,000 track. Check endpoints, midpoint, pointer tracking, Shift-drag at one DPI per pixel and one-step arrow keys.

Pause during a partial edit through a refresh. Resize, change tabs, return from tray and retest. Try a harmless digit and Ctrl+A binding inside and outside the editor. Require normal typing in focus and restored hotkeys on blur. Distinguish missing focus, lost input, stale thumb and later reset. Log row, scale and order, never global keystrokes. Stop before Save or onboard actions.

### DPI-02

**Stage count, active highlight and async save · Pending · check existing onboard pair first**

Give all five stages distinct values. Try 5 → 3 → 1 → 2 → 4 → 5 with the last slot initially active. Require exactly the selected number of rows and choices, a valid active slot, retained hidden values and equal axes. Cycle both directions across boundaries. One stage stays put. Check draft numbers survive stage changes.

An existing verified DPI-only pair can make Save update firmware stages. Without memory approval stop at draft checks if a pair exists. With the approved configuration save a known number, verify readback and reopen. Edit again while waiting and separately switch tabs. Only the unchanged matching draft gets **Saved!** for two seconds. Require responsive editing and distinct reporting of disk success versus failed apply. Restore original settings. Simulate stale replies and mid-write disconnects only in fixtures.

### DPI-03

**Software bindings versus physical replacement · Partial · separate memory gate**

1. In a harmless window inspect detected inputs for the two buttons behind the wheel. Test the permitted software assignment once per activation. Ordinary listeners can retain the original action. Check active red name, selector and Hot Keys value, primary-display notification, rapid changes, timeout and tray operation.
2. Only with explicit onboard consent, supported identity, matching readable backup and agreed restore, test the DPI-only pair. Check both directions, reduced count, wrap, stage readback and absence of the prior action. Test other wheel or side replacements separately.
3. Use the approved restore path and verify original mappings and stages. Stop on identity, backup or readback failure and preserve recovery material. Do not attempt a second write. Corruption and rollback failures belong in simulation.

### MSE-01

**Mouse map and pad isolation · Pending · mouse and firefly**

Inspect top, 2-, 7- and 12-button maps at compact and wide sizes. Match targets, leader lines and assignment panel to physical buttons. Review thumb numbers, right rest, shared silhouette, lit logo and wheel tint. Identify buttons individually. Switch the four software profiles, save a harmless shortcut, reopen and verify one intended action per press.

Use contrasting Mouse and Mousepad colors. Preview and cancel independently. Save, reopen and reconnect one approved external device at a time. Verify late startup replay, accurate status, no tint leak and preservation of the other device. Distinguish unavailable hardware from a failed save. Restore colors and bindings. See [pad tests](docs/modules/firefly/TESTS.md).

## Desktop and settings

### UI-01

**Navigation and responsive layout · Pending · owner visual review before device writes**

Traverse System (Mobo Lighting, Pump Lighting, RAM Lighting, Cooling), Keyboard, Mouse (DPI, Hot Keys, Lighting, Mousepad), Headset, Macros and Settings including Game Profiles. Cover every visible tab and a missing-module layout. Check first highlight, stable origin, title accents, sharp edges, readable contrast and no black rectangles. Inspect title, taskbar, tray and battery icons.

Compare minimum supported client size, 720×552 and 860×540 where attainable, default, wide, tall, maximized and restored at normal and increased scaling. Record actual size if clamped. Drag corners slowly then quickly, across displays where available. Inspect motherboard cards, keyboard footer, mouse maps, headset tabs and Cooling graph as readings change. Look for clipping, blank frames, overlap, lag or displaced text.

For each defect capture page, dimensions, scale, input method, first bad transition and whether it recovers on release. Use sanitized crops with permission. Check hit areas, tab order, keyboard focus and disabled controls. Defer gated actions.

### UI-02

**Color controls, live drafts and save feedback · Pending · previews may write**

Apply [shared save rules](docs/handoffs/05_TEST_AND_VALIDATION.md#shared-save-and-apply-and-cooling-focus). Compare Choose color at equal scale across pages including headset and compact motherboard. Use the 140×46 logical design reference. Compare swatch, label and hit area. Enter `#3366CC` and RGB 51, 102, 204. Check wheel, brightness, reopened color and Cancel. Exercise invalid input, quick changes and delayed preview.

Record screen preview, supported live preview, disk save and hardware result separately per page. Preview alone must not persist. Cancel restores the draft and any authorized live preview. Check one primary footer, **Saved!** for two seconds on unchanged successful saves, no popup or stale success after new edits or tab change, and clear validation or storage errors. Standard RAM uses **Save preset**. Check other categories untouched and reopen. Headset brightness applies on save.

### DATA-01

**Preset creation, category boundaries and import · Pending · synthetic stores only**

1. Use a fresh store, legacy whole-profile backup and partial set. Confirm automatic creation under Documents/Redline/Presets or Local AppData fallback. With approved diagnostics check active root via `check-storage`. Remove one of 18 categories at a time only in disposable copies. Require correct seeding without modifying existing bytes. Test blocked storage and unreadable preferences.
2. Set distinct active and saved values. Test Save Profile confirmation, Load Profile review, Cancel, leaving Settings and approved Load settings. Alter one file after preview and require fresh review. Import one category and compare others byte-for-byte. No accidental activation of shortcuts, headset control or hardware from preview or Cancel.
3. Try legacy, malformed, oversized and unrelated damaged presets. Require category-specific errors and recoverable originals. Keep imported macros inert during review. Protected transfers belong to RAM-03.

### DATA-02

**History, recovery and privacy · Partial · simulated interruptions only**

Starting with a valid preset make four distinct changes. Require the latest current and only three previous valid versions in order with `1-` newest. Unchanged categories must not churn. The local logo permission is excluded from rotating history. Review, cancel, then restore a known version and save the page.

Follow [interrupted save coverage](docs/handoffs/05_TEST_AND_VALIDATION.md#interrupted-profile-saves). In fixtures interrupt before, between and after multi-file changes. Include creation, removal, conflict, invalid record, busy storage, incomplete rollback and retry. Require preserved unrelated files and no partial success. Do not infer power-loss durability. Test Logs and Export report with synthetic sensitive markers. Inspect output for leaked paths, IDs, pairing information or personal text before sharing even a snippet.

### TRAY-01

**Close, reopen, exit and ordinary startup · Pending · sign-in separately approved**

With Close to Tray on, repeatedly close and reopen including on another display. Check one icon, restored pages, continued permitted hotkeys and cooling, no duplicate session or unintended color dialog. Exit via tray and verify the process ends cleanly. With the option off confirm normal close exits.

Simulate unavailable tray registration in a fixture. The [window close handler](src/window.rs) should show an error and leave the editor usable with active work preserved. Retry once the tray is available. Never kill the Windows shell. Test ordinary Launch at startup enabled and disabled on separate approved sign-ins. Verify requested behavior, unchanged vendor entries and no competing protected startup. Restore baseline.

## Device isolation and inputs

### MOD-01

**Review the eight module boundaries · Partial · real installed combinations pending**

Read [module safety](docs/handoffs/08_MODULE_SAFETY.md) and [catalog](hardware/catalog.txt). For each of `aura`, `pump`, `ram`, `cooling`, `keyboard`, `mouse`, `firefly` and `headset` record feature, marker, required DLLs, role, page visibility, sibling behavior, startup replay and cleanup. Compare full, minimal, each alone, each omitted and repaired. Record installed size. Simulate wrong roles, missing or incompatible DLLs and short responses in fixtures.

Pump alone needs Commander transport without authorizing fan changes. Cooling alone must work without AIO. Omitting Aura must leave other System pages usable. Test empty parents. Rejected roles cannot receive device opens, callbacks or saved writes. A transport dependency is not a selected page. Repaired modules should recover settings without resetting siblings. Compare [simulated isolation](docs/handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks) against actual installs.

### MOD-02

**Late devices and cross-module failures · Pending · fixtures then approved targets**

For each selected module assign a unique saved setting. Exercise absent at launch, first arrival, reconnect while open, reconnect in tray and full exit. Trace discovery → eligibility → replay → acknowledgement → cleanup. In fixtures test ambiguous identity, rapid notifications, stale completion after editor destruction and edits during replay.

Require the latest intended setting on the right target without manual refresh, duplicate workers, unauthorized effects, stale overwrites or endless retries. Confirm UI-only resources release while background functions remain. Keep internal RAM, board and cooling removal simulated. Live reconnects only for approved removable devices. Record one row per module and transition.

### KEY-01

**Keyboard geometry, local profiles and physical keys · Pending**

Test gutter drags from four corners, individual keys, selection in each direction, Ctrl additions, resize and cancel. Include wide keys, Profile, number pad and bottom toolbar. Check labels, hit areas, selection counts and local profile squares at compact and large sizes. Apply a uniform draft and distinct keys. Verify preview, Cancel, save, reopen and isolation of three local layouts. Compare each selected physical location and an unchanged neighbor.

Separately approve **Use onboard lighting** and the physical Profile key for existing slots. Check desktop override stops and previous state can return. **New keyboard memory writes remain blocked** until identity, backup, readback and recovery are demonstrated. See [keyboard tests](docs/modules/keyboard/TESTS.md).

### AUTO-01

**Macro sequencing, cancellation and input release · Pending · harmless editor only**

Start with an empty disposable list. Add, rename and delete multiple macros. Edit and reorder steps. Record only in a blank test window without private text. Stop with Esc or Stop. Check separate press and release, mouse events, text, zero and a clearly distinguishable millisecond delay. Compare event order and timing against the saved draft after reopen.

Check a single key and a mouse trigger, one-shot and hold-to-repeat. Verify emergency shortcut registration before repeat tests. Use Ctrl+Shift+F12 when available. Require trigger release or cancellation midway to release held inputs exactly once and stop queued playback. Simulate conflicts, stuck inputs and focus loss before desktop tests. Never replay unknown imported actions or target a shell, chat, game or password field.

### AUTO-02

**Game rules and desktop restoration · Pending · two harmless test programs**

Pick running program A from the list. Assign a unique enabled DPI, light color, mouse mapping and scoped harmless macro. Close A and check its rule remains editable. Give B different values. Exercise desktop → A → B → A → desktop, rapid switching, focus loss and exit while active.

Check macro availability only in scope, active stage and button profile, tint, and exact desktop restoration. Compare a new edit against delayed results in fixtures. Cooling keeps its own plan. Report focus detection separately from device effects. Remove only disposable rules and confirm test shortcuts are released.

### AURA-01

**Runtime zone isolation and occupancy · Partial · logo and header 3 previously observed**

Use [Aura tests](docs/modules/aura/TESTS.md). Confirm slot 0 for logo and 4–6 for headers 1–3. Check Connected only on positive occupancy. An active strip previously reported Unknown. Keep Unknown editable. Successful color delivery does not establish detection.

With permission test one enabled zone at a time using distinct colors. Observe logo, target and all visible neighbors during preview, Cancel, Save and reopen. Check saved count and brightness. Require disabled zones unchanged and no controller memory save. Mark headers 1 and 2 blocked without physical strips. Never move cables for this test. Pre-Windows behavior belongs to [BOOT-01](#boot-01).

## Cooling and pump

### COOL-01

**Saved 35% after cold power-on · Partial · Restart passed earlier, full shutdown pending · first in order · together**

Use [Commander tests](docs/modules/cooling/TESTS.md). Require an existing compatible 35% software plan, one eligible controller, normal sign-in path, healthy telemetry and agreed firmware fallback. Never create the plan to manufacture a pass. Only with approval have the owner save work, perform a full shutdown and power back on. Distinguish Restart, hybrid startup and full shutdown. Leave Fast Startup settings unchanged. With Fast Startup on, a normal Shut down gives a hybrid startup. Hold Shift while choosing Shut down for a full shutdown.

Log new boot, sign-in, process start, discovery, first acknowledged plan, actual fan response, pump RPM and coolant before opening Cooling or manually applying. Require matching settings, automatic application when safe and no duplicate controller session. A safety floor may override duty. Record it. Do not expect 35% before Windows. Keep Restart separate. A saved number alone cannot pass.

Earlier evidence, not a pass: logs from ten boots between 2026-12-24 and 2027-01-01 on older builds show the plan acknowledged each time. Seven were hybrid startups. The other three were not confirmed as full shutdowns, and actual fan response was not recorded. Windows launched Redline 32 to 36 seconds after sign-in. Fans and lights were logged about 2 to 3 seconds later.

### COOL-02

**Control, protection and firmware return · Deferred · fixed RPM and custom curves supervised**

Open Cooling and require automatic live readings, distinct pump and coolant, six fan positions where present, a minute of rolling history and honest missing values. Click and tab into Fixed %, check caret, Ctrl+A, resize and Preview versus Live. Pump must never be a fan target.

With pre-agreed conservative plan and recovery check one intended fan at a time. Compare baseline, command, acknowledged duty, stabilized RPM and unchanged pump behavior for fixed percentage, fixed RPM and custom curve separately. Verify continued tray control. **Use firmware** should end software control for this run. Check handback and agree on next sign-in behavior.

Simulate stalls, stale or invalid readings, thermal floor, zero-speed constraints, loss of communication and failed handback only in fixtures. Do not heat the machine or disable cooling. On abnormal readings stop, use agreed firmware return where available and report unconfirmed handback immediately.

### PUMP-01

**AIO lighting sharing Commander · Partial · frame acknowledged, physical mapping deferred**

Use [AIO tests](docs/modules/pump/TESTS.md). Check all detected points visible and initially selected, quick groups and drag selection. With approval compare a pump frame during active cooling against fan lighting, fan duty, pump RPM and coolant baseline. Check reopen, sign-in replay and firmware return separately. Expect one transport owner and no fan RGB or speed takeover. If surrounding lighting cannot be preserved, require safe refusal.

Only if requested later check center, inner ring, outer ring and each of eight extra addresses individually. Record logical index, physical location or not visible, duplicates, skips and direction. Acknowledgement alone cannot prove the physical map. Stop if unrelated lights change. Restore saved pump colors and agreed fan state.

## Installation and removal

### SET-01

**One-run regular installation · Pending · disposable Windows first, supported AMD machine separately**

This full-package test is separate from EQ7 headset-only Setup. Use [release safeguards](docs/handoffs/05_TEST_AND_VALIDATION.md#release-safeguards). Record the chosen hardware, initial shared driver state, endpoint availability and permissions. Run only the agreed Setup with the wireless headset connected. Test RAM opt-in as a separate RAM-02 branch. On an unchecked clean installation require no shared driver added.

1. Compare selected features before and after elevation. Verify the Start shortcut and actual host path after any agreed required restart. Check installation, playback and boost registration, active links and audible processing as independent results. Setup can succeed without attaching.
2. In an authorized normal user terminal the installed `check-ram-driver` should explain administrator sign-in without accessing the driver. With separate capture consent `check-headset-audio` should report both effects registered and linked on available, eligible endpoints. Verify actual RAM with RAM-04 in the eligible session and microphone behavior with EQ-06. Record one-run pass only after its required behavior passes.
3. Repeat with headset absent. Registration should complete. When connected later, check approved **Save and apply** can attach. Simulate occupied slots, mismatched helper and damaged registrations safely. Require unrelated effects, vendor startup and shared driver ownership preserved.

### SET-02

**Install lifecycle and account boundaries · Pending · disposable snapshots**

Follow [deferred setup checks](docs/audits/15-astra.md#deferred-acceptance). Run clean, upgrade, repair, feature removal, re-add and uninstall on separate documented snapshots. Include standard, elevated and different-user scenarios. Check intended desktop writer identity, Local Service read access, denial to other writers and bypass on unavailable or unsafe state. Keep sensitive identities private.

- RAM-only with startup unchecked must include `ram.module` and `RedlineRam.dll`. Reopen 24 colors. Remove the feature and confirm page and payload absent. Restore it and verify colors survived. No new driver or Redline service.
- Compare module choices, audio helper version, owned links, shortcut target, profiles and startup after upgrade and repair. Preserve unrelated effects and previously owned shared installations. Reject mismatched artifacts. Use RAM-03 before uninstall where applicable.
- After removal verify installer-owned files and bindings gone, unrelated audio working, physical button functional, saved profiles preserved and shared drivers unchanged. Record restart-pending cleanup separately. Do not remove leftovers manually to claim a pass.

### SET-03

**Portable parity and isolation · Pending · matched full ZIP**

Compare the archive with the inspected release EXE and eight current DLLs. Extract only into an isolated folder with a disposable settings environment. Confirm launch is approved because it can replay settings. Compare available pages and startup behavior to equivalent installed selections. Confirm no silent registration, installer action or elevated RAM session. Capture exact limitations from unavailable drivers and audio engines. Check editor, local saves, tray, reopen and exit. Confirm no resident copy or unwanted startup change remains.

### PRIV-01

**Private playback engine and policy · Deferred · separate disposable environment**

Read [private audio acceptance](docs/archive/PROJECT_HANDOFF.md#private-audio-installer-validation). Only after regular testing use a specifically approved local private package. Keep private dependencies out of Git. Test install, upgrade, repair, remove, absent headset, occupied slots and existing Equalizer APO separately. Verify no bundled upstream editor, incorrect endpoint takeover or loss of another registration. Check that the fresh private engine starts bypassed and requires an explicit save.

Windows unsigned-effects policy is a separate decision. Do not change it without specific approval. Verify unchecked default, previously enabled, explicitly disabled and previously absent states in isolated snapshots. Cleanup may remove only an unchanged installer-owned setting. Compare protection and other effects before and after. Repeat EQ-03 through EQ-06 on this exact engine with each permission. Never transfer a pass from the regular installer.

## Background performance

### PERF-01

**Measure real resource use · Pending · approved isolated desktop**

Record candidate, OS, enabled devices, screen scale, power mode, background programs, active polling and enabled shortcuts. Compare equivalent loads. Suggested repeatable sample for each condition is 30 seconds to settle then 60 seconds at five-second intervals, repeated three times. Record actual intervals and interruptions. Avoid input monitoring or intrusive tracing.

1. Time launch to first interactive frame separately from time to live device data. Measure idle editor, busy Cooling graph, rapid tab changes, close to tray, steady tray, ten reopen cycles and final Exit. Report first launch separately from warm launches.
2. Record process count, private bytes, working set, CPU time delta over elapsed time, handles, GDI and USER objects, median, peak and remaining change. State units and CPU normalization. Check hotkeys, macros and necessary controller sessions survive tray close. Verify no retained editor or duplicate background loops.
3. Compare settled baselines under matching conditions. A forced working-set trim alone cannot prove release. Investigate monotonic growth, repeated redraws, rising idle CPU, missing input or degraded responsiveness. Record raw trends before setting a performance threshold. [Editor fixture results](docs/handoffs/05_TEST_AND_VALIDATION.md#editor-resource-check) do not establish real tray memory.

## Headset controls and recovery

### MIC-01

**Physical mute through transport changes · Partial · USB or DEV, outside calls**

Review [USB evidence](docs/handoffs/05_TEST_AND_VALIDATION.md#usb-mic-led) and [headset tests](docs/modules/headset/TESTS.md). The isolated wired run observed red → dark → red and Windows muted → active → muted. No speech was recorded. The old seven-second remute belonged to a timed harness. A spontaneous mute in normal use is a separate failure.

1. Start muted. With logo control off save Hide active mic LED once. Keep battery gauge and voice prompts off for one run. Launch with the headset available and separately with it off, then connect in tray. Verify the saved preference, actual active status and no unsolicited unmute. A checked box stuck at Connecting is not a pass.
2. Keep the receiver attached. Compare wireless, charging, USB mode with data cable, then wireless with the cable attached. Repeat in tray and after clean exit and reopen. Disabled USB mic must leave firmware in charge. Never enable it just for a pass. Observe both Windows inputs. Only the active route handles a press.
3. Cue two physical presses. Require one change per press, red muted, dark active with hide enabled and no delayed flip. Uncheck and save while disconnected, reconnect and reopen. With both permissions off verify firmware control. Imported ordinary settings must not silently opt in. A full restore introducing control should disclose it. Confirm actual speech separately under EQ-06.

### MIC-02

**Recovery and safe handback · Partial · interrupted wired recovery pending**

First simulate late replies, status loss, repeated failed starts, opt-out, disconnect and reconnect storms. Verify no worker resumes after opt-out. A failed battery read cannot count as positive disconnect. After the retry limit a paused session needs genuine disconnect evidence or deliberate rearming. Check a physical press during a slow save wins over old state. Check ordinary Exit returns firmware control.

With approval outside calls, check the protective mute. Start unmuted on wireless with mic control active. Turn the headset off for 30 seconds, then on. Expect Windows muted while off and active within about 15 seconds of reconnecting. Repeat after muting first and expect it to stay muted. Repeat once more and press mute right after power-on. Record the result and the `mic-light` log lines.

Any live interruption needs its own approval outside calls and the [isolated recovery protocol](docs/handoffs/05_TEST_AND_VALIDATION.md#live-interrupted-session-test). Never kill the owner's process or reuse its receipt. The wireless harness proves only wireless behavior. Record child and parent outcome, receipt cleanup, Windows state and firmware button behavior. Keep wired interruption blocked until a separately reviewed matching procedure exists. If handback is uncertain stop and verify both mic endpoints with the owner before a call.

### LOGO-01

**Shared static earcup lighting · Pending · DEV only · separate profile**

Follow [earcup checks](docs/handoffs/05_TEST_AND_VALIDATION.md#static-earcup-development-checks). Compare Device and Lighting draft, both physical logos, wheel and brightness, Cancel, Save and apply, reopen and reconnect. Check the same static color on both sides. Brightness preview is distinct from sending it on save. Do not expect animations or independent colors.

| Control logos and mute button | Hide active mic LED | Expected button owner | Active mic light |
|---|---|---|---|
| Off | Off | Firmware, custom color stays a preset | Green |
| On | Off | Redline, logos controlled | Green |
| Off | On | Redline for hidden active light | Dark |
| On | On | Redline for both | Dark |

Require red while muted and one physical toggle each time. Repeat wireless and USB separately. A color-only save must never grant control. Turn both choices off and save on their respective pages to test handback. Restore the agreed preference. Do not move this profile into legacy builds as a compatibility experiment.

### BAT-01

**Gauge, sleep, brightness and alert behavior · Pending**

Enable the wireless battery gauge on an approved session. Compare connection, battery reading, hover percent, low-level colors, charging bolt and red terminal outline against Device. Check off, disconnect, stale reading, reconnect, opt-out and shell recovery. Require one current icon while eligible and none left after exit. Use fixtures for low levels and unavailable values, never drain the headset deliberately.

Check supported polling status or honest unavailable text. Toggle Sleep mode without changing the saved timeout or showing a minutes field. Check firmware brightness separately from software color. Verify connection and low-battery alerts respect the preference, avoid duplicates and do not claim device voice-prompt control without evidence. Restore previous choices.

### LINK-01

**Receiver health pending · new pairing blocked**

With separate read-only permission use `check-receiver` to verify the existing link. Record only presence, identity match and result. Never publish pairing or serial data. A responding receiver does not establish safe pairing. Keep the current association intact. No unpair, reset, pairing experiments or raw reports until a reviewed protocol, tested recovery route and explicit owner decision exist.

## Pre-Windows motherboard lighting

### BOOT-01

**Temporary static color trial · Pending · isolated DEV only**

Read [the entire boot protocol](docs/handoffs/05_TEST_AND_VALIDATION.md#static-motherboard-boot-trial). Leave Aura On and preserve local markers. Earlier automatic dark boot stayed dark while powered down but returned to rainbow on boot and Restart. A one-time Off success does not demonstrate static color persistence. Windows cannot run Redline during POST.

1. Schedule separately from audio and cooling. Obtain explicit live color and restart approval. Owner saves work and exits every Redline copy. Confirm matching candidate, accessible ordinary profile, saved logo and header 3 colors, nonzero strip count and visible brightness. No BIOS edits or protected-profile substitution.
2. Only under that protocol use `preview-aura-boot` for a temporary frame. Record exit code, both colors and other headers unchanged. Leave direct RGB off. Stop on failure. Owner performs Restart. For a second separately approved run repeat the preview before full shutdown and cold power-on.
3. For each zone record the following observations independently. Mark an unseen phase unknown. Require observed target colors before Windows to claim pre-Windows success. Sign-in replay and dark shutdown are separate outcomes.

| Run | Immediately after preview | Powered down | POST | BIOS if observed | Windows loading | After sign-in |
|---|---|---|---|---|---|---|
| Restart, logo and header 3 | ___ | N/A | ___ | ___ | ___ | ___ |
| Full shutdown and power-on, logo and header 3 | ___ | ___ | ___ | ___ | ___ | ___ |

### BOOT-02

**Optional exit handoff · Blocked until BOOT-01 succeeds and owner opts in**

Require the exact successful preview, same controller and colors, and separate local opt-in. Repeat Restart and cold power-on using normal runtime lighting and the approved candidate still running. Observe both zones through BOOT-01 phases. Verify in fixtures that canceled shutdown, sign-out, busy hardware and omitted module skip handoff. The exit worker has a limited time budget. No expectation after abrupt power loss.

If rainbow returns, record when. Do not escalate to persistent writes. A controller-wide settings commit has no guaranteed undo or reliable readback. It remains outside this plan even on failure. No automatic retry, shutdown-bank writes or marker deletion. Local handoff removal affects future behavior only. Keep preview, commit and lock records private.

## Release review

### REL-01

**Reproduce offline evidence on the exact candidate · Review for every new release**

1. Review changed paths, ownership, serialized compatibility, privilege boundaries, input validation, timeout, stale work and cleanup paths. Trace each defect to one reproducer, one regression check, and its sibling module or missing-device case. Inspect [offline validation](docs/handoffs/05_TEST_AND_VALIDATION.md#offline-validation) before using `.\verify-offline.ps1` for permitted isolated code validation. Confirm each intended test actually ran. Never run all ignored tests.
2. As a historical comparison [the baseline](PROJECT_STATUS.md#5-automated-testing) recorded 394 passed and 12 ignored in the normal run, two separately passed, 297 isolation cases including 256 combinations, strict lint and two standalone example tests. Record current counts, filters, exclusions and reasons. No requirement to reproduce stale totals by suppressing new tests.
3. For a separately authorized isolated package build, inspect [installer evidence](docs/audits/16-offline-hardening.md#10-offline-readiness-and-boot-trial). Compare full and both fallback variants, catalog, markers, audio actions, missing prerequisite, feature propagation and portable hashes. Historical results were 23/23 full and 19/19 each fallback plus 96 simulated combinations for full packages. Use `-RequireRamStartup` only where supported, never on EQ7. Keep PRIVATE out of the public package.
4. Verify rejection of wrong payloads, registration metadata, helpers and driver arguments. Verify Setup prepares protected audio state before attachment and cannot import untrusted presets while elevated. Package contents do not prove installation, sound, physical effects or crash recovery. Run documentation checks after updating evidence.

### REL-02

**Go or hold decision · Blocked until candidate review and owner approval**

Compare each in-scope acceptance item to the exact build and case results. Re-run regressions for changes since the last reviewed candidate. Installation, control, persistence and recovery need separate evidence. Identify unsupported environments, untested hardware, deferred features and owner-accepted exclusions explicitly. Keep sleep/wake, new keyboard memory writes, Commander firmware programming, native pairing and permanent Aura changes outside normal acceptance. The dedicated RGB driver is a simulation.

Hold for unresolved unsafe mute behavior, missing thermal protection, privileged path errors, wrong-target writes, profile loss, failed recovery or unexplained artifact changes. Summarize remaining issues, verified hashes and rollback plan. A passed report grants no permission to promote, publish or merge. Only promote the exact approved files after a full tray exit and separate request. Never rebuild during promotion. Keep `opus` as working branch and `main` unchanged without explicit approval.

## Results

Use one line per case, variant, device, route or boot path. For mixed outcomes split the rows. **PASS** requires all observed criteria for that row. **FAIL** means a reproduced mismatch. **BLOCKED** names the missing prerequisite. **NOT RUN** means there is no evidence. **DEFERRED** records an intentional pause. **N/A** needs a reason tied to that specific configuration. No averaging or converting skips to passes.

```text
Run ID / date with time zone / case / subcase / outcome
Source revision / local changes / EXE and package hashes / selected modules
Windows build / account mode / route / scale / client size where relevant
Agreed scope / excluded actions / baseline / recovery copy verified
Exact steps / input / repetitions / timing / expected / observed
Evidence type (fixture, inspection, Windows state, physical observation, listening)
Sanitized evidence reference / owner confirmation / reproducibility
Cleanup completed / residual changes / unresolved risk / next smallest action
```

- For a failure preserve the shortest reproduction, first bad transition, impact, last known good version and nearby source symbol. Separate confirmed behavior from a hypothesis. For fixes add a failing offline fixture first when possible. Rerun the original case, a negative case and an unaffected neighbor. Do not mark a live regression fixed solely from a fixture.
- Add concise dated results under the corresponding [acceptance item](ACCEPTANCE.md) or link a sanitized audit for a larger run. Keep the box open until all required subcases pass. Update [status](PROJECT_STATUS.md), the affected module handoff and the relevant validation procedure when facts change. Retain older build-specific observations. Never renumber IDs after a pass.
- For documentation changes run `.\docs\check.ps1` and `git diff --check`. Verify open items still link to relevant cases and each case can be retrieved independently. A documentation check cannot verify runtime behavior.

## Agent prompts

**Offline review**

> Read AGENTS.md and only the Safety, Builds, DPI-01 and Results sections of TESTING.md plus the mouse module's TESTS.md. Verify the current source path for focus and delayed refresh. Identify covered and missing scenarios. Report exact evidence and one next step. No app, installer, hardware, settings or published build changes.

**Plan a supervised session**

> Prepare EQ-01 only. Compare the package requirements with the wireless protocol. List the exact evidence we need, owner cue, abort condition and rollback boundary. Wait for explicit readiness before any device observation. Do not install, record, play audio, change mute or continue into EQ-02.

**Resume after interruption**

> Read the last result for the supplied ID. Verify the matching revision, artifact, unresolved state and permission scope. Do not repeat a write to discover whether it completed. Report confirmed facts, unknowns and one safe next action. Leave builds, devices and settings alone unless freshly authorized.
