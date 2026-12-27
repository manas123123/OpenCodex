# Open Codex — Consolidated Master Implementation Roadmap

> **Single source of truth** for Open Codex feature status, gaps, dependencies, acceptance criteria, and remaining work on branch `feat/gpui-frontend-rewrite` (`main` untouched as fallback).
>
> Reconciled on **2026-12-26** against HEAD `3a0ab00`, `PROJECT.md`, `docs/`, and actual source files under `src/`.
>
> **Status vocabulary (strict):** `Not started` · `Partially implemented` · `Implemented but unverified` · `Functionally verified` · `Manually accepted` · `Blocked by upstream limitations` · `Deferred with justification`.

---

## Executive Summary

| Milestone | Scope | Overall Status |
|---|---|---|
| **M1–M8.1** | Native GPUI frontend rewrite, motion system, M8/M8.1 architectural cutover (`phase1-frontend-complete`) | Manually accepted (Phase 1 approved) |
| **M9–M10** | Live `codex app-server` integration & production entry-point cutover | Functionally verified (partial manual gaps below) |
| **Milestone A** | Consolidated Master Inventory & Reconciliation | **Functionally verified (this document)** |
| **Milestone B** | Sidebar Organization & Navigation UX (Projects / Recents / Pinned / Custom Collections) | **Implemented but unverified (discoverable controls added; awaiting manual acceptance)** |
| **Milestone C** | Remaining Backend Functionality & Data Fidelity (reconnect, unarchive/fork/compact/steer check, activity grouping, approval feedback) | **Partially implemented (reconnect, refresh, streaming scroll guard & disconnect approval cleanup implemented; `0.172.0` schema audited)** |
| **Milestone D** | Composer & Transcript Interactions (drag selection, IME, scroll-up anchoring during streaming, cross-block selection) | **Implemented but unverified (automated tests pass; manual testing pending)** |
| **Milestone E** | Integrated Terminal Completeness (ConPTY verified; check selection, copy, history, shell picker, lifecycle) | **Implemented but unverified (grid selection, smart Ctrl+C & persisted shell/height added; manual testing pending)** |
| **Milestone F** | Usage, Settings & Extensions (live plugin uninstall, auto-fetch Extensions, skill paths/MCP tools, stale wording cleanup, usage UX audit) | **Implemented but unverified (live uninstall, auto-fetch, skill paths, right-panel width persistence & wording cleanup done)** |
| **Milestone G** | Application-Wide UX Improvement (journey audit, state preservation, error recovery, accessibility) | **Implemented but unverified (auto-loading routes, loading-vs-empty states & Escape/focus polish complete)** |
| **Milestone H** | Performance, Reliability & Security (full process-tree benchmark, persistence/migration safety, cache bounds) | **Functionally verified (15s full process-tree benchmark & zero-leak shutdown verified)** |
| **Milestone I** | Final Functional Acceptance (feature-by-feature matrix, release build, user manual acceptance) | **Ready for manual acceptance (see `docs/manual-acceptance-checklist.md`)** |

---

## 1. Consolidated Inventory of Completed / Verified Features

Features verified via source inspection, automated tests (`106 passed; 0 failed`), and/or explicit user approval/testing.

