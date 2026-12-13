# OpenCodex desktop parity checklist

The functional reference is the installed Windows ChatGPT desktop app in its Codex workspace. Treat an observed accessibility control, an observed interaction, and verified App Server support as distinct evidence. [Broader desktop inventory](desktop-feature-inventory.md)

## Agent Desktop

- Windows setup verified with Vercel Agent Desktop 1.4.1 and UI Automation in the interactive user session. The CLI is a development tool installed outside this repository. [Upstream repository](https://github.com/vercel-labs/agent-desktop)
- Use window-scoped, headless accessibility snapshots and fresh element references. Verify the resulting app state after each action. Capture screenshots only when a visual question requires them. Keep raw desktop captures and traces outside the repository.
- Build OpenCodex, then run the preview smoke test against a release executable dedicated to testing. It opens a local draft and uses the simulated turn flow, so the test needs no credentials or model calls.

```powershell
./scripts/test-desktop-preview.ps1 -Executable <path-to-release-test-executable>
python scripts/test-desktop-live.py --executable <path-to-release-test-executable>
```

The live test starts the installed official App Server with a disposable `CODEX_HOME` and a loopback model provider. The fixture does not require a model account or spend credits. It exercises the available GPT-6.2-Sol catalog entry, the transcript during and after streaming, and opening and cancelling the native Windows attachment picker. The script requires the native Agent Desktop executable. Pass `--agent-desktop` if it is installed outside the default Windows x64 npm path. [Upstream Codex SDK fixture reference](https://github.com/openai/codex/blob/main/sdk/python/tests/app_server_harness.py)

## Observed official Windows baseline

- [x] The official app exposes a writable `Work with Codex` text field, named New chat and Search controls, sidebar visibility controls with state, and accessible composer attachment menus.
- [x] The official composer exposes the current model and effort together (observed `GPT-6.2 Sol Medium`) and separately exposes `Attach files or connect apps`. Agent Desktop denied both menu expansions headlessly before delivering either action. The user's visual references cover the open menus.
- [x] Activating **Hide sidebar** changes the tree to **Show sidebar**, whose state is collapsed. Agent Desktop's headless policy refused the inverse Expand action as foreground-taking.
- [ ] Verify unsent workflows in a disposable official draft where headless policy permits. Inspect sending, streaming, interruptions and turn failures through documentation and upstream source. Exercise them locally in OpenCodex. Submit no prompts in the official desktop app.
- [ ] Verify search scope, project grouping, chat management, transcript navigation, and review panels in the official app.

## Existing OpenCodex workflows

### Manual Windows review

The user reported passing the manual checks in an isolated Windows review build with a seeded 22-turn chat and a localhost-only provider. The fixture log recorded the diagram and slow-stream prompts and two attachment requests carrying one and two images. It did not record the literal `fixture image` text, so the exact text-plus-image request still needs a targeted check. The reviewed process was still running when subsequently observed, so process exit from tray Quit is unconfirmed. IME composition was optional and was not individually confirmed.

| Workflow | Implementation and verification |
| --- | --- |
| Hide and show sidebar | Agent Desktop verifies both directions in preview and live OpenCodex, including draft preservation in the live window. Scroll position and focus through the toggle remain open. |
| New chat and recent list | Agent Desktop verifies that opening New chat creates a blank draft and that new live fixture chats appear by title in the sidebar. Verify ordering beyond the fixture, deduplication, selected chat announcement, empty/error states and reconnect. |
| Open and resume existing chat | Agent Desktop verifies switching between two saved fixture chats, reading their distinct history, restoring each unsent draft, and sending with prior context and the same provider conversation key. Initial history failure is now shown in the transcript with a retry action even while the sidebar is hidden. Rapid switching, attachment retention across chats and live failure/retry are open. |
| Composer editing | The preview verifies semantic write and readback. GPUI tests cover shortcuts, selection, undo/redo and composition. The user confirmed native mouse selection, text clipboard shortcuts and focus traversal in the manual review. Confirm native IME separately. |
| Send, stream and Stop | The live loopback test verifies failed-turn recovery, successful completion, readable partial text while the response remains open, Stop, retention of the streamed text and return of Send. The manual slow-stream check passed, with one matching request recorded after the rapid Send check. Check pre-acceptance Stop and uncertain acceptance. |
| Model and reasoning effort | Agent Desktop verifies GPT-6.2-Sol with Low effort at the loopback provider, then resets a separate new chat to its GPT-5.4 and Medium defaults. Verify unavailable options and settings resolution when reopening existing chats. |
| Image attachments | Agent Desktop verifies opening and cancelling the picker. GPUI verifies file and bitmap staging, the file-count limit, and retention after a rejected send. The user confirmed native file selection, bitmap paste and removal. The local provider log independently confirms image delivery. The exact text-plus-image request remains open as noted above. History currently shows no inline image previews. |
| History pagination and scrolling | GPUI verifies three pages, exact cursors, duplicate suppression, retry, anchor preservation, end-of-history and following the latest messages. The manual review passed native wheel paging through the seeded chat, scrollbar dragging, turn rail previews and the animated return to the latest message. The installed protocol has no prompt-only projection for the unloaded rail. |
| Transcript content and selection | GPUI verifies dragging across messages and copying in reading order. Agent Desktop verifies readable assistant text and the retained partial reply after Stop. Tables and code passed the manual formatting check. Activity grouping and long-text fallback remain open. Persisted tool items and Markdown link activation are absent. |
| Mermaid viewer | Agent Desktop verifies opening the overlay, zoom, Fit, exact source and Close. GPUI verifies valid raster output, invalid syntax, copying source and Escape. The manual review passed inline rendering, panning, the visual source fallback, Fit and Escape. |
| Shell and Windows | GPUI verifies app zoom in, out and reset. Agent Desktop verifies maximize, restore and minimize on the preview and independently confirmed close-to-tray on the live instance. The user reported passing the Snap, taskbar reopen and tray checks. Tray Quit process exit still needs confirmation as noted above. |
| Theme and accessibility | Agent Desktop verifies theme switches and named actions in both directions. Verify visual contrast, focus order, visible focus, selected and disabled states across the app. |
| Performance and failure recovery | Run matched desktop trials for startup, sidebar navigation, long history and streaming. Verify raw-text retention, deadlines under blocked I/O, and recovery after uncertain sends. [Performance method](performance-method.md) |

## V1 approvals, review and usage

| Workflow | Implementation and verification |
| --- | --- |
| Sandbox and approvals | Read-only is the default. The composer exposes read-only with approvals and workspace write with approvals. The live loopback fixture exercised one denied and one explicitly approved command, and read back the resulting tool output. Protocol tests cover single-use response IDs, expiry on turn completion, validator behavior, and turn-scoped grants. File and permission prompts use one-time decisions. |
| Questions and MCP forms | Tool questions support choices and scoped free-text answers. MCP forms support primitive text, number, boolean and single-choice fields with validation and optional omissions. Protocol tests verify reply formatting and refusal of secret questions without a secure input. Advanced MCP forms and URL elicitation are declined. Live tool-question and MCP provider round trips still need fixtures. |
| Structured activity and review | Completed commands and reasoning summaries fold into the expandable work summary. Failed or declined activity, file diffs, and review results stay visible in the transcript. The same summary runs after a live turn and when loading history. Agent Desktop read a real command output and a file change that App Server applied in a disposable workspace. It also started a custom inline review and read its completed card. The review picker also offers uncommitted changes, base branch and commit targets. Those three target modes have wire-format tests. |
| Usage and context | The sidebar displays reported account windows, lifetime tokens, the model context window and per-chat token breakdown. The loopback provider supplied a 300-minute window at 11% used and a request with 16 total tokens. Agent Desktop verified both values in the live sidebar. Parser tests distinguish unavailable values from reported zero. A signed-in account's quota and lifetime readings are outside this fixture. |

## Native v0 migration

The evidence above describes the earlier shell. The latest shell uses the user's React source as its design reference. Native visual and full interaction review is pending for this build. The Rust suite passed 60 tests. The separate live loopback test asserted exact draft text and an image in the same provider message. The installed server also returned live rate windows and a lifetime token total without starting a turn.

| Workflow | Scope and verification |
| --- | --- |
| Workspace chrome and layout | Source-derived theme tokens, Geist fonts, title bar, sidebars, conversation, composer, and status strip. Verify caption hover, Snap, narrow-window drawers, overlay placement and whole-window zoom manually. |
| Project and thread navigation | Native folder picker, project-scoped new drafts, recent-title search, pins, rename and archive. Search covers the recent list. Archived browsing and list pagination remain open. |
| Composer and transcript | Existing streaming, scoped Stop, review, approvals, paged history, continuous selection and Mermaid viewer remain connected. The new shell adds draft attachment previews and file drop. Verify both in the native window. |
| Settings and usage | Local appearance, panel dimensions, workspace bindings and composer preferences persist. The usage sidebar shows quota bars and reset times, a context ring, a thread token mix, and a separate lifetime total. The chart tests cover small nonzero usage and avoid counting cached input or reasoning output twice. Verify native rendering, preference persistence, system theme, and reduced motion in the window. |
| Terminal | The Terminal drawer is open at startup and retains its visibility across chat switches. It runs read-only workspace commands through App Server. The live Windows server returned the expected PowerShell output and working directory using its default output limit. Open PowerShell launches a separate interactive shell. |
| Libraries | App Server-backed skills, plugins and registered MCP inventory. Skill toggles and eligible plugin actions use App Server methods. Verify actual configuration changes in an isolated Codex home. Desktop automation scheduling remains unavailable through the supported App Server. |

Continue recording resource measurements for the real Windows scenario. The rendering implementation keeps the existing virtual transcript, bounds file and command output, and loads workspace and library data on demand.
