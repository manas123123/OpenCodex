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
| Hide and show sidebar | Both directions verified via the preview's UI Automation toggle. Check scroll position, keyboard focus and active draft preservation in the live window. |
| New chat and recent list | Preview verifies opening a blank chat and accessing the draft. Live sidebar is title-only and consumes the first 50 recent chats. Verify ordering, deduplication, selected chat announcement, empty/error states and reconnect. |
| Open and resume existing chat | Check full history, implicit resume on send, two independent per-chat drafts, attachment retention and rapid chat switching. Initial history failure currently appears in sidebar status while the transcript shows its empty state. |
| Composer editing | The preview verifies semantic write and readback. GPUI's in-process input test verifies focus, Ctrl+V, keyboard selection, Ctrl+C/X/A, undo, redo and Shift+Enter using a private test clipboard. Unit tests cover undo selection restore, redo invalidation and one-step IME composition. Agent Desktop requires foreground focus for native keystrokes, so this leaves system clipboard interoperability, mouse selection and Windows IME unverified. |
| Send, stream and Stop | The live loopback test verifies failed-turn recovery, successful completion, readable partial text while the response remains open, Stop, retention of the streamed text and return of Send. Check duplicate sends, pre-acceptance Stop and uncertain acceptance. |
| Model and reasoning effort | Agent Desktop opens the model picker, selects GPT-6.2-Sol, sets Low effort and verifies the exact model ID and effort at the loopback provider. The trigger exposes its open state and current value. Verify default/reset, unavailable options and settings resolution on existing chats. |
| Image attachments | Agent Desktop verifies opening and cancelling the Windows picker. GPUI's in-process test verifies cancellation, staging the file returned by its picker double, and staging a bitmap from its isolated clipboard as separate draft attachments. The native file-name edit did not commit through Agent Desktop headlessly. Native file selection, system clipboard interoperability, removal, limits, rejected sends and image delivery to the loopback provider remain open. History currently shows no inline image previews. |
| History pagination and scrolling | Source uses ten-turn pages, a virtual list, an anchored prepend, a turn rail for loaded prompts, a scrollbar and a jump-to-latest animation. Verify at least three pages, page failure/retry, live follow mode, anchor restoration, previews, and end-of-history. The installed protocol has no prompt-only projection for the unloaded rail. |
| Transcript content and selection | Source renders formatted text, tables, code and activity. Verify grouping, interrupted notices, drag across messages, Select/Copy, accessible reading order and long-text fallback. Persisted tool items and Markdown link activation are absent. |
| Mermaid viewer | Verify inline sizes, expanded overlay, zoom/pan, source fallback, source copy and closing via Escape. Verify both supported syntax and render failure. |
| Shell and Windows | Verify app-wide zoom/reset and layout, caption actions and Snap, close-to-tray, minimize-to-taskbar, tray restore/Quit and App Server cleanup. Caption glyphs need semantic roles/actions verified. |
| Theme and accessibility | Verify readable contrast, focus order, visible focus, selected and disabled states, keyboard escape from overlays and accessible names/actions in both themes. |
| Performance and failure recovery | Run matched desktop trials for startup, sidebar navigation, long history and streaming. Verify raw-text retention, deadlines under blocked I/O, and recovery after uncertain sends. [Performance method](performance-method.md) |

## Remaining V1 work

Begin implementation here after reviewing the existing workflows. The broader inventory records upstream mappings and later capabilities.

- [ ] Add chat search, pagination, rename, archive, pins and project grouping. The verified schema candidate for search is title-only. Establish how the official app treats content matches before claiming search parity.
- [ ] Implement supported approvals, user input and sandbox selection. The current adapter declines supported approval requests and rejects other incoming request types.
- [ ] Add structured tool/progress and review workflows with server events and paged history. Verify ownership of workspace, Git, worktree, terminal and file preview actions.
- [ ] Display authoritative usage, context and rate-limit data, including unavailable and stale states.