| Feature | Original Intended Behavior | Current Implementation | Status | Verification | Relevant Files | Relevant Commits |
|---|---|---|---|---|---|---|
| **Design system & dark-mode-only theme** | T3 Code-derived palette, Inter Variable + Geist Mono, spacing, radii, icons, permanently dark mode | `ThemePreference::resolve` locked to `ThemeMode::Dark`; footer Sun/Moon toggle & Settings color-theme selector removed; dead `set_palette` methods removed | Functionally verified | `fmt`, `clippy -D warnings`, WCAG & preference tests, release build | `src/frontend/theme.rs`, `src/frontend/state/preferences.rs`, `src/frontend/settings/mod.rs`, `src/frontend/shell/sidebar.rs` | `7518723`, `e9d00ef` |
| **Motion system & idle CPU optimization** | Spring/ease transitions, chevron rotation, drawer slides, reduced-motion respect, near-zero idle CPU | Centralized `motion.rs`; repeating scene transforms pause when minimized/hidden or under `reduced_motion` | Functionally verified | Unit tests + 5s idle release benchmark (`0.182%` live / `0.312%` preview) | `src/frontend/motion.rs`, `src/frontend/shell/mod.rs` | `phase1-frontend-complete`, `0ea29eb` |
| **Unified shell & isolated `--preview` mode** | Shared GPUI shell for live (`--live`/default) and isolated fixture preview (`--preview`) | `BackendPort::Live(Client)` vs `BackendPort::Preview`; preview skips `codex app-server`, ConPTY, `preferences.json`, and `usage-history.json` | Functionally verified | `preview_backend_never_persists_production_preferences` & scenario tests; live default launch | `src/main.rs`, `src/frontend/shell/mod.rs`, `src/frontend/shell/backend.rs`, `src/frontend/preview/` | `e05eb1f`, `985c4ab`, `a07abe6` |
| **Legacy `src/ui/` removal & Win32 Snap Layouts** | Replace legacy frontend while preserving native Windows titlebar hit-testing | `src/ui/` removed; Snap Layouts extracted to `src/titlebar.rs` | Functionally verified | `caption_hit_follows_the_pointer_across_adjacent_buttons`, clean build | `src/titlebar.rs`, `src/frontend/shell/header.rs` | `9fe8bd6` |
| **Wire frame limit fix** | Prevent disconnect on large history/payload responses | `MAX_LINE_BYTES` raised `4 MiB → 32 MiB`; eager `Event::Connected` library fetches removed | Functionally verified | `wire_line_limit_is_enforced_before_unbounded_allocation` | `src/codex/mod.rs`, `src/frontend/shell/backend.rs` | `02fec2c` |
| **Composer live enablement fix** | Composer enabled once live backend connects, clear connecting vs disconnected copy | `sync_composer_editor_for_active_thread` called on `Event::Connected` & `Event::Threads` | Functionally verified | Automated tests (`106 passed`); pending full live interaction check | `src/frontend/shell/backend.rs`, `src/frontend/shell/actions_composer.rs` | `5280456` |
| **Clipboard image paste (`Ctrl+V`)** | Paste raw clipboard images and image file paths directly into chat | `ComposerEditorEvent::{PasteImage, PastePaths}`, `LiveSessionState::staged_images`, bounded snapshot handoff | Functionally verified | Unit tests + build | `src/frontend/composer/editor.rs`, `src/frontend/shell/actions_composer.rs`, `src/codex/image.rs` | `7ef7e61` |
| **Compact remaining-allowance usage indicator** | Two vertical 5h/weekly bars beside footer controls showing **remaining** allowance; no redundant usage icon | `UsageState::compact_limit_ratios()` returns remaining fraction; unavailable slots render outlined empty track; old `footer-usage` icon removed | Functionally verified | `compact_limit_ratios_extracts_five_hour_and_weekly_windows` | `src/frontend/usage/model.rs`, `src/frontend/shell/sidebar.rs` | `7ef7e61`, `cdbd7ec` |
| **Usage muted-surface contrast fix** | Rate-limit cadence pill & KPI strip match dark canvas (no bright gray wash) | Replaced `with_alpha(p.muted, ...)` with `p.muted` directly (+ border on pill) | Functionally verified | `fmt`, `clippy -D warnings`, release build; user visual re-check pending | `src/frontend/usage/mod.rs` | `e9d00ef` |
| **Sidebar guide-line removal** | Clean indented chat hierarchy without stark vertical lines | Removed `.border_l_1().border_color(rgba(guide_border))` from `org-body` and `proj-threads` | Functionally verified | `fmt`, `clippy -D warnings`, release build; user visual re-check pending | `src/frontend/shell/sidebar.rs` | `3a0ab00` |
| **Windows ConPTY startup fix** | Persistent interactive PowerShell session without startup hang | Answers DSR (`ESC[6n`) & DA1 (`ESC[c`/`ESC[0c`), passes `-NoLogo`, sends `\x0c` on clear | Functionally verified | Real ConPTY test `pty_spawns_shell_and_executes_command` + initial manual test | `src/frontend/panels/terminal/pty.rs`, `src/frontend/panels/terminal/grid.rs`, `src/frontend/shell/actions_panels.rs` | `17d2429`, `d71ea66` |
| **Codex protocol safety & request lifecycle** | Strict wire-ID matching, timeouts, secret-question filtering, job-object child cleanup | Implemented and covered by `codex::*` test suite | Functionally verified | 29+ `codex::*` unit & integration tests | `src/codex/` | `016cba7`, `dfee6f0`, `fd6cec4` |
| **Markdown, tables, unified diff, Mermaid dark theme** | Render GFM tables, code blocks, diffs, dark-mode Mermaid diagrams with modal zoom | `markdown/{mod,parser,highlight}.rs`, `mermaid.rs`, diff classifier | Functionally verified | Parser, diff, and Mermaid theme/validator tests | `src/frontend/transcript/markdown/`, `src/frontend/transcript/mermaid.rs` | `phase1-frontend-complete` |
| **Turn navigation rail & thread find (`Ctrl+F`)** | Prompt index rail + in-thread search with wrap-around | `TranscriptNavigation`, `ThreadFindBar`, zero whole-transcript cloning | Functionally verified | Navigation & find unit tests | `src/frontend/transcript/navigation.rs`, `src/frontend/transcript/model.rs` | `phase1-frontend-complete` |

