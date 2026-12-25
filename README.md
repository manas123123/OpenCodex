# OpenCodex

OpenCodex is a Windows-first desktop client for Codex, built in Rust with GPUI. Open your existing chats, work in local projects, and use the official Codex App Server with your existing sign-in and configuration.

![OpenCodex on Windows showing the project sidebar, conversation, terminal, and usage panel](docs/images/opencodex-windows.png)

## Features

- **Projects and threads** — Choose a local project folder, start or resume chats, search recent titles, pin threads, and rename or archive them. The sidebar shows up to 50 recent chats and loads older messages automatically as you scroll.
- **Conversation and composer** — Stream replies, stop the active turn, and choose a model and reasoning effort. Select text across messages, read Markdown tables and code, and open Mermaid diagrams in a larger viewer. Paste, drop, or pick up to four images of 16 MiB each.
- **Permissions and review** — Chats start in read-only mode. The composer also offers read-only and workspace-write modes with approvals. Start an inline code review from an existing thread. Completed commands and reasoning details are grouped under **Worked for**.
- **Terminal and usage** — Run read-only workspace commands in the terminal drawer or open a separate interactive PowerShell window. The usage sidebar shows rate limits, reset times, and context, thread, and lifetime token counts when Codex reports them.
- **Windows controls** — Use Snap Layouts, window zoom, light and dark themes, and resizable panels. Closing the window hides it in the notification area when the tray icon is available. Use the tray menu to reopen or quit.

## Build and run

You’ll need Windows, [Rust via rustup](https://rustup.rs/), and Visual Studio 2022 Build Tools with the **Desktop development with C++** workload, MSVC, and a Windows SDK. The repository pins Rust **1.100.1**.

Install the matching [Codex CLI 0.172.0](https://github.com/openai/codex/releases/tag/rust-v0.172.0). If you use npm to install Codex, pin the version OpenCodex expects. [Codex CLI installation examples](https://developers.openai.com/cookbook/examples/codex/build_iterative_repair_loops_with_codex)

```powershell
npm install -g @openai/codex@0.172.0
codex --version
```

Run these commands from a PowerShell session with MSVC available, such as **Developer PowerShell for VS 2022**.

```powershell
git clone https://github.com/manas123123/OpenCodex.git
cd OpenCodex
cargo run --release --bin opencodex-ui-preview
```

OpenCodex defaults to the launch directory for new chats. You can pick another folder in the app or set `OPENCODEX_WORKSPACE` before starting it. Set `OPENCODEX_CODEX_BIN` to the full executable path if `codex` is absent from `PATH` or resolves to a different version.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| **Enter** / **Shift+Enter** | Send / insert a newline with the default composer setting |
| **Ctrl+N** | New thread |
| **Ctrl+K** | Search recent thread titles |
| **Ctrl+B** | Toggle the project sidebar |
| **Ctrl+J** | Toggle the terminal drawer |
| **Ctrl+,** | Open settings |
| **Ctrl+=** / **Ctrl+−** / **Ctrl+0** | Zoom in / zoom out / reset zoom |

Change workspace bindings and the Enter-to-send behavior in **Settings**.

## Architecture

```mermaid
flowchart LR
    UI["OpenCodex · Rust + GPUI"] -->|JSON-RPC over stdio| Server["Official Codex App Server"]
    Server --> Harness["Official Codex harness"]
```

OpenCodex owns the desktop interface, drafts, and local preferences. The separate App Server owns agent turns, tools, permissions, authentication, and conversation storage. The client checks the server version at startup and accesses conversation history through the server.

- [src/codex](src/codex) contains the App Server client and wire protocol.
- [src/ui/app](src/ui/app) contains the workspace, transcript, composer, terminal, and usage panel.
- [PROJECT.md](PROJECT.md) records the project scope and engineering decisions.
- [Desktop parity checklist](docs/desktop-parity-checklist.md) tracks verified workflows and remaining gaps.
- [Performance method](docs/performance-method.md) describes how to measure the frontend and full process tree.

## Development

```powershell
cargo fmt --all --check
cargo test
cargo clippy --all-targets -- -D warnings
```

Pass `-- --chat-preview` or `-- --gallery` to the run command to open the sample conversation or component gallery. Both modes run without starting Codex.

## Licensing

The bundled Geist and Geist Mono fonts use the [SIL Open Font License](assets/fonts/geist/OFL.txt). The repository does not yet have a project-wide license.
