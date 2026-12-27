# Open Codex

Open Codex is a fast, lightweight, Windows-first native desktop client for the official OpenAI Codex CLI, built in Rust with GPUI `0.3.0`. Open your existing chats, organize local projects, and interact with the official `codex app-server` using your existing sign-in and configuration.

![Open Codex active workspace showing the sidebar collections, WorkLog, composer, integrated ConPTY PowerShell terminal, and remaining-allowance usage bars](assets/screenshots/opencodex-workspace.jpg)

![Open Codex new thread view with the dark-mode canvas, project sidebar, and composer](assets/screenshots/opencodex-new-thread.jpg)

## Features

- **Projects, collections, and threads** — Organize conversations with built-in **Pinned**, **Projects**, and **Recents** sections alongside user-defined **Collections** (drag-and-drop or menus, reference semantics that never move filesystem folders). Search projects and recent titles, rename display names, hide/restore unwanted projects, collapse all projects, and rename or archive threads. The sidebar shows up to 50 recent chats and loads older history turns automatically as you scroll.
- **Conversation and composer** — Stream replies, interrupt the active turn, choose a model and reasoning effort, and keep unsent drafts per conversation. Edit multiline text with click/drag selection, IME support, and undo/redo; paste text or images (`Ctrl+V`), or attach up to four images (16 MiB each). Select message ranges (`Ctrl+click` / `Shift+click` + `Ctrl+C`), read Markdown tables, code blocks, and unified diffs, and open dark-mode Mermaid diagrams in a zoomable viewer.
- **Permissions, approvals, and review** — Chats start in read-only mode, with options for read-only with approvals and workspace-write with approvals. Handles command, file, permission, ordinary tool question, and supported MCP form approvals while safely declining secret/URL prompts. Start inline code reviews from existing threads.
- **Native interactive terminal** — Built-in ConPTY terminal (`portable-pty` + `vt100`) with multiple independent tabs, PowerShell / CMD selection, workspace-aware startup directory, ANSI/VT colors, alternate-screen support, scrollback, mouse cell selection, smart `Ctrl+C` (copies selection when active, sends SIGINT otherwise), `Ctrl+Shift+V` paste, and persisted drawer height. Kept separate from Codex's sandboxed execution.
- **Usage and remaining allowance** — Compact sidebar footer gauges show **remaining** 5-hour and weekly allowance (visually distinct when unavailable). The Usage view shows rate-limit countdowns, exact local reset times, estimated shorter-window resets, active-thread context usage, account totals, and a locally observed, deduplicated token history ledger (`Today`, `7d`, `30d`) broken down by model, project, and conversation.
- **Extensions and settings** — Manage Skills, Plugins, and MCP servers via the connected App Server (auto-loaded on first visit with live loading states). Permanently dark-mode only, with native Windows Snap Layouts, UI scaling, reduced motion, resizable panels, persisted preferences, and in-app reconnect when disconnected.

## Build and run

You’ll need Windows, [Rust via rustup](https://rustup.rs/), and Visual Studio 2022 Build Tools with the **Desktop development with C++** workload, MSVC, and a Windows SDK. The repository targets Rust **1.100.1** and pins GPUI **0.3.0**.

Install the matching [Codex CLI 0.172.0](https://github.com/openai/codex/releases/tag/rust-v0.172.0):

```powershell
npm install -g @openai/codex@0.172.0
codex --version
```

Run from a PowerShell session with MSVC available (such as **Developer PowerShell for VS 2022**):

```powershell
git clone https://github.com/manas123123/OpenCodex.git
cd OpenCodex
cargo run --release --bin opencodex-ui-preview
```

Open Codex defaults to the launch directory for new chats. Pick another folder in the app or set `OPENCODEX_WORKSPACE` before starting. Set `OPENCODEX_CODEX_BIN` to the full executable path if `codex` is not on `PATH` or resolves to a different version.

### Launch modes

- **Live mode (default):** `opencodex-ui-preview.exe` (or `--live` / `--new-app`) connects to `codex app-server`.
- **Isolated preview:** `opencodex-ui-preview.exe --preview` runs strictly in memory with fixture data (zero `codex` process, zero ConPTY shell, zero disk writes to `preferences.json` or `usage-history.json`).
- **Component gallery:** `opencodex-ui-preview.exe --design-gallery` opens the native GPUI design-system gallery without starting Codex.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| **Enter** / **Shift+Enter** | Send / insert a newline (toggleable in **Settings**) |
| **Ctrl+N** | New thread |
| **Ctrl+K** | Search projects and recent thread titles |
| **Ctrl+F** | Find in active thread |
| **Ctrl+B** | Toggle the project sidebar |
| **Ctrl+]** | Toggle the right details panel |
| **Ctrl+&#96;** | Toggle the integrated terminal drawer |
| **Ctrl+Shift+U** | Open Usage & Context |
| **Ctrl+Shift+E** | Open Skills, Plugins & MCP |
| **Ctrl+,** | Open Settings |
| **Ctrl+/** | View keyboard shortcuts |
| **Alt+Left** / **Alt+Right** | Navigate conversation history back / forward |
| **F2** | Rename the active thread |
| **Ctrl+=** / **Ctrl+−** / **Ctrl+0** | UI zoom in / out / reset |
| **Escape** | Close dialogs, popovers, inline editors, or clear selection |

## Architecture

```mermaid
flowchart LR
    UI["Open Codex · Rust + GPUI 0.3.0"] -->|JSON-RPC over stdio| Server["Official Codex App Server"]
    Server --> Harness["Official Codex harness"]
    UI -.->|ConPTY (separate)| Shell["Interactive Shell (pwsh / powershell / cmd)"]
```

Open Codex owns the desktop interface, local drafts, sidebar organization metadata, local usage-history ledger, and UI preferences. The separate App Server owns agent turns, tools, permissions, authentication, and conversation storage.

- [src/codex](src/codex) — App Server client, wire protocol, approval handling, library catalog, usage parsing, and Windows job-object lifecycle.
- [src/frontend](src/frontend) — Unified native GPUI frontend (`shell/`, `state/`, `composer/`, `transcript/`, `panels/terminal/`, `usage/`, `extensions/`, `settings/`, `overlays/`, `primitives/`, `preview/`, `motion.rs`, `theme.rs`, `icons.rs`).
- [src/titlebar.rs](src/titlebar.rs) — Native Windows Snap Layouts caption hit-testing.
- [PROJECT.md](PROJECT.md) — Project scope, architecture boundaries, and engineering decisions.

## Development

```powershell
cargo fmt --all --check
cargo check --all-targets
cargo clippy --all-targets -- -D warnings
cargo test
```

## Licensing & attributions

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for bundled font and icon attributions (`Inter Variable`, `Geist Mono`, `Lucide` ISC) and the MIT-licensed UI design reference ([pingdotgg/t3code](https://github.com/pingdotgg/t3code)). This repository does not yet declare a project-wide license.