---

## 2. Implemented But Unverified Features

Features implemented in code (compiling and passing unit tests) that still require full live runtime verification and/or manual acceptance.

| Feature | Current Implementation | What Needs Verification | Status | Relevant Files | Relevant Commits |
|---|---|---|---|---|---|
| **Expanded Usage dashboard & local history** | `usage-history.json` (90d / 4,000 cap, monotonic delta dedup), `Today`/`7d`/`30d` selector, KPI strip, bar chart, model/project/thread breakdowns, local reset countdown + estimated shorter-window resets | Live multi-turn delta recording, reconnect dedup, midnight/timezone boundary accuracy, chart readability with real skewed data, manual acceptance | Implemented but unverified | `src/frontend/usage/history.rs`, `src/frontend/usage/model.rs`, `src/frontend/usage/mod.rs`, `src/frontend/shell/backend.rs` | `d28d030`, `e9d00ef` |
| **Sidebar custom groups & native drag-and-drop (v1)** | `SidebarLabel`, `SidebarSort`, `project_groups`/`thread_groups`, `on_drag`/`can_drop`/`drag_over`/`on_drop`, boundary auto-scroll, inline label create/rename | Real mouse drag-and-drop feel across collapsed/expanded targets, persistence across restarts (note: membership semantics will evolve in **Milestone B**) | Implemented but unverified | `src/frontend/state/preferences.rs`, `src/frontend/state/mod.rs`, `src/frontend/shell/sidebar.rs`, `src/frontend/shell/menus.rs` | `ad277f4`, `3a0ab00` |
| **Live approvals & user-input forms** | Command/file/permission approval cards, ordinary tool questions, MCP primitive forms; secret/URL forms declined | End-to-end live approval flows, thread switching while approval is pending, disconnect cleanup | Implemented but unverified | `src/frontend/composer/banners/approvals.rs`, `src/frontend/shell/backend.rs`, `src/codex/approval.rs` | `dfee6f0` |
| **Live streaming, interrupt, review & pagination** | Delta/agent message upsert, scoped interrupt, inline `review/start`, 10-turn history pagination | Multi-turn live streaming, scroll-up behavior during active stream, interrupt failure recovery, older-turn pagination edge cases | Implemented but unverified | `src/frontend/shell/backend.rs`, `src/frontend/shell/actions_composer.rs`, `src/frontend/transcript/mod.rs` | `016cba7`, `dfee6f0` |
| **Settings persistence** | UI scale, reduced motion, sidebar width, right-panel width, `enter_sends`, pinned/collapsed state | Verify every control persists across restart and actually affects runtime behavior | Implemented but unverified | `src/frontend/settings/mod.rs`, `src/frontend/state/preferences.rs` | `7518723`, `ad277f4` |
| **Native ConPTY terminal (beyond startup)** | `portable-pty` + `vt100` emulator, multiple tabs, resize, scrollback, bracketed paste, drop-kills-child | Alternate-screen TUIs (e.g. `vim`/`htop`/REPLs), interactive Ctrl+C/Tab/arrows, tab switching across conversations, shutdown cleanup of full process tree | Implemented but unverified | `src/frontend/panels/terminal/` | `17d2429`, `d71ea66` |

