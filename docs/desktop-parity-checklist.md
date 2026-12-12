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

| Workflow | Implementation and verification |
| --- | --- |
| Hide and show sidebar | Agent Desktop verifies both directions in preview and live OpenCodex, including draft preservation in the live window. Scroll position and focus through the toggle remain open. |
| New chat and recent list | Agent Desktop verifies that opening New chat creates a blank draft and that new live fixture chats appear by title in the sidebar. Verify ordering beyond the fixture, deduplication, selected chat announcement, empty/error states and reconnect. |
| Open and resume existing chat | Agent Desktop verifies switching between two saved fixture chats, reading their distinct history, restoring each unsent draft, and sending with prior context and the same provider conversation key. Initial history failure is now shown in the transcript with a retry action even while the sidebar is hidden. Rapid switching, attachment retention across chats and live failure/retry are open. |
| Composer editing | The preview verifies semantic write and readback. GPUI's in-process input test verifies focus, Ctrl+V, keyboard selection, Ctrl+C/X/A, undo, redo and Shift+Enter using a private test clipboard. Unit tests cover undo selection restore, redo invalidation and one-step IME composition. Agent Desktop requires foreground focus for native keystrokes, so this leaves system clipboard interoperability, mouse selection and Windows IME unverified. |
| Send, stream and Stop | The live loopback test verifies failed-turn recovery, successful completion, readable partial text while the response remains open, Stop, retention of the streamed text and return of Send. Check duplicate sends, pre-acceptance Stop and uncertain acceptance. |
| Model and reasoning effort | Agent Desktop verifies GPT-6.2-Sol with Low effort at the loopback provider, then resets a separate new chat to its GPT-5.4 and Medium defaults. Verify unavailable options and settings resolution when reopening existing chats. |
| Image attachments | Agent Desktop verifies opening and cancelling the Windows picker. GPUI verifies staging a selected file and a bitmap as separate attachments, enforcing the file-count limit without losing existing images, and retaining both attachments after a send rejected before acceptance. Headless Agent Desktop could not commit a filename in the native dialog. Native file selection, system clipboard interoperability, removal and image delivery to the loopback provider remain open. History currently shows no inline image previews. |
| History pagination and scrolling | An in-process GPUI test drives keyboard navigation through three fixture pages, verifies exact older-page cursors, skips duplicate requests, retries a failed page, preserves the visible anchor and stops requesting at the end of history. End restores tail following. Native wheel scrolling, scrollbar dragging, turn rail previews and jump animation still need live checks. The installed protocol has no prompt-only projection for the unloaded rail. |
| Transcript content and selection | GPUI verifies dragging across messages and copying the selected text in reading order to its isolated clipboard. Agent Desktop verifies readable assistant text and the retained partial reply after Stop. Verify tables, code, activity grouping and long-text fallback. Persisted tool items and Markdown link activation are absent. |
| Mermaid viewer | A real loopback reply opens the native overlay through Agent Desktop. The fixture checks zoom-in, zoom-out, Fit, exact source and Close. GPUI tests valid raster output, invalid syntax, copying source and Escape. Inline sizing, panning and the visual failure state still need live inspection. |
| Shell and Windows | GPUI verifies app zoom in, out and reset. Agent Desktop verifies maximize, restore to the original dimensions and minimize on the preview. Agent Desktop sent Close to a disposable live instance, then timed out waiting for exit. An independent process and window check confirmed the window was hidden and the process was still running, as required for close-to-tray. Caption hit testing, Snap, taskbar reopening and the tray Open and Quit commands still need live checks. |
| Theme and accessibility | Agent Desktop verifies theme switches and named actions in both directions. Verify visual contrast, focus order, visible focus, selected and disabled states across the app. |
| Performance and failure recovery | Run matched desktop trials for startup, sidebar navigation, long history and streaming. Verify raw-text retention, deadlines under blocked I/O, and recovery after uncertain sends. [Performance method](performance-method.md) |

## Remaining V1 work

Begin implementation here after reviewing the existing workflows. The broader inventory records upstream mappings and later capabilities.

- [ ] Add chat search, pagination, rename, archive, pins and project grouping. The verified schema candidate for search is title-only. Establish how the official app treats content matches before claiming search parity.
- [ ] Implement supported approvals, user input and sandbox selection. The current adapter declines supported approval requests and rejects other incoming request types.
- [ ] Add structured tool/progress and review workflows with server events and paged history. Verify ownership of workspace, Git, worktree, terminal and file preview actions.
- [ ] Display authoritative usage, context and rate-limit data, including unavailable and stale states.
