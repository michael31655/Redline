# Redline agent entry

Windows Rust host plus eight hardware DLLs. This copy, `E:\Local AI Projects\Redline Opus`, is maintained by Claude Opus. It is still Redline with the same app identity. Work here on `opus`. `E:\Local AI Projects\Redline` is read-only. Check `git status -sb` and HEAD. Origin is `michael31655/Redline`. Push only to its `opus` branch, and only as requested. Preserve unrelated edits. Merge to main only by explicit request.

## Read just enough

- Device change? Open `docs/modules/<key>/HANDOFF.md` only. Keys are `aura` (board), `pump` (AIO), `ram`, `cooling` (Commander), `keyboard`, `mouse` (Naga), `firefly` (pad), `headset` (audio and mute). Follow its MAP or TESTS only as needed.
- Cross-cutting change? Use [task routing](docs/handoffs/00_MASTER_HANDOFF.md). For status or next work, use [the checklist](PROJECT_STATUS.md#6-next-steps). For a single reference section use [context lookup](docs/README.md). For pending tests use [case IDs](TESTING.md#queue). Skip archives and full logs by default.
- Check source and tests before changing behavior. Keep explanations in handoffs and code free of comments. Before downloading or executing third-party code, review it for malware, credential theft, hidden downloads, obfuscation and unsafe commands. Stop and notify the owner if suspicious. Never execute unreviewed code. Do not use external model helpers.

## Protect the owner

Default to offline fixtures. Never open the app, probe devices, alter audio, install software, change startup or write controller memory without specific live approval. Leave daily, beta, archived EQ packages and personal profiles alone. No broad ignored-test runs. Use `.\verify-offline.ps1` for isolated Windows validation. Build and packaging scripts can replace user artifacts.

Update the affected handoff, regression checks and status when facts change. Distinguish simulated results from physical evidence. Use concise, beginner-friendly language. Follow project conventions, preserve existing behavior unless requested and run relevant tests when practical. Report changes, checks actually run, failures and next decision. Publish only as requested.