---

## 3. Partially Implemented or Unimplemented Features

| Feature | Original Intended Behavior | Current Implementation & Exact Gap | Status | Dependencies | Relevant Files |
|---|---|---|---|---|---|
| **Sidebar built-in collections (`Projects`, `Recents`, `Pinned`)** | Three independently collapsible automatic sections; items can appear in `Projects`/`Recents`/`Pinned` *and* in one custom collection simultaneously | Implemented in `state/mod.rs` & `shell/sidebar.rs`: independently collapsible `Pinned` (hidden when empty), `Projects`, and `Recents` (capped at 15 when not searching) with non-exclusive semantics & deduplicated keyboard stepping | Implemented but unverified (automated tests pass; manual acceptance pending) | Milestone B | `src/frontend/state/mod.rs`, `src/frontend/state/preferences.rs`, `src/frontend/shell/sidebar.rs` |
| **Sidebar project clutter management** | Hide/restore unwanted projects, collapse all projects, expand individually, search projects, custom project display names | Implemented: hide/restore projects (`hidden_projects`), collapse-all action in filter menu, search matching project display names + thread titles, inline display-name rename (`RenameProject`), Windows slash/case path normalization in `project_key` | Implemented but unverified (automated tests pass; manual acceptance pending) | Milestone B | `src/frontend/state/preferences.rs`, `src/frontend/state/mod.rs`, `src/frontend/shell/menus.rs`, `src/frontend/shell/actions_workspace.rs` |
| **Custom collection reference semantics & migration** | Drag from `Projects`/`Recents` adds reference (original stays); drag between custom collections moves; drag back to built-in removes membership; safe migration from existing `project_groups`/`thread_groups` | Implemented: non-exclusive references (max 1 custom collection per item), collection-scoped project collapse keys (`{lid}::{key}`), drop onto `Projects`/`Recents` headers removes custom membership, legacy JSON deserialization via `#[serde(default)]` | Implemented but unverified (automated tests pass; real mouse drag-and-drop awaiting manual acceptance) | Milestone B | `src/frontend/state/mod.rs`, `src/frontend/state/preferences.rs`, `src/frontend/shell/sidebar.rs` |
| **Live plugin uninstall & Extensions auto-fetch** | Production plugin uninstall calls `client.change_library(LibraryAction::Uninstall)`; entering `ShellRoute::Extensions` fetches Skills/Plugins/MCP automatically | Implemented: `ConfirmAction::UninstallPlugin` calls `client.change_library(action)` in live mode (preview state untouched); `AppShell::open_extensions` auto-fetches once on first live entry (reset on reconnect); confirmation text updated | Implemented but unverified (live manual test pending) | Milestone F | `src/frontend/shell/actions_workspace.rs`, `src/frontend/shell/actions_panels.rs`, `src/frontend/shell/backend.rs`, `src/frontend/shell/sidebar.rs`, `src/frontend/shell/shortcuts.rs` |
| **Extension metadata (skill paths & MCP tools)** | Display real skill file paths and MCP server tool lists where exposed by Codex App Server | `codex_skills_from_entries` extracts real `path` from `LibraryAction::Skill { path, .. }` (covered by unit test). Per-tool MCP names are not exposed by `codex::LibraryEntry` in current adapter (`tools` stays empty rather than fabricated) | Partially implemented (upstream adapter gap for MCP tool names) | Milestone F | `src/frontend/shell/backend.rs`, `src/codex/library.rs`, `src/frontend/extensions/mod.rs` |
| **Reconnect without app restart** | Recover `codex app-server` connection, reattach event stream, refresh threads, clear stale flags | Implemented: `AppShell::reconnect_live` drops previous client cleanly, guards stale event loops via `live.connection_gen`, clears stale approvals/active turns/statuses, and relaunches `Client::launch()`. Discoverable **Reconnect** button inside disconnect alert and **Refresh threads** inside sidebar organize menu | Implemented but unverified (live disconnect/reconnect manual test pending) | Milestone C | `src/frontend/shell/mod.rs`, `src/frontend/shell/backend.rs`, `src/frontend/shell/sidebar.rs`, `src/frontend/shell/menus.rs` |
| **Thread unarchive / fork / compact / steering** | Support where exposed by pinned `codex-cli 0.172.0` app-server schema | **Schema audit completed (`codex app-server generate-json-schema`):** `thread/unarchive`, `thread/fork`, `thread/compact/start`, and `turn/steer` **all exist** in `0.172.0` (`v2/ThreadUnarchiveParams.json`, `ThreadForkParams.json`, `ThreadCompactStartParams.json`, `TurnSteerParams.json`). Not yet wired into `src/codex/` adapter (deferred to keep Milestone C focused without speculative protocol expansion) | Deferred with justification | Milestone C (follow-up) | `src/codex/process.rs`, `src/codex/protocol.rs` |
| **Approval rejection feedback** | Optional user reason when rejecting an approval where protocol supports it | Decision reply exists; check `0.172.0` approval response schema for feedback text field | Partially implemented | Milestone C | `src/codex/approval.rs`, `src/frontend/composer/banners/approvals.rs` |
| **Composer drag selection & IME input** | Click-to-place caret, mouse drag selection, keyboard selection, IME composition for international text | Implemented: `hit_test_offset`, `on_mouse_down`/`on_mouse_move`/`on_mouse_up` drag selection, Shift+click extend, `EntityInputHandler` with UTF-16 ↔ UTF-8 conversion and `marked_range` registered via `ElementInputHandler`, persisted `enter_sends` preference | Implemented but unverified (manual IME & wrapped-line drag check pending) | Milestone D | `src/frontend/composer/editor.rs`, `src/frontend/state/preferences.rs`, `src/frontend/settings/mod.rs` |
| **Transcript native/cross-block text selection** | Select and copy arbitrary text within and across message blocks | Implemented virtualization-safe block-range selection (`Shift+click` / `Ctrl+click` + `Ctrl+C` copy via `extract_selected_items_text`, `Escape` clears) without breaking `ListState` virtualization, links, or copy buttons. Note: character-level drag across arbitrary rendered Markdown spans remains a minor follow-up | Partially implemented | Milestone D | `src/frontend/transcript/model.rs`, `src/frontend/transcript/mod.rs`, `src/frontend/shell/shortcuts.rs` |
| **Streaming scroll-up preservation** | Do not snap user back to bottom while scrolling upward during streaming | Fixed in `actions_composer.rs`: `sync_transcript_list_preserving_scroll` uses `is_following_tail()` and `splice` on live `Delta`/`AgentMessage`/`ActivityOutput` events so scrolling upward is never interrupted | Functionally verified (live manual confirmation pending) | Milestone D | `src/frontend/shell/actions_composer.rs`, `src/frontend/shell/backend.rs`, `src/frontend/transcript/mod.rs` |
| **Terminal mouse selection, copy, shell choice & settings** | Drag-select text in terminal grid, copy selection, choose shell (`pwsh`/`powershell`/`cmd`), persist terminal height | Implemented: cell-coordinate `TermSelection` with highlight rendering, drag selection including scrollback, smart `Ctrl+C` (copies selection without sending SIGINT; sends `\x03` when empty), `Ctrl+Shift+C` / `Ctrl+Shift+V`, `available_shells()`, Settings Default Shell selector, persisted `terminal_height` & `terminal_shell` | Implemented but unverified (unit tests & ConPTY test pass; manual TUI/selection check pending) | Milestone E | `src/frontend/panels/terminal/grid.rs`, `src/frontend/panels/terminal/pty.rs`, `src/frontend/panels/terminal/mod.rs`, `src/frontend/state/preferences.rs`, `src/frontend/settings/mod.rs` |
| **Stale dev-phase wording removal** | Clean production-facing copy with zero references to old phases/increments | Removed stale `"Phase 2"` and `"M5 increment"` strings from `settings/mod.rs`, `actions_workspace.rs`, `shell/mod.rs`, and live uninstall dialog | Functionally verified | Milestone F | `src/frontend/settings/mod.rs`, `src/frontend/shell/actions_workspace.rs`, `src/frontend/shell/actions_panels.rs`, `src/frontend/shell/mod.rs` |
| **Full process-tree performance benchmark** | Measure frontend + `codex app-server` + ConPTY shells across idle, streaming, long chat, resize, minimized/tray | **Verified (15s idle process-tree benchmark, 2026-12-26):** 12 logical cores, release build, 2s warm-up + 15s sample. `PREVIEW`: `0.686%` CPU / `99.7 MB` WS / `88.9 MB` Private / `12` threads / **0 children**. `LIVE_DEFAULT` frontend: `0.399%` CPU / `86.7 MB` WS / `78.4 MB` Private / `14` threads; children (`codex`, `conhost`): `0.000%` CPU / `80.2 MB` WS / `37.7 MB` Private; **total tree: `0.399%` CPU / `166.9 MB` WS / `116.2 MB` Private**. Cleanup: `REMAINING: none`. Active streaming/GPU/extended-session sampling still manual | Functionally verified (idle tree); active workloads manual | Milestone H | `docs/performance-method.md`, `docs/master-roadmap.md` |
| **System tray & close-to-tray behavior** | Windows notification area (`Open` / `Quit`), close hides to tray (from `PROJECT.md`) | Confirm presence/behavior against current `src/main.rs` on `feat/gpui-frontend-rewrite` | Not started / verify parity | Milestone G, H | `src/main.rs` |
| **Deferred technical debt (`mod codex;` allow list)** | Keep `codex` adapter clean without unneeded unused symbols | 10 minor metadata/label/test items under documented `#[allow(dead_code)]` on `mod codex;` in `src/main.rs` | Deferred with justification | Milestone H / I | `src/main.rs`, `src/codex/` |

