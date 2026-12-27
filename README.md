# Open Codex

A fast, lightweight, native Windows desktop client for the official [OpenAI Codex CLI](https://github.com/openai/codex), built with **Rust** and **GPUI `0.3.0`**. No Electron, no bundled Chromium—just your existing Codex chats, credentials, and `codex app-server` in a responsive dark-mode UI.

**[Download & Website](https://manas123123.github.io/OpenCodex/)** · **[Releases](https://github.com/manas123123/OpenCodex/releases)**

![Open Codex new thread view](assets/screenshots/opencodex-new-thread.jpg)

## Performance

Measured on Windows (12 logical cores, release build, 15s idle sample after 2s warm-up):

| Mode | Idle CPU | Working Set (RAM) | Private Memory | Child Processes |
| --- | --- | --- | --- | --- |
| **Live (frontend only)** | `0.399%` | `86.7 MB` | `78.4 MB` | — |
| **Live (total tree)** | `0.399%` | `166.9 MB` | `116.2 MB` | `codex`, `conhost` |
| **Preview (`--preview`)** | `0.686%` | `99.7 MB` | `88.9 MB` | `0` |

## Highlights

- **Sidebar & organization** — Built-in **Pinned**, **Projects**, and **Recents** sections plus custom **Collections** (drag-and-drop or menus, reference-only—never moves folders). Search titles, rename/hide/restore projects, and rename or archive threads.
- **Chat & composer** — Streaming replies, turn interrupt, model & reasoning selectors, per-thread drafts, multiline editing with undo/redo, image paste (`Ctrl+V`) and attachments (up to 4 × 16 MiB), Markdown tables, unified diffs, and dark-mode Mermaid diagrams.
- **Native interactive terminal** — Built-in ConPTY terminal (`portable-pty` + `vt100`) with multiple tabs, PowerShell/CMD selection, ANSI/VT colors, scrollback, mouse selection, smart `Ctrl+C`, and `Ctrl+Shift+V` paste—isolated from Codex's sandbox.
- **Usage & extensions** — Live 5-hour and weekly **remaining-allowance** gauges, reset countdowns, locally observed deduplicated token history (`Today` / `7d` / `30d`), and App Server-backed **Skills**, **Plugins**, and **MCP** management.
- **Native controls & safety** — Starts read-only; handles command, file, permission, and form approvals. Dark-mode only, Windows Snap Layouts, UI scaling, reduced motion, and in-app reconnect.

## Quick start

**Prerequisites:** Windows, [Rust `1.100.1`](https://rustup.rs/), Visual Studio 2022 Build Tools (**Desktop development with C++**, MSVC, Windows SDK), and [Codex CLI `0.172.0`](https://github.com/openai/codex/releases/tag/rust-v0.172.0):

```powershell
npm install -g @openai/codex@0.172.0
git clone https://github.com/manas123123/OpenCodex.git
cd OpenCodex
cargo run --release --bin opencodex-ui-preview
```

Set `OPENCODEX_WORKSPACE` to override the starting folder, or `OPENCODEX_CODEX_BIN` if `codex` is not on `PATH`.

| Flag | Mode |
| --- | --- |
| *(default)* / `--live` | Connects to the official `codex app-server`. |
| `--preview` | Strictly in-memory fixture preview (no `codex`, no shell, no disk writes). |
| `--design-gallery` | Opens the native GPUI component gallery. |

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| **Enter** / **Shift+Enter** | Send / newline *(configurable)* |
| **Ctrl+N** / **Ctrl+K** / **Ctrl+F** | New thread / search threads / find in thread |
| **Ctrl+B** / **Ctrl+]** / **Ctrl+&#96;** | Toggle sidebar / right panel / terminal drawer |
| **Ctrl+Shift+U** / **Ctrl+Shift+E** | Open Usage & Context / Skills, Plugins & MCP |
| **Ctrl+,** / **Ctrl+/** | Settings / shortcuts |
| **Alt+Left** / **Alt+Right** | Back / forward in history |
| **F2** / **Escape** | Rename thread / close overlays |
| **Ctrl+=** / **Ctrl+−** / **Ctrl+0** | Zoom in / out / reset |

## Architecture

```mermaid
flowchart LR
    UI["Open Codex · Rust + GPUI 0.3.0"] -->|JSON-RPC over stdio| Server["Official Codex App Server"]
    Server --> Harness["Official Codex harness"]
    UI -.->|"ConPTY (separate)"| Shell["Interactive Shell (pwsh / powershell / cmd)"]
```

- [src/codex](src/codex) — App Server client, protocol, approvals, usage parsing, and Windows job-object lifecycle.
- [src/frontend](src/frontend) — Native GPUI UI, shell, transcript, composer, terminal, usage, extensions, and preview mode.
- [src/titlebar.rs](src/titlebar.rs) — Native Windows Snap Layouts caption hit-testing.

## Development

```powershell
cargo fmt --all --check; cargo check --all-targets; cargo clippy --all-targets -- -D warnings; cargo test
```

## Licensing & attributions

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for font/icon notices (`Inter Variable`, `Geist Mono`, `Lucide` ISC) and the MIT-licensed UI design reference ([pingdotgg/t3code](https://github.com/pingdotgg/t3code)). This repository does not yet declare a project-wide license.
