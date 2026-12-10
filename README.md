# OpenCodex

OpenCodex is a Windows-first, native desktop frontend for the official Codex agent. It is written in Rust with GPUI. The official Codex desktop app is the reference for functionality and behavior; [Lattice](https://github.com/lattice-writer/lattice) is a visual design reference. OpenCodex does not include or replace the Codex harness.

## Current status

This repository currently builds a **UI preview for the first, deliberately small milestone**. It displays synthetic conversations, a chat list, tool and approval cards, a composer, and light and dark themes. Sample chat selection, the blank new-chat view, and theme switching work. Sending messages, approvals, model selection, and all other agent actions are inactive. The preview does not connect to Codex or use your conversations.

The UI is being reviewed before App Server integration and additional features are built. There is no production release yet.

## Build and run the preview

On Windows, install [Rust](https://rustup.rs/) and the Visual Studio 2022 C++ build tools (including the MSVC toolchain and Windows SDK). The repository pins Rust 1.100.1 in `rust-toolchain.toml`. From a PowerShell session with the MSVC build tools available:

```powershell
cargo run --release --bin opencodex-ui-preview
```

To open the component gallery instead:

```powershell
cargo run --release --bin opencodex-ui-preview -- --gallery
```

The preview does **not** require a Codex installation or sign-in. The separate `examples/app_server_smoke.rs` is a research probe for a specific installed Codex version, not part of the UI preview.

## Architecture direction

```mermaid
flowchart LR
    UI[OpenCodex native UI<br/>Rust + GPUI] -->|future JSON-RPC client| Server[Official Codex App Server]
    Server --> Harness[Official Codex harness]
```

The App Server will remain a separate, unmodified upstream executable and own agent turns, tools, permissions, authentication, configuration, and conversation storage. OpenCodex will own presentation, navigation, and its own local UI preferences. The protocol client and later modules will be shaped by verified upstream capabilities; they are **not implemented** in the current preview.

Current source layout:

```text
src/main.rs              Preview and gallery entry point
src/ui/design.rs         Shared light/dark color tokens
src/ui/components.rs     Shared visual controls
src/ui/gallery.rs        Component gallery
src/ui/app/               Preview layout and synthetic chat content
assets/fonts/             Bundled UI fonts and their license notices
docs/                     Design, feature, protocol, and performance research
```

We favor cohesive modules with clear ownership, minimal dependencies, and measured resource use. RAM, CPU, disk use, disk I/O, and latency will be tracked for the frontend and, after integration, for the complete process tree. See [PROJECT.md](PROJECT.md) for requirements and decisions.

## References and licensing

The official [Codex repository](https://github.com/openai/codex) and desktop application are the functional and behavioral references. Lattice informs the visual system, not OpenCodex's layout or functionality; its source is not bundled here. The design research and source-license cautions are documented in [docs/design-system-proposal.md](docs/design-system-proposal.md).

Bundled Inter and Ioskeley Mono fonts have license notices in their respective `assets/fonts/` directories. **A project-wide license has not been added yet.** Do not assume that the absence of a license grants permission to reuse this repository's source.