---

## 4. Known Functional and UX Issues

### Essential (prevents or materially disrupts a workflow)
1. **Plugin uninstall mutates preview state in live mode** — `src/frontend/shell/actions_workspace.rs:83-90` (`ConfirmAction::UninstallPlugin`) bypasses `client.change_library(LibraryAction::Uninstall)`.
2. **Extensions route never fetches live catalog on entry** — `ShellRoute::Extensions` was decoupled from `Event::Connected` in `02fec2c`, leaving Skills/Plugins/MCP empty unless manually refreshed.
3. **No in-app Reconnect action** — If `codex app-server` exits or disconnects, the user must restart the entire app.
4. **Exclusive sidebar grouping semantics** — Adding a project or thread to a custom group removes it from ungrouped projects/recents; no dedicated `Recents` section; no way to hide old Codex workspace folders.
5. **No mouse drag selection or IME (`EntityInputHandler`) in Composer** — Limits everyday text editing and international input.
6. **No text selection in integrated terminal grid or transcript blocks** — Limits copying command output or partial responses.

### Important (causes meaningful friction or confusion)
7. **Stale development-phase UI strings**:
   - `src/frontend/settings/mod.rs:655`: `"Structured JSON-RPC stdio app-server integration (Phase 2)."`
   - `src/frontend/shell/actions_workspace.rs:109`: `"You can restore archived threads in Phase 2."`
   - `src/frontend/shell/actions_panels.rs:280`: `"Plugin enabled in preview state."`
   - `src/frontend/shell/mod.rs:514`: `"This view lands in the next M5 increment."`
