# Codex desktop feature inventory

**Status:** First-stage inventory, 2026-12-09. Functional baseline is the official Windows desktop app, installed here as `OpenAI.Codex` 26.1201.5006.0. This inventory is deliberately broader than the first OpenCodex release. It maps documented app behavior to the locally installed `codex-cli 0.172.0` App Server's default generated schema. A method in a schema is **candidate coverage**, not proof that the full desktop interaction is public, stable, or suitable for our client. Direct visual walkthrough of the installed app and operation-level probes remain required before declaring parity.

Evidence: [desktop changelog](https://learn.chatgpt.com/docs/changelog), [projects and chats](https://learn.chatgpt.com/docs/projects), [local environments](https://learn.chatgpt.com/docs/environments/local-environment), [worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees), [code review](https://learn.chatgpt.com/docs/code-review), [scheduled tasks](https://learn.chatgpt.com/docs/automations), [plugins](https://learn.chatgpt.com/docs/plugins), and the [App Server protocol](https://learn.chatgpt.com/docs/app-server). Local contract evidence was generated with `codex app-server generate-json-schema -o <temporary-directory>`; it contains 110 client request variants, 10 server request variants, and 87 server notification variants without `--experimental`. Some variants may still be legacy, conditional, or unusable in our context.

**Mapping:** `Server` = corresponding method/event exists in the local default schema; `Host` = desktop client responsibility or separate service; `Mixed` = both; `Gap` = no verified supported route yet. A listed route is a research lead, not an implementation commitment. `Later` means documented baseline capability that is outside the initial native conversation slice and needs scope review.

## Chats and navigation

| Baseline capability | Candidate upstream route | Mapping / question |
| --- | --- | --- |
| Start, open, resume chats | `thread/start`, `thread/read`, `thread/resume` | Server; confirm desktop metadata and source filtering. |
| Thread list, recent order, pagination | `thread/list`, `thread/turns/list`, `thread/items/list` | Server; use paginated history for long chats. |
| Search chats by title | `thread/list.searchTerm` | Server; documented as title fragment and case sensitive. |
| Search conversation content and branch names | No corresponding search request in default schema | Gap; app may own index or use private service. Do not claim parity from title search. |
| Rename chats | `thread/name/set` | Server; verify updates across clients. |
| Archive, unarchive, delete | `thread/archive`, `thread/unarchive`, `thread/delete` | Server; destructive UI and reconciliation are Host. |
| Fork a chat, including a point in history | `thread/fork` | Server; UI history selection is Host. |
| Custom sections and moving chats | `threadSection/*`, `thread/section/move` | Mixed; determine how desktop pins map to sections. |
| Unlimited pins and sidebar order | Sections and section ordering may help | Mixed; verify limits and sync. Keep separate metadata only if server semantics do not fit. |
| Projects, multiple attached folders, primary folder | Thread/project notifications exist; no complete project CRUD in default schema | Gap/Mixed; app-level project store and filesystem ownership need investigation. |
| Local, worktree, and cloud chat environments | Thread creation parameters and environment events cover parts | Mixed/Later; cloud and remote ownership need separate study. |
| Move a chat between local and worktree | No clear stable single method | Gap/Later; inspect desktop handoff behavior. |
| Quick chat without a project | `thread/start` may support no cwd | Mixed; confirm creation defaults and product behavior. |
| Read/unread status, nested agents, queued work | `thread/readState/changed`, `thread/queue/changed`, parent filters may be gated | Mixed; inspect app surfaces and contract. |
| Goals and long-running objectives | `thread/goal/set|get|clear`, goal notifications | Server; verify access and lifecycle semantics. |

## Turns, composer, and transcript

| Baseline capability | Candidate upstream route | Mapping / question |
| --- | --- | --- |
| Start, stream, stop, resume a turn | `turn/start`, `turn/interrupt`, item/turn notifications | Server; UI owns rendering and uncertain-outcome recovery. |
| Mid-turn steering and queued follow-ups | `turn/steer`; queue notifications | Server/Mixed; confirm behavior of both modes. |
| Model and reasoning selection | `model/list`, `turn/start` options | Server; use current catalog and provider capabilities. |
| Plan mode and plan updates | Turn options, `turn/plan/updated`, item deltas | Server/Mixed; verify visible mode controls. |
| Attach files and images | `thread/attachment/*`, `turn/start` input types | Server/Mixed; distinguish persistent thread attachments from prompt inputs. |
| Skill and plugin mentions in composer | `skills/list`, `plugin/*`, `app/*` | Mixed; completion UI and availability policy need inspection. |
| Approve commands, file edits, permissions | `item/*/requestApproval`, response envelope | Server; UI must preserve all choices and exact scope. |
| User input and MCP elicitation | `item/tool/requestUserInput`, `mcpServer/elicitation/request` | Server; UI must distinguish question types. |
| Tool calls, progress, command output, diffs | Item, output delta, and `turn/diff/updated` events | Server; bound render work and avoid data loss. |
| Reasoning summary, warnings, errors | Reasoning-summary, warning, error events | Server; show only content/policy actually supplied. |
| Context compaction and token use | `thread/compact/start`, token usage notifications | Server; do not infer missing values. |
| Full transcript with Markdown, code, images, links | Thread/item data | Mixed; parsing, safe display, copy, selection, and scrolling are Host. |
| Voice dictation or realtime voice | `thread/realtime/*` notifications, no verified stable start route in default schema | Gap/Later; do not assume audio parity. |
| Conversation notifications and completion alerts | Turn/status events | Mixed; desktop notification policy is Host. |

## Code and workspace

| Baseline capability | Candidate upstream route | Mapping / question |
| --- | --- | --- |
| Review uncommitted, branch, or commit changes with Codex | `review/start` | Server; review pane is Host. |
| Staged/unstaged/commit/branch/last-turn diff views | `turn/diff/updated` covers last turn only | Host/Mixed; Git status and other diffs need verified local implementation. |
| Inline diff comments and line-specific follow-up | No dedicated stable comment route identified | Host/Mixed; map comments into prompts without mutating Git unexpectedly. |
| Stage, unstage, revert, commit, push | No general stable Git UI API identified | Host/Later; design safety and Git ownership before implementation. |
| Worktree creation, switching, cleanup | No complete worktree API in default schema | Host/Later; use Git with explicit lifecycle and safety rules. |
| Integrated terminal and process control | `command/exec*` exists; `process/*` documented experimental | Mixed/Later; determine sandbox and permission semantics before choosing either. |
| File tree, preview, and edit | `fs/*` methods exist | Mixed/Later; verify whether methods meet desktop behavior and security needs. |
| Local environment setup scripts and actions | Desktop `.codex` configuration; no full stable UI route identified | Host/Later. |
| Multiple repositories in one project | No full project composition route identified | Host/Later; review cross-repo Git policy. |
| Cloud/remote development, SSH, WSL | Partial thread/environment support; separate cloud services | Gap/Later; Windows-first local scope remains primary. |
| Linked pull requests and CI review | No complete public app-server route identified | Gap/Later; may require a separate connected service. |

## Extensions, account, settings, and background work

| Baseline capability | Candidate upstream route | Mapping / question |
| --- | --- | --- |
| Skills, hooks, and MCP status | `skills/list`, `hooks/list`, `mcpServerStatus/list` | Server; UI is Host. |
| Plugin discovery, install, removal, sharing | `plugin/*`, `marketplace/*`, `app/*` | Server/Mixed; verify auth and capability gates. |
| MCP OAuth and resources | `mcpServer/oauth/login`, `mcpServer/resource/read` | Server; browser handoff UI is Host. |
| Account sign-in, logout, workspace notices | `account/*`, gateway OAuth routes | Server; Codex owns credentials. |
| Model providers and supported capabilities | `modelProvider/*`, `model/list` | Server; configuration UI is Host. |
| Sandbox/permission profiles and Windows setup | `permissionProfile/list`, `windowsSandbox/*`, turn options | Server/Mixed; never reimplement enforcement. |
| Config, requirements, and experimental features | `config/*`, `configRequirements/read`, `experimentalFeature/*` | Server; protect unsupported options. |
| Rate limits, usage stats, token activity | `account/rateLimits/read`, `account/usage/read`, token events | Server; freshness and unknown states are Host. |
| Scheduled tasks and runs | No complete stable app-server scheduling route identified | Gap/Later; desktop app service, not a presumed harness feature. |
| Remote control and mobile handoff | No complete stable route in default schema | Gap/Later. |
| Settings, shortcuts, sidebar organization, app updates | Some config and thread methods; remaining UI state | Mixed/Host; retain app-specific metadata separately. |
| Feedback and diagnostics | `feedback/*`, warnings and errors | Mixed; privacy and user consent need review. |

## Next verification pass

1. Walk the installed desktop app's visible menus, settings, composer, transcript, sidebar, review pane, and background views; record version, screenshots or notes, and exact interactions. The current computer-use skill forbids automating the ChatGPT desktop app UI, so this requires an allowed direct observation path or a user-supplied walkthrough. Published documentation and first-party app tools provide useful evidence but do not replace that walkthrough.
2. Probe the locally installed App Server with harmless read-only requests and inspect response semantics. For effectful operations, use a disposable test home and controlled fixture before recording support.
3. Mark each row `verified`, `conditional`, `unsupported`, or `deferred`, and record the lowest-cost owner. Revisit the module design only after this map has stable ownership.

This file is a capability map, not a promise to build every desktop feature in the first release. Any deliberate scope difference needs explicit review against the product baseline.
