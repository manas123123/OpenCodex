# Open Codex — Consolidated Manual Acceptance Checklist

Release candidate on branch `feat/gpui-frontend-rewrite` (`main` untouched).

- **Release binary:** `D:\OpenCodexBuild\target\release\opencodex-ui-preview.exe`
- **Live launch (default):** `D:\OpenCodexBuild\target\release\opencodex-ui-preview.exe`
- **Isolated preview launch:** `D:\OpenCodexBuild\target\release\opencodex-ui-preview.exe --preview`
- **Prerequisite:** Official `codex` CLI (`0.172.0`) installed and authenticated for live mode. Preview requires no backend.

---

## 1. Application Startup & Connection
- [ ] Launch default binary → window opens as `"Open Codex"` in permanent dark mode with zero preview fixture data.
- [ ] Confirm sidebar skeleton clears and real recent threads appear after `codex app-server` connects.
- [ ] Terminate the `codex` child process → verify **Codex disconnected** alert appears with a **Reconnect** button, streaming items settle, and pending approvals clear.
- [ ] Click **Reconnect** → confirm fresh backend connects and threads reload without restarting Open Codex.
- [ ] Launch with `--preview` → confirm zero `codex` processes spawn and zero edits occur to `%LOCALAPPDATA%\OpenCodex\preferences.json` or `usage-history.json`.

## 2. Sidebar & Project Organization
- [ ] Confirm built-in sections **Pinned** (hidden when empty), **Collections** (always-visible `+` button), **Projects** (`+`, collapse-all, `{N} hidden` restore when hidden > 0), and **Recents** are independently collapsible/expandable.
- [ ] Confirm indented child conversations have **no** vertical guide lines beside them.
- [ ] Click `+` beside **Collections** → create `"Work"` and `"Research"`, rename via `...`, cycle color, reorder via drag or menu, and delete (confirm underlying projects/chats remain intact).
- [ ] Drag a project or chat from **Projects** / **Recents** into **Work** → confirm original remains in **Projects** / **Recents**.
- [ ] Drag it from **Work** into **Research** → confirm membership transfers (no duplicate across custom collections).
- [ ] Drag it onto the **Projects** or **Recents** header → confirm custom collection membership is removed without deleting anything.
- [ ] Hover a project → `...` → **Rename display name…** and **Hide from Projects** → restore via `{N} hidden` pill.
- [ ] Open filter/organize menu → test **Sort order** (`Manual`, `A–Z`, `Recent`), project scope filter, **Collapse all projects**, and **Refresh threads**.
- [ ] Restart app → verify collections, memberships, pins, hidden projects, display names, sort mode, and collapsed states persisted.

## 3. Conversation Management
- [ ] Start a new conversation (`Ctrl+N`), switch between threads, test history back/forward (`Alt+Left`/`Alt+Right`).
- [ ] Rename a thread (`F2` or `...` menu); confirm empty rename is rejected.
- [ ] Pin/unpin a thread → confirm it appears in **Pinned** while remaining in **Projects** and **Recents**.
- [ ] Archive a thread via confirmation dialog → verify dialog wording has no stale `"Phase 2"` copy and thread is removed cleanly.
- [ ] Load older history turns on a long conversation → confirm reading position does not jump unexpectedly.

## 4. Composer & Attachments
- [ ] Type multiline text (`Shift+Enter`), click inside middle lines to place caret, drag to select text, test `Shift+click`, `Ctrl+Z` / `Ctrl+Y`, and word jumps (`Ctrl+Left`/`Ctrl+Right`).
- [ ] Test international / IME composition input if enabled on your OS.
- [ ] Copy an image to clipboard and press `Ctrl+V` → verify image attachment appears and removes cleanly.
- [ ] Switch conversations with unsent drafts → verify each thread retains its own draft.
- [ ] Select model, reasoning effort, and permission/sandbox mode; verify composer is disabled with clear copy while connecting/disconnected and enabled once connected.
- [ ] Toggle **Enter sends** in Settings → restart → verify setting persists.

## 5. Streaming, Approvals & Backend Workflows
- [ ] Submit a prompt → verify streamed response renders incrementally and **Stop** interrupts cleanly.
- [ ] Verify activity cards / work groups transition cleanly from running to completed/interrupted/failed when a turn ends.
- [ ] Trigger a command/file/permission approval → verify grant/reject actions work and secret/URL forms are safely declined.
- [ ] Switch away from and back to a thread with a pending approval → verify approval stays scoped to the right thread.
- [ ] Run inline review from the composer picker.
- *Known upstream note:* `thread/unarchive`, `thread/fork`, `thread/compact/start`, and `turn/steer` exist in `codex-cli 0.172.0` schema and are documented as deferred follow-ups in `docs/master-roadmap.md`.