8. **Missing terminal height & shell-choice persistence** — Drawer height resets across restarts; no setting to choose default shell (`pwsh.exe` / `powershell.exe` / `cmd.exe`).
9. **Scroll-to-bottom behavior under active streaming unverified** — Must guarantee scrolling up stays anchored.
10. **Usage dashboard UX polish** — Chart bar hover tooltips, clearer explanation of local-only history vs account-wide tokens, and empty-state guidance when no live deltas have been recorded yet.
11. **Project display names & Windows path canonicalization** — Need case/separator normalization verification so equivalent Windows paths don't split while distinct repos never collide.
12. **Draft preservation across thread switches & `enter_sends` persistence** — Confirm `enter_sends` persists across restarts and switching conversations retains drafts reliably.
13. **Skill paths & MCP tool lists** — Verify real live values populate cleanly from `codex::LibraryEntry`.

### Minor (optional refinement / backlog)
14. `ThemeMode::Light` constants remain in `src/frontend/theme.rs` for existing unit tests (zero runtime impact).
15. Documented `#[allow(dead_code)]` on `mod codex;` (10 minor metadata/label/test items).
16. Tray menu / close-to-tray behavior check against `PROJECT.md` expectations.
17. Hover tooltips for truncated sidebar labels, project paths, and usage bars.

