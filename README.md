# OpenCodex

OpenCodex is a Windows-first, native desktop frontend for the official Codex agent. It is written in Rust with GPUI. Codex Desktop is the reference for behavior and the visual direction of the v1 redesign. OpenCodex does not include or replace the Codex harness.

## Current status

The first live integration slice connects the native UI to a separate, unmodified `codex app-server` process. It can list recent chats, load recent text messages, start a chat, send a text prompt, and display streamed Codex text. Conversation text has basic Markdown formatting for headings, emphasis, lists, quotes, code blocks, and tables. Mermaid diagrams render through a Rust SVG renderer, with unsupported syntax shown as labeled code. Light and dark themes remain available.

This is an early build, not a production release. It pins the tested `codex-cli 0.172.0` protocol and shows an error for other versions. New and resumed turns use a **read-only sandbox** with approvals disabled; unsupported server requests are rejected. Attachments, tool details, approvals, model selection, and broader desktop features are not implemented. The sidebar shows titles for up to 50 recent chats. Selecting one loads its history. New chat opens a blank conversation, and the first Send creates it in Codex. Drafts stay with their chat while the window is open. An opened chat loads 10 recent turns with full user and Codex text items, and a control loads older turns in pages of 10. Activity and final answers have distinct styling. Drag to select text within a paragraph, code block, or table cell and press Ctrl+C. Each message also has a Copy button. Change the transcript font size with Ctrl+= or Ctrl+- or the A+ and A− buttons. The Latest button jumps to the bottom of the loaded chat. Image attachments and nontext items are not yet displayed.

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

Bundled Inter and Ioskeley Mono fonts have license notices in their respective `assets/fonts/` directories. **A project-wide license has not been added yet.** Do not assume that the absence of a license grants permission to reuse this repository's source.