## 6. Transcript Selection & Navigation
- [ ] Start a streaming response and scroll upward → verify the viewport stays anchored instead of snapping to the bottom; click the floating scroll-to-end button to return.
- [ ] Open in-thread find (`Ctrl+F`), step matches forward/backward, and dismiss with `Escape`.
- [ ] Use the turn navigation rail to jump to earlier prompts.
- [ ] `Ctrl+click` a message, `Shift+click` another to select a range across blocks, press `Ctrl+C`, paste elsewhere to confirm text, and press `Escape` to clear highlight.
- [ ] Confirm code-block copy, message copy, tables, unified diffs, and dark-mode Mermaid diagrams (+ zoom modal).
- *Known limitation:* Character-level drag across arbitrary rendered Markdown spans is a documented backlog item.

## 7. Integrated Terminal
- [ ] Press ``Ctrl+` `` → confirm PowerShell opens without hanging and respects active workspace cwd.
- [ ] Test ANSI colors, Tab completion, arrow keys/command history, `Home`/`End`, and interactive CLI/REPLs (including alternate-screen apps).
- [ ] Drag across output cells (including after scrolling up) → press `Ctrl+C` → confirm selection copies and does **not** interrupt the shell.
- [ ] Press `Ctrl+C` with no selection during a running command → confirm SIGINT interrupts it.
- [ ] Test `Ctrl+Shift+V` paste, multiple tabs (confirm existing tabs keep their cwd when switching projects), resizing height, and closing tabs.
- [ ] Change **Default terminal shell** in Settings → Workspace, restart, verify both drawer height and shell preference persist on new tabs.

## 8. Usage Dashboard
- [ ] Check the footer mini 5h/weekly bars → confirm they represent **remaining** allowance (100% full, 0% empty, missing distinct outlined empty slot) and the redundant old usage icon is gone.
- [ ] Click the mini indicator (or `Ctrl+Shift+U`) → confirm Usage page auto-loads live rate limits on first visit and defaults to **Left**.
- [ ] Confirm rate-limit cadence pill and KPI strip match the dark canvas (no bright gray wash).
- [ ] Verify exact local reset date/time, countdown, and estimated shorter-window resets (labeled `est.`).
- [ ] Verify **Locally observed token history** (`Today` / `7d` / `30d`), KPI strip, bar chart, and model/project/conversation breakdowns stay distinct from account-wide telemetry.

## 9. Extensions (Skills, Plugins & MCP)
- [ ] Open Extensions (footer plug icon or `Ctrl+Shift+E`) → confirm Skills, Plugins, and MCP auto-fetch in live mode with a `"Loading…"` state while fetching (not `"No matching…"`).
- [ ] Confirm real skill file paths display where reported by Codex.
- [ ] Test searching, toggling a skill, refreshing, and plugin install/uninstall confirmation dialog (verify live uninstall uses backend, never preview text).
- *Known limitation:* Per-tool MCP names are not exposed by `codex::LibraryEntry` in the current adapter and stay empty rather than fabricated.

## 10. Settings & Persistence
- [ ] Verify app is permanently dark-mode only (no theme toggle, no Light/System controls).
- [ ] Verify UI scale (`Ctrl+=`/`-`/`0`), reduced motion, sidebar width, right-panel width, terminal height, default shell, and `Enter sends` all apply immediately and persist across restart.
- [ ] Confirm About section shows clean production copy with zero `"Phase 2"` / `"M5"` wording.

## 11. General UX
- [ ] Test keyboard-only navigation (`Ctrl+K`, `Ctrl+B`, `Ctrl+]`, ``Ctrl+` ``, `Ctrl+,`, `Ctrl+/`, `Escape` closing dialogs/popovers/selections).
- [ ] Resize window narrow (`< 768px`) → confirm responsive overlay sidebar & right panel behave smoothly.
- [ ] Verify focus visibility, contrast, truncation, and reduced-motion suppression.

## 12. Window, Tray & Shutdown Behavior
- [ ] Verify Win32 Snap Layouts hover on maximize button, minimize/restore, and clean shutdown.
- [ ] Confirm quitting Open Codex leaves zero orphaned `opencodex-ui-preview.exe`, `codex.exe`, or spawned shell processes.
- *Known parity note:* Verify whether Windows system tray hide-to-tray from older `PROJECT.md` notes is still desired (not currently active in default window close on `feat/gpui-frontend-rewrite`).

## 13. Performance & Responsiveness
- [ ] Confirm idle CPU stays negligible (`< 0.5%` frontend) and UI remains responsive during streaming, scrolling long conversations, drag-and-drop, and active terminal output.
- [ ] See recorded 15s process-tree benchmark results in `docs/master-roadmap.md` (Milestone H).