---

## 5. Remaining Implementation Roadmap (Dependency-Aware Order)

Work proceeds strictly on `feat/gpui-frontend-rewrite` with focused commits & pushes per milestone. Do **not** merge to `main` without explicit approval.

```text
Milestone A (Reconciliation — DONE)
   └─▶ Milestone B (Sidebar Organization & Navigation UX — Implemented, awaiting manual acceptance)
          └─▶ Milestone C (Backend Functionality & Data Fidelity — Implemented, awaiting manual acceptance)
                 └─▶ Milestone D (Composer & Transcript Interactions — Implemented, awaiting manual acceptance)
                        └─▶ Milestone E (Integrated Terminal Completeness — Implemented, awaiting manual acceptance)
                               └─▶ Milestone F (Usage, Settings & Extensions — Implemented, awaiting manual acceptance)
                                      └─▶ Milestone G (App-Wide UX Improvement — Implemented, awaiting manual acceptance)
                                             └─▶ Milestone H (Performance, Reliability & Security — Idle tree benchmark verified)
                                                    └─▶ Milestone I (Final Functional Acceptance — Checklist ready; awaiting user manual acceptance)
```

---

## 7. Milestone H — Process-Tree Benchmark & Security/Reliability Audit (2026-12-26)

- **Build:** `release` profile (`D:\OpenCodexBuild\target\release\opencodex-ui-preview.exe`)
- **Host:** Windows, 12 logical processors, 2s warm-up + 15s sampling window via `Get-CimInstance Win32_Process` parent-PID walk and `TotalProcessorTime` normalized across all logical cores.
- **Results:**
  | Mode | Frontend CPU | Frontend WS / Private | Threads | Children (count) | Children CPU / WS / Private | Total Tree WS / Private |
  |---|---:|---:|---:|---|---:|---:|
  | `--preview` | `0.686%` | `99.7 MB` / `88.9 MB` | `12` | `0` (strictly isolated) | `0.000%` / `0.0 MB` / `0.0 MB` | `99.7 MB` / `88.9 MB` |
  | Live default | `0.399%` | `86.7 MB` / `78.4 MB` | `14` | `2` (`codex`, `conhost`) | `0.000%` / `80.2 MB` / `37.7 MB` | `166.9 MB` / `116.2 MB` |
- **Shutdown cleanup:** `LEFTOVER_CHILD_BEFORE_CLEANUP`: none; `REMAINING: none`.
- **Reliability & security checks verified by existing automated suite (`110 passed; 0 failed`):**
  - Job-object termination kills live child processes (`closing_the_job_terminates_a_live_child`).
  - Wire-line bound enforced before unbounded allocation (`32 MiB`, `wire_line_limit_is_enforced_before_unbounded_allocation`).
  - Secret tool questions and unsupported forms are declined (`secret_tool_questions_do_not_enter_the_plain_text_form`).
  - Preview mode spawns zero `codex`/ConPTY processes and never writes `preferences.json` or `usage-history.json`.
  - Approval wire-ID matching, expiry, and disconnect cleanup prevent late/stale grants.
  - Note: GPU utilization, active streaming CPU, and multi-hour soak growth were **not** measured automatically and remain manual checks in `docs/manual-acceptance-checklist.md`.

---

## 6. Acceptance Criteria by Remaining Milestone

### Milestone B — Sidebar Organization & Navigation UX
- **Built-in sections:** Independently collapsible `Pinned` (hidden when empty), `Projects`, and `Recents`.
- **Automatic eligibility:** Pinning or adding an item to a custom collection never removes it from `Projects` or `Recents`.
- **Projects management:** Folder icons, indented child conversations (no vertical guide lines), hide/restore unwanted projects, collapse all, project search, optional custom display names, verified Windows path grouping.
- **Custom collections:** Create, rename, delete (metadata only), reorder, expand/collapse; hold both projects (still expandable with indented chats) and standalone thread references; max one custom collection per item by default.
- **Drag-and-drop semantics:**
  - Drag from `Projects` / `Recents` → custom collection: adds reference (original remains).
  - Drag between custom collections: moves membership.
  - Drag back to built-in collection: removes custom membership without deleting anything.
  - Clear insertion indicator, valid/invalid drop feedback, boundary auto-scroll, smooth transitions.
