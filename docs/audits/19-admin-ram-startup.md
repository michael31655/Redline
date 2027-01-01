# Administrator sign-in and RAM lighting

## Decision

The owner requested an optional elevated sign-in task and an in-process
PawnIO transport after reviewing the limits of normal driver access.
This supersedes the previous blanket block on shared-bus code. It does
not authorize installation or a hardware test. Keep the daily EXE, beta,
vendor software, driver registration, permissions and startup untouched.

Standard startup and the ZIP remain local RAM editors. Full Setup can
install a missing driver when opting into the sign-in task. The separate RGB-only
driver core remains a simulation. PawnIO can access a shared bus.
Redline's checks narrow what Redline requests. They cannot enforce
exclusive access or prevent another tool from interfering.

## First setup, only after test approval

1. Use a reviewed x64 full installer on a supported AMD system. If PawnIO
   is absent, Setup can install the signed driver. Keep existing driver
   registrations, permissions and vendor software unchanged. A standard
   user without a linked administrator account cannot use this mode.
2. Save your changes in ordinary Redline and exit other copies. In full
   Setup, select RAM and check **Enable RAM startup**. Only opt in with
   trusted settings and macros. Approve installation with the signed-in
   administrator account. Setup uses that approval for registration.
   The exact prompt count still needs confirmation on Windows.
3. Restart if requested. Otherwise sign out and back in. Use the Redline tray icon to edit
   the protected settings. Subsequent sign-ins should need no prompt.
   Ordinary launches still use the ordinary profile. If you skipped the
   checkbox, **Settings > Enable RAM startup** is available later on an
   eligible installation with PawnIO already installed and requests its
   own Windows approval.
4. Before uninstalling, use **Disable RAM startup** in that session.
   Exit after confirmation. The task and marker are removed. Profiles and
   the existing driver remain. Ordinary launch at startup stays off until
   explicitly re-enabled. MSI does not remove the per-account task.

## Installer consent

- The full WiX bundle offers an unchecked, non-persisted choice. It is
  unavailable without the RAM feature. Neither silent defaults nor a
  repair should enroll the user. Leaving it off does not disable an
  existing registration. The MSI alone cannot enable it.
