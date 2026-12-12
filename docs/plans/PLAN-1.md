# Plan 1: Wake sound recorder, first release

Goal: record a sound on any device, analyze it, transcribe any speech, and save it as an alarm tone, with a matching cross-platform command-line tool that's testable on the user's machine and in CI.

| Task | Name | State | Version |
|---|---|---|---|
| 1 | Web recorder page: mic-only recording, analysis, WAV export | 🏁 | 0.0.1 |
| 2 | Self-hosting steps for an Ubuntu server (HostArmada) | 🏁 | 0.0.2 |
| 3 | GitHub Actions deploy to GitHub Pages | 🏁 | 0.0.3 |
| 4 | Rust CLI, rumble filter, on-device transcription, tests, guides | 🏁 | 0.0.4 |
| 5 | Environment check accepts rustup from any install location (macOS Homebrew rustup), CI green on Ubuntu, macOS and Windows | 🏁 | 0.0.5 |
| 6 | Tests run on the user's machine (required before any merge) | 🪬 | – |
| 7 | Try recording, transcription and download on a real phone | 🪬 | – |
| 8 | Add the public commit message and sprint procedures in docs/procedures | ✅ | – |
| 9 | Update the procedures with the agreed answers on tests, plans, versions, sprint names, reviews and authorship | ✅ | – |

Unplanned work gets added here as a new task before it's committed.

Next plan (Plan 2) candidates are in [GUIDE-rust-web-c-mobile.md](../GUIDE-rust-web-c-mobile.md#6-suggested-order-one-item-per-sprint): split `core/`, WASM, CLI transcription via whisper-rs, C FFI, mobile.