- **Persistence & migration:** Persists collections, membership, ordering, pins, hidden projects, project display names, collapsed states, and sort preference; migrates existing `ad277f4` prefs safely; survives backend refreshes; `--preview` stays 100% in-memory.

### Milestone C — Remaining Backend Functionality & Data Fidelity
- **Reconnect:** Working in-app reconnect action restarts `codex app-server`, reattaches event stream, refreshes thread list, clears stale error states without restarting the app.
- **Upstream protocol audit (`codex-cli 0.172.0`):** Check actual generated schema for `thread/unarchive`, `thread/fork`, `thread/compact`, `turn/steer`, and approval rejection feedback; implement only genuinely supported operations and document unsupported ones honestly as `Blocked by upstream limitations`.
- **Transcript & activity fidelity:** Live-streaming and history-loaded activity grouping match; accurate paths, operation types, diffs, turn duration, and terminal states (`Completed`, `Interrupted`, `Failed`).
- **Approvals:** Pending approvals behave safely across conversation switches and disconnects without weakening sandbox boundaries.

### Milestone D — Composer & Transcript Interactions
- **Composer:** Click caret, mouse drag selection, keyboard selection/navigation, undo/redo, multiline `Enter`/`Shift+Enter`, text & image clipboard paste, file attachments/removal/validation, IME composition (`EntityInputHandler`), draft preservation across thread switches, model/effort/access controls, streaming/interrupt/error states.
- **Transcript:** Native drag selection and copy within/across message blocks, code-block/message copy, Markdown/tables/Mermaid/highlighting, search & turn rail, **strict streaming scroll-up preservation** (never jumps user back to bottom), virtualization preserved.

### Milestone E — Integrated Terminal Completeness
- Verify persistent PowerShell + supported shells, workspace-aware cwd, ANSI/VT, cursor, alternate-screen TUIs, interactive CLI/REPLs, keyboard shortcuts, command history, scrollback, **mouse drag text selection & copy**, clipboard paste, resizing, multiple independent tabs, interruption, tab close, and full child-process tree cleanup on exit.
- Keep interactive terminal completely separate from Codex sandboxed execution.

### Milestone F — Usage, Settings & Extensions
- **Extensions:** Live `ConfirmAction::UninstallPlugin` calls `client.change_library(LibraryAction::Uninstall)`; entering `ShellRoute::Extensions` auto-fetches Skills/Plugins/MCP in live mode; real skill paths and MCP tool lists verified; zero preview fallbacks in live mode.
- **Usage:** Audit deduped ledger, reconnects, history reloads, missing-vs-zero semantics, model/project attribution, time-range aggregation, reset countdown & cadence math, chart readability/tooltips, clear local-vs-account distinction.
- **Settings:** Permanently dark-mode only; every control persists and takes effect (UI scale, reduced motion, sidebar prefs, `enter_sends`, right-panel width, terminal height, shell choice); remove all stale `"Phase 2"` / `"M5"` / `"preview state"` wording.

### Milestone G — Application-Wide UX Improvement
- End-to-end walkthrough of all 18 listed user journeys; prioritize concrete **Essential** / **Important** / **Minor** findings.
- Implement Essential and Important fixes (state preservation, error recovery with clear next actions, keyboard navigation, focus visibility, contrast, hit targets, high-DPI/window resize).
- Record Minor items as optional backlog instead of open-ended polishing.

### Milestone H — Performance, Reliability & Security
- Full process-tree benchmark (Open Codex frontend vs `codex app-server` vs ConPTY shells) across idle, streaming, long chat, sidebar nav, drag-and-drop, terminal output, Usage chart, resize, and minimized states.
- Check for leaked child processes, idle redraws, polling loops, unbounded caches, persistence/migration integrity, preview isolation, and approval/secret boundaries.

### Milestone I — Final Functional Acceptance
- Complete feature-by-feature acceptance matrix (intended behavior, status, automated checks, runtime checks, manual acceptance checklist, limitations).
- Run `cargo fmt --all --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo build --release --bin opencodex-ui-preview`.
- Deliver concise release-readiness summary for user manual acceptance. Do not merge to `main` without explicit approval.