- The [WiX per-machine step](https://docs.firegiant.com/wix/schema/wxs/exepackage/)
  for startup follows the MSI and optional driver only when both choices
  are set. It uses the same Redline binary in the bundle cache.
  The fixed installer action compares
  the installed executable byte for byte, holds a read lock, and starts
  only the installed provisioning mode. Neither installer mode calls
  runas. A failing step reports a setup failure. Do not use a failed
  installation as evidence that the task or user data was rolled back.
- Provisioning needs a normal interactive desktop and a linked ordinary
  token for the same SID. Different-account consent, missing desktop or
  inability to use the ordinary token stops setup. For a new profile,
  the thread [uses ordinary permissions](https://learn.microsoft.com/en-us/windows/win32/api/securitybaseapi/nf-securitybaseapi-impersonateloggedonuser)
  only during the read. It reverts before publishing the snapshot or
  registering the task. If the protected folder exists, skip the read.
  Settings and Setup share the same checked script and seed path.
- A repeat install may reuse a matching enabled task with its marker
  and protected data. A conflicting task or disabled trigger is a failure.
  The registration belongs to this account. Disable it before uninstall.
  The permanent bundle step does not run an automatic uninstall command.

## One-time transfer

- The standard app captures known runtime settings from its active folder,
  including the Local AppData fallback. It separately parses the 18 saved
  presets so unsaved differences between current and saved values survive.
  Missing preset sections inherit current values. The legacy backup path
  is considered only if there are no section presets.
- A temporary session-local memory mapping carries two bounded snapshots.
  The combined limit is 8 MiB. Only a process ID, length, SHA-256 digest
  and account SID accompany the setup request. No settings payload is
  written to a temporary user file or embedded in the task. The digest
  checks integrity, not the origin or safety of macros.
- The elevated installed EXE verifies the same account, installation path,
  script bytes and transfer contents. Setup runs Windows PowerShell with
  profiles disabled and respects execution policy. The installed EXE
  validates the fields again, stages new files in the protected account
  directory, then publishes the folder by rename. A preexisting protected
  store wins. There is no recurring import. Do not delete that store on
  upgrade, repair or re-enabling. A registration failure after publishing
  may leave a protected snapshot available for the next attempt.
- The transfer includes macros, hotkeys, game profiles, cooling, lighting,
  EQ, tray behavior and mic LED consent. It excludes executables, logs,
  transient mic sessions, hardware recovery records, Windows startup
  entries and unknown files. Complete any pending hardware recovery
  before switching modes. The source profile is left in place.
- Only a matching ordinary Redline Run entry is removed after successful
  registration. Conflicting entries, legacy entries and unmatched tasks stop
  setup. No vendor startup entry is edited. One interactive task uses
  the same SID and the fixed Program Files EXE with `--admin-startup`.
  It ignores duplicate launches and stores no password. Setup uses
  temporary processes. Normal lighting has one resident Redline process.
  See [Microsoft task security](https://learn.microsoft.com/en-us/windows/win32/taskschd/security-contexts-for-running-tasks)
  and [registration options](https://learn.microsoft.com/en-us/windows/win32/taskschd/taskfolder-registertaskdefinition).

## Packaging

Full packaging requires WiX Bal and Util 6.0.2. Supply the Util extension
path via -UtilExtension when using local tools. Stage the verified
42,404-byte SmbusPIIX4.bin, PawnIO.Modules-0.2.12-source.zip and the official
[PawnIO_setup.exe 2.2.0](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0)
in target/portable-driver-cache. No build-time or install-time download.
Packaging checks all three SHA-256 pins and requires a valid namazso.eu
installer signature. A missing asset gives a preset-only package with a
warning. Use -RequireRamStartup on verify-astra.ps1 to reject that fallback
for a full release. The RAM MSI feature contains the startup script,
signed module, source and [notice](../../PAWNIO-NOTICE.md). The driver
installer is a separate embedded bundle step. The ZIP carries none of them.

The chain installs the MSI first. RAM plus explicit Enable RAM startup and
an AuthenticAMD vendor result are required for either remaining step.
The [registry checks](https://docs.firegiant.com/wix/schema/util/registrysearch/)
use HKLM, without device access. The driver step runs only when the
PawnIO service key and both 32-bit and 64-bit PawnIO uninstall keys are
absent. Any existing service, including a vendor installation, is left
alone. Uninstall records without the service disable startup enrollment.
These checks indicate registration, not driver health or compatible RAM.

The driver command uses -install -silent. Never use unrestricted mode.
A 3010 result requests a restart. An install error stops enrollment.
The startup step checks for the service again. Neither uninstall nor
rollback removes the shared driver. A later task failure can leave it
installed. Registration alone never proves physical output.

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

**RAM failure tests.** Simulate interruption at each of 20 transaction
steps and an uninterrupted pass, each with restoration success or failure.
If the original port query fails, make no selection. Otherwise attempt
exactly one restoration, stop on the first failed step and retain both
errors if restoration also fails. Test truncated, oversized and invalid
selection replies plus mismatched preview colors in the hidden editor.
These are simulated results. No valid RAM write request ran.

**Installer recovery update.** The full-package verifier now checks all
96 cases on every invocation using the compiled manifest and generated
theme. The evaluation simulates the known condition subset after exact
string checks. It does not execute the Windows installer. The success and
failure labels must follow enrollment and the ordinary launch button
must have the inverse visibility. Verify prompt count and UI on Windows.

For an interrupted switch, another explicit enable attempt can finish
removing an ordinary Redline entry only after validating the existing
task, protected marker and profile tree. The entry must still be the
installed executable with its exact startup switch and a plain string.
Recheck before removal. Reject different paths, extra arguments, legacy
entries and expandable registry strings. Disable validates the protected
marker before deleting the matching task. Always disable before uninstall.
The simulated registry and task checks leave real Windows settings alone.
Installer recovery build `hardening-a9729cf1` passed the 346-test suite,
17 module fixtures, lint and package checks. Its Setup SHA-256 is
`E64233FB5EBC6C19E767F5763F21857C9D7A61D6F171A1704AC863C99E46DBD5`.

The [latest regular-package verification](16-offline-hardening.md#10-offline-readiness-and-boot-trial)
now compares every MSI source including audio. The following counts are
historical and predate automatic audio verification.

Astra offline results included 346 passing tests, 10 ignored tests, a
separate successful 17-case DLL matrix, clean lint and a checked release.
The simulated task accepted the expected definition and rejected changed
actions, accounts, triggers and privilege settings. The cache hash matched.
Both disposable packages passed inspection of eight choices, 30 registry
rows, published setup and 11 ZIP entries. The full MSI had 23 files and
22 source matches. The fallback MSI had 19 files and 18 source matches.
Synthetic tests covered exact transfer, edited and saved colors, all 17
preset files, corruption, unrelated files and keeping a newer profile.
The full bundle checked the default-off checkbox, non-persistence,
module gate, package order, exact arguments and helper hash. A disposable
manifest with preselected consent was rejected. The fallback
excluded the step and checkbox. A missing ordinary profile seeded all
17 presets without creating files at the source. Task simulations covered
matching, disabled and duplicate-launch configurations. No task, live
driver, hardware, audio or installation test was run.

Use `.\admin-startup.ps1 -Action VerifyOffline` to test the task policy
with fake objects. It does not contact Task Scheduler, inspect registered
drivers or load a module. The optional hash test reads cached bytes.
Run workspace tests, the isolated module matrix and packaged file checks
in disposable validation directories. Never call valid op 31 or the real
inventory operation in an offline test.

A subsequent installer-only pass checked the exact signed driver payload,
registry searches, condition strings, silent arguments, reboot handling
and package order. A separate simulation evaluated the generated checkbox
and both package conditions for 96 combinations of vendor, module,
consent, service and uninstall records. These were synthetic inputs,
not Windows installation or Task Scheduler results. Full packaging and
both fallback cases (no assets or only the installer missing) passed.
A bad driver file failed packaging and an altered command failed manifest
verification. The isolated full candidate had Setup SHA-256
`33641FAA03563050A19368E976785A0A132C607AE30E1610D83D75D569932B65`.
No candidate was installed or promoted.

- [ ] In a disposable Windows session with approval, verify the unchecked
  path, deselect RAM after checking, silent defaults, repair and the
  preset-only package. None should create a task. Test checked Setup with
  an existing profile and on a fresh account. Count one installer approval,
  no second prompt or ordinary launch, then one tray instance at sign-in.
  Verify preserved protected edits on reinstall and disable before removal.
  Test a clean driver install, a requested reboot, installation failure,
  alternate account, existing shared driver and uninstall-only records.
  Confirm no driver replacement, removal or duplicate prompts. Check for leftover
  task, marker, ordinary startup entry and protected profile after failure.
- [ ] Verify the installed Settings action with an ordinary profile and
  the fallback location. Test UAC refusal, blocked scripts, no driver,
  in-memory transfer across elevation, account mismatch, no reimport on
  upgrade, preserved macro assignments, and unchanged original files.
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
