# OpenCodex

OpenCodex is a Windows-first, native desktop frontend for the official Codex agent. It is written in Rust with GPUI. Codex Desktop is the behavioral reference. The user-authored Vercel v0 design supplies the native workspace layout and styling. OpenCodex does not include or replace the Codex harness.

## Current status

The live interface opens up to 50 recent chats by title and loads history 10 turns at a time. Scroll to the top to load older turns, or use the down arrow when away from the latest message. Drag across the transcript and press **Ctrl+C** to copy. **Ctrl++ / Ctrl+−** scale the interface, and **Ctrl+0** resets it. Click a Mermaid diagram to open a viewer with fit, zoom, pan, and source.

**Enter** sends the draft. A rejected send leaves the draft available to edit and retry. **Stop** applies to the selected chat's current turn, and the transcript marks confirmed interruptions. Long messages have a bounded preview with a **Copy full text** action. On Windows, closing the live window hides it when the notification icon is available. Use **Open** to restore it or **Quit** to exit. Windows controls whether the icon appears in the overflow area. Drafts stay with each chat while the app is running.

The composer supports text selection, copy, cut, paste, and **Shift+Enter** for a new line. Paste a screenshot or use **+** to attach PNG, JPEG, WebP, GIF, or BMP images. Drafts support up to four images, each up to 16 MiB.

This early build pins `codex-cli 0.172.0`. Choose the model and reasoning effort beside **Send**. Turns use the read-only sandbox with approvals disabled. Detailed tool output remains outside this slice.

## Build and run

On Windows, install [Rust](https://rustup.rs/), the Visual Studio 2022 C++ build tools (including MSVC and the Windows SDK), and the official `codex` CLI version **0.172.0**. The repository pins Rust 1.100.1 in `rust-toolchain.toml`. Start in the folder you want new chats to use, or set `OPENCODEX_WORKSPACE` to an existing folder. From PowerShell with MSVC available:

```powershell
cargo run --release --bin opencodex-ui-preview
```

To review the proposed chat layout with sample data and simulated Send and Stop controls:

```powershell
cargo run --release --bin opencodex-ui-preview -- --chat-preview
```

To open the earlier component gallery:

```powershell
cargo run --release --bin opencodex-ui-preview -- --gallery
```

The live UI uses your existing Codex configuration and sign-in through the official App Server. You can set `OPENCODEX_CODEX_BIN` to the executable path if `codex` is not on `PATH`. Both review modes run without launching Codex. The separate `examples/app_server_smoke.rs` is a disposable-home research probe.

## Architecture direction

```mermaid
flowchart LR
    UI[OpenCodex native UI<br/>Rust + GPUI] -->|stdio JSON-RPC| Server[Official Codex App Server]
    Server --> Harness[Official Codex harness]
```

The App Server remains a separate, unmodified upstream executable and owns agent turns, tools, permissions, authentication, configuration, and conversation storage. OpenCodex owns presentation and navigation. Its narrow protocol boundary checks the executable version, handles message framing and streaming, and rejects unsupported approvals. It does not read or edit Codex history files directly.

Current source layout:

```text
src/main.rs              Live UI and gallery entry point
src/codex/               Official child process and protocol boundary
src/ui/design.rs         Shared light/dark color tokens
src/ui/components.rs     Shared visual controls
src/ui/gallery.rs        Component gallery
src/ui/app/               Chat presentation and composer input
assets/fonts/             Bundled UI fonts and their license notices
docs/                     Design, feature, protocol, and performance research
```

We favor cohesive modules with clear ownership, minimal dependencies, and measured resource use. RAM, CPU, disk use, disk I/O, and latency are tracked for the frontend and complete process tree as integration grows. See [PROJECT.md](PROJECT.md) for requirements and decisions.

## References and licensing

The official [Codex repository](https://github.com/openai/codex) and desktop application are the functional and behavioral references. The earlier design research and source license notes are preserved in [docs/design-system-proposal.md](docs/design-system-proposal.md).

Geist and Geist Mono are bundled under the [SIL Open Font License](assets/fonts/geist/OFL.txt). **A project-wide license has not been added yet.** Do not assume that the absence of a license grants permission to reuse this repository's source.
