# Project context

## Overview

OpenCodex is a personal, open-source, Windows-first native desktop client for the official Codex agent. It replaces the desktop interface, not the Codex harness. The target is `C:\Users\agraw\OneDrive\Desktop\OpenCodex`. Rust is the implementation language. GPUI is the preferred UI framework, conditional on a Windows build and interaction proof. Reuse the installed official `codex app-server` as a separate local process over its supported stdio JSON-RPC transport; do not fork or modify Codex. No Electron, bundled Chromium for the core UI, independent cloud backend, ChatGPT integration, or other agent support. macOS and Linux are future possibilities, not current release requirements. Browser integration and desktop automation are deferred. Preserve existing Codex configuration, credentials, and conversations; OpenCodex owns only its interface and any clearly separate local UI metadata. Keep architecture and dependencies minimal until concrete needs justify them.

## Requirements and acceptance

- The client must list, search, open, resume, and manage supported local Codex conversations and projects, with unlimited local pins and efficient navigation. Pin storage, project grouping, and synchronization semantics remain to be decided; never alter Codex history files directly.
- The client must support streamed turns, model and reasoning selection, attachments, approval requests, sandbox choices, and supported configuration through the version-matched App Server contract. Unsupported or experimental capabilities must be identified and handled explicitly.
- A persistent usage sidebar must show available rate-limit windows, thread context usage, and token statistics from authoritative server data, with clear unavailable or stale states. Do not infer precise quota or context values from missing data.
- Git status and diffs, review, worktrees, terminal, and file previews are client responsibilities unless a verified App Server method owns a specific operation. Scope and safety behavior for local tooling require design before implementation.
- Representative long histories, streaming updates, and large tool outputs must remain responsive without unbounded rendering or buffering. Record reproducible Windows measurements for startup, idle CPU, memory, scrolling, and stream latency against agreed workloads and targets; numerical budgets are unresolved.
- Acceptance must cover real App Server integration and existing history/configuration, process failure and restart, request cancellation, approval routing, and visible UI behavior. Preserve the harness's authentication, permissions, tools, skills, MCP, execution, context management, and persistence semantics rather than reimplementing them.

## Architecture and decisions

- User-selected direction: a Rust desktop process hosts native UI and launches the official `codex app-server` child process; JSON-RPC messages travel on stdin/stdout. Keep protocol/version negotiation and child lifecycle at this boundary, with bounded event handling and explicit error/recovery states. Do not assume every Desktop-only feature is public or stable.
- Codex owns agent turns, authentication, permissions and sandbox enforcement, model catalog, tool execution, MCP, skills, configuration, and conversation storage. OpenCodex owns presentation, navigation, UI preferences and local pin metadata. Evaluate ownership of Git, worktrees, terminal, and previews per verified protocol capability before choosing libraries.
- GPUI provides a documented Windows backend, but the actual Windows dependency combination, accessibility, text/input behavior, and performance need a local proof. `gpui-component` currently redirects to GPUI Kit; whether to use that component layer is undecided. Lattice is a design reference, not a technical dependency.
- Version compatibility with the installed App Server, experimental API use, packaging/update policy, and license/branding review are open decisions before a public release. Prefer a focused adapter for protocol changes over mirroring upstream internals.

## Development and verification

This target contains only initializer configuration; no application source or build, run, or test commands exist yet. The local `codex` command reports `codex-cli 0.172.0`; Cargo and rustc were not found on PATH during initialization. When development starts, establish a Windows Rust toolchain and pin reviewed dependency versions. Use the installed `codex app-server` version's generated schema and official documentation to verify supported methods, and use a small Windows GPUI proof before committing to a component library. Adopt appropriate `cargo fmt --check`, `cargo check`, `cargo clippy`, and `cargo test` commands once a crate exists; verify real rendering and protocol behavior separately. Do not run application development in the initializer session.
