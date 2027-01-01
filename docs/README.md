# Redline documentation for coding agents

Start with [AGENTS.md](../AGENTS.md). Pick **one** [module](modules/README.md) or [shared responsibility](handoffs/00_MASTER_HANDOFF.md). Use [status](../PROJECT_STATUS.md) for current priorities and held builds. Read the source symbol you intend to change. Expand context only when its caller, data format or safety boundary requires it.

## Quick lookup

Run from the checkout root. These read local files only. The optional lookup tool requires Git and PowerShell. A module key matches `hardware/catalog.txt`.

```powershell
.\docs\context.ps1 -Module mouse
.\docs\context.ps1 -Module mouse -View Map
.\docs\context.ps1 -Module mouse -View Tests
.\docs\context.ps1 -File docs/modular/CONTRACT.md
.\docs\context.ps1 -File docs/modular/CONTRACT.md -Section "Mouse hardware session"
.\docs\context.ps1 -Decision 41
```

Without `-Section` a file query lists headings. Give a heading or a unique prefix. Sections stop at the next heading of the same or higher level. The default is 45 lines. Use `-Skip` and `-Limit` to page. Numbered decisions start at 8. Older decisions use [history](handoffs/06_DECISIONS_AND_CHANGELOG.md#decisions). Without the helper, follow the same links and search by heading.

## Pick the record to update

| Change | Authoritative record |
|---|---|
| Device scope, next proof or constraint | [Module HANDOFF](modules/README.md). File ownership and test names go in its MAP and TESTS. |
| Binary contract, replacement or dependencies | [Contract](modular/CONTRACT.md), [guide](modular/MODULE_GUIDE.md), [safety](handoffs/08_MODULE_SAFETY.md). [Progress](modular/PROGRESS.md) and [split rationale](handoffs/07_MODULE_SPLIT_STRATEGY.md) retain prior decisions. |
| Product behavior | [Behavior](handoffs/04_FEATURE_BEHAVIOR.md), [design](handoffs/01_UI_DESIGN_SYSTEM.md), [lifetime](handoffs/03_PERFORMANCE_AND_LIFECYCLE.md) and [user guide](USER_GUIDE.md) as affected. |
| Next task or test result | [Status](../PROJECT_STATUS.md), [verification procedures](handoffs/05_TEST_AND_VALIDATION.md) and [official acceptance](../ACCEPTANCE.md). Use [test case IDs](../TESTING.md#queue) for individual checks and [agent prompts](../TESTING.md#agent-prompts) for a fresh session. [Implementation plan](handoffs/02_IMPLEMENTATION_PLAN.md) stores requirement IDs. |
| Release and installation | [Build overview](../README.md#build), [portable notes](../PORTABLE-TEST.md), [driver notice](../PAWNIO-NOTICE.md), [RAM startup](audits/19-admin-ram-startup.md) and [separate driver simulations](../drivers/redline-rgb/README.md). |
| Rationale, previous incident or comparison | [Decisions](handoffs/06_DECISIONS_AND_CHANGELOG.md), [audit lookup](audits/README.md), [RAM history](modular/RAM_MODULE_REPORT.md) or [archived handoffs](archive/README.md). |

## Resuming and handing off

1. Confirm branch, HEAD, local changes, requested result and approval scope. Current owner instructions control scope. Source describes what runs. The contract describes intended compatibility. Resolve conflicts explicitly before changing behavior.
2. Identify the smallest reproducer. Check the contract and one adjacent caller when crossing a boundary. Read [module safety](handoffs/08_MODULE_SAFETY.md) before touching an export. Failure cases include missing devices, stale saves, interrupted handoffs and omitted modules.
3. For implementation changes use [isolated validation](handoffs/05_TEST_AND_VALIDATION.md#modular-cleanup-checks). For documentation only, run `.\docs\check.ps1` and `git diff --check`. The documentation checker examines inline local links, section anchors, catalog routing, DLL roles and named Rust test declarations. It does not run Rust tests, load DLLs, validate external URLs or verify physical effects.
4. Leave a short delta in the record that owns it. At a pause include the last verified revision, any uncommitted files, result, unresolved risk and **one concrete next step**. Replace obsolete next actions. Preserve evidence and link to it. Do not copy logs, hardware IDs unique to the owner, credentials or private profile content.

### Example task

> Fix DPI draft loss after resizing. Read `docs/modules/mouse/HANDOFF.md` and the relevant test names. Reproduce offline, check the native edit handler and slider mapping, preserve active-slot feedback, and report exactly which checks passed. Leave published builds and devices alone.

## Design references

The short root routing file follows [OpenAI's repository guidance](https://openai.com/index/harness-engineering/) and [Codex's directory scoping](https://learn.chatgpt.com/docs/agent-configuration/agents-md). Crate pointers are useful when starting inside that directory. From the repository root, explicitly follow the module link. On-demand section retrieval follows [Anthropic's context guidance](https://www.anthropic.com/research/effective-context-engineering-for-ai-agents). The safety rules and verification steps above are specific to Redline.
