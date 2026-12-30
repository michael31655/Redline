# Administrator sign-in and RAM lighting

## Decision

The owner requested an optional elevated sign-in task and an in-process
PawnIO transport after reviewing the limits of normal driver access.
This supersedes the previous blanket block on shared-bus code. It does
not authorize installation or a hardware test. Keep the daily EXE, beta,
vendor software, driver registration, permissions and startup untouched.

Standard startup and the ZIP remain local RAM editors. Neither Setup nor
the ZIP installs a driver or registers a task. The separate RGB-only
driver core remains a simulation. PawnIO can access a shared bus.
Redline's checks narrow what Redline requests. They cannot enforce
exclusive access or prevent another tool from interfering.

## Future deployment, only after approval

1. Review the installed build and the account. Require an administrator
   account with UAC enabled, an installed signed PawnIO driver and a
   reviewed x64 Redline install with the matching RAM feature. Use the
   new EXE and DLLs together. Never point a privileged task at a portable
   folder, developer build or editable script. Check which product owns
   the driver. Do not install over it, adjust its ACL or modify Flydigi.
2. After separate consent, exit other copies. Turn off the ordinary
   Redline startup option first. Setup rejects conflicting Run values
   and existing task names. Check for unrelated startup shortcuts manually.
3. Review `admin-startup.ps1`. From the trusted source tree use a single
   approved 64-bit administrator PowerShell session under the intended
   account with `.\admin-startup.ps1 -Action Enable`. No execution policy
   or UAC changes. The script needs the previous signed module at
   `target\portable-driver-cache\SmbusPIIX4.bin` or an identical staged
   copy in the installed Hardware directory. No download or installer
   is invoked. It checks a 42,404-byte image against the pinned SHA-256
   for PawnIO.Modules 0.2.12 and copies verified bytes only. Do not commit
   the cache. See [component provenance](../../PAWNIO-NOTICE.md).
4. The task starts in the tray at this account's interactive sign-in with the highest
   available privileges. It runs only the installed `Redline.exe` with
   `--admin-startup`, ignores a second instance and stores no password.
   The task ACL grants administrators and SYSTEM control. No extra
   resident process or per-frame elevation. This is an opt-in setup
   action. A normal Start menu launch still uses ordinary settings.
   See [Microsoft task security](https://learn.microsoft.com/en-us/windows/win32/taskschd/security-contexts-for-running-tasks)
   and [registration options](https://learn.microsoft.com/en-us/windows/win32/taskschd/taskfolder-registertaskdefinition).
5. The protected profile starts **empty** under
   `Program Files\Redline\AdminProfiles\<account SID>\Redline`. Review and
   recreate trusted settings before relying on startup, especially the
   fan plan, headset and mouse. No automatic migration or merging from
   Documents. Never copy a whole user-writable directory, recovery
   receipts, links or ACLs into this location. The first RAM save creates
   `ram-leds.txt`. A missing RAM file sends no colors at launch.
6. Before uninstall or repair, exit the scheduled copy and run
   `.\admin-startup.ps1 -Action Disable` in the same approved account.
   Removal matches the exact task first. It removes the task and marker,
   preserving profiles, signed module and driver. MSI does not manage
   these optional files. Check leftover files separately. Re-enable the
   ordinary startup option only if requested.

## Security and scope

Setup checks owners and writable permissions on the installed application,
Hardware tree and protected profile tree. Redirected paths are refused.
The desktop validates the elevated token, exact switch, known installation
location, catalog and per-user marker. Runtime DLL search defaults to
System32. No background rewrite of the ordinary Run entry in this mode.
The process redirects its own local data location for headset recovery.
Preset and EQ file pickers, the external EQ writer and the Sound Settings
shell link are unavailable in this mode. Inline input playback checks
the current foreground process and rejects elevated or unknown targets.
Held-key cleanup still releases keys. Focus can change asynchronously.
Treat all protected profiles and macros as privileged input. The whole
UI and selected modules run elevated. This is a larger trust boundary
than a standard desktop. Revalidate installation permissions and binaries
after upgrades. The script checks permissions, not Redline code signatures.

## Lighting path

- Host dispatches op 31 only from the approved mode. The payload is one
  nonempty four-bit slot mask followed by 24 RGB triples. The editor's
  24-bit LED mask never crosses this boundary as a device mask.
- The host checks for known Corsair, Aura, OpenRGB, SignalRGB and OpenLinkHub
  processes before each transfer. Detection or a failed process scan pauses
  the queue. The snapshot cannot guarantee exclusivity.
- The RAM DLL requires four recognized DDR5 RGB slots and the installed
  image and module hash. It serializes transactions with the shared bus
  mutex, checks AMD PCI identity 1022/790B and examines only addresses
  0x18 through 0x1B on ports 0 and 1. Exactly one port must match all
  four and the other must have no matches. No partial discovery.
- Validate runtime protocol 4 and controller information with CRC for all
  four before sending color data. The identity exchange includes selector
  writes. Never treat it as read-only. Each selected stick gets a volatile
  static effect and six RGB values with CRC, readiness checks, settling
  time and a second identity check. No firmware-update exit, flash,
  raw bus API, clock change or automatic recovery write. Restore the
  original port on normal and error returns. A partial send can leave
  different colors on different sticks. Success is protocol completion,
  not optical confirmation.
- The picker queues one active request and one latest frame. Mask union
  preserves affected sticks across edits. Cancel queues the original
  editor frame. A failed transaction drops pending work and pauses
  previews until an explicit Save and apply. Closing waits for the worker.
  A full four-stick transfer includes at least one second of programmed
  waits. Measure real latency before changing timings. The host saves
  the profile first, even if hardware subsequently fails.

## Offline verification and remaining gates

Astra offline results included 340 passing tests, 10 ignored tests, a
separate successful 17-case DLL matrix, clean lint and a checked release.
The simulated task accepted the expected definition and rejected changed
actions, accounts, triggers and privilege settings. The cache hash matched.
The disposable package passed inspection of eight choices, 19 MSI files,
18 source matches, 30 registry rows, published setup and 11 ZIP entries.
No task, live driver, hardware, audio or installation test was run.

Use `.\admin-startup.ps1 -Action VerifyOffline` to test the task policy
with fake objects. It does not contact Task Scheduler, inspect registered
drivers or load a module. The optional hash test reads cached bytes.
Run workspace tests, the isolated module matrix and packaged file checks
in disposable validation directories. Never call valid op 31 or the real
inventory operation in an offline test.

- [ ] In an approved disposable Windows installation, verify task creation,
  wrong-account and writable path rejection, duplicate refusal, sign-in
  without a UAC prompt, one tray process, protected profile ownership,
  exit, removal and upgrade. Verify regular startup remains independent.
- [ ] Separately approve physical testing. Verify controller and driver
  compatibility first. Stop on an unexpected identity or bus error.
  Check one LED on each slot, brightness, Cancel, Save and apply, cold
  sign-in replay, and behavior after a rejected transaction.
- [ ] Verify cooling, wireless EQ, mic recovery, hotkeys, alternate account
  and tray behavior with protected settings. Preserve the working release
  until the owner explicitly approves promotion.
