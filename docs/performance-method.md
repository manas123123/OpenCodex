# Continuous performance baseline and checks

**Objective:** compare a native OpenCodex frontend with the official desktop app under the same Windows conditions. Measure the frontend alone and the whole app process tree. This is a measurement protocol, not a numerical target or a completed benchmark.

## Measurements

| Measure | Frontend scope | Complete scope |
| --- | --- | --- |
| RAM | Frontend private bytes and working set; record peak during each scenario | Sum private bytes and working sets of the UI process and descendants, with child breakdown |
| CPU | Process CPU time delta divided by wall time and logical processors; idle and active | Sum the same deltas across the process tree, including App Server |
| Disk | OpenCodex binary/assets, its own local metadata and cache, write growth | Plus shared Codex home as a **separate** reported scope, never counted as OpenCodex-owned storage |
| Disk I/O | Read/write byte deltas and operations during scenario | Sum across UI and child process tree |
| Latency | Launch-to-first-window, input-to-UI-response, navigation, scroll frame time, theme switch | Submit-to-first-server-event, first-visible-update, approval round trip, stream completion |

Use Windows process counters and timestamps recorded by a small benchmark harness once the Rust toolchain exists. For the official app, distinguish the main UI process, helper/renderer processes, bundled Codex processes, and unrelated app processes. Working-set sums can double-count shared physical pages, so private bytes are the primary per-process allocation comparison; report both with definitions. For disk I/O use interval deltas, not lifetime totals. For latency report median and p95 from repeated runs, with failures and outliers retained. Keep the same hardware, power mode, DPI, network condition, Codex account/model where possible, content fixture, and cold/warm state. Record tool and app versions.

## Scenario set

For a repeatable sidebar/transcript run, select the same chat with at least 20 turns in both OpenCodex builds and in Codex Desktop. Sample 10 seconds with the latest messages visible, then sample 30 seconds while loading the first older batch, jumping back to the latest message, and switching to a short chat. Repeat three times. Record time to visible history, whether the scroll anchor moves, and whether memory returns toward the short-chat baseline. Use the main window's PID with `scripts/measure-process-tree.ps1 -RootProcessId <pid> -Seconds 30 -Scenario 'load older and switch'`. It emits a JSON counter sample for the frontend and descendants. Treat I/O as Windows process transfer counts, which can include pipes and devices. If processes enter or leave the tree during the interval, the deltas only cover the processes sampled at both endpoints.

1. **Cold and warm launch:** first usable window and first navigable chat list.
2. **Idle:** no active turn, stable window for a fixed period; measure CPU, RAM, wakeups if available, and writes.
3. **Navigation:** switch among short and long chats, search, open a project, and return.
4. **Long history:** scroll a fixed large transcript and expand a large tool result; record frames and memory growth.
5. **Streaming:** send a controlled prompt or replay a deterministic event fixture; separate server/network latency from frontend render latency.
6. **Approval:** show, choose, and resolve each supported approval type without losing input focus.
7. **Long session:** repeat navigation and turns; check retained memory and local-data growth after closing views.

Run the relevant scenarios at each UI or protocol milestone and after any change touching rendering, caching, event handling, or storage. Keep trend data in a compact machine-readable results file when implementation begins; compare against both the previous OpenCodex build and the official-app baseline. Investigate regressions before adding visual effects or more caching. A new feature is not accepted because it passes functional tests while exceeding an agreed resource budget.

## Environment observations, not benchmark results

A 3.16-second sample of the release preview during the accessibility and composer work reported 80.5 MiB private bytes, 60.1 MiB working set, 0.289% average machine CPU, and no reported read/write transfer bytes. The executable was 22,527,488 bytes. This sample excludes App Server and provides no matched comparison against Codex Desktop.

During startup of the live loopback fixture, a 2.30-second sample reported 79.8 MiB private bytes and 0.226% average machine CPU for the frontend. The full process tree reported 216.8 MiB and 0.396%, with 4.68 MB read and 7.03 MB written in Windows transfer counts. Several Git helper processes were active in that tree, so this is an initialization sample. It does not establish idle footprint or interaction latency.

A 2.26-second sample during the existing-workflow fixture reported 81.3 MiB private bytes in the frontend and 126.3 MiB in the full tree. Both reported 6.93% average machine CPU during the sampled UI Automation activity. Windows reported about 1.03 MB read and 0.19 MB written in both scopes. The release executable was 22,519,296 bytes. This was a single active sample with no matched official-app trial or measured interaction latency.

The next release checkpoint was 22,592,512 bytes. A 3.31-second sample taken during OpenCodex startup measured 79.9 MiB private bytes in the UI and 137.3 MiB across the process tree, with 0.354% and 5.508% machine CPU respectively. The UI recorded no transferred bytes and the tree recorded 30.04 MB written. A separate 3.22-second observation of the already-running official Codex window measured 343.4 MiB private bytes for its root process and 2,268.6 MiB across descendants, with 0% and 5.176% machine CPU and 4.00 MB read / 0.56 MB written across that tree. The official sample includes existing work and helpers, and the OpenCodex sample includes initialization. These observations do not establish an idle baseline, a performance ranking or interaction latency.

The audit repair check used the installed App Server to read the same recent and older 10-turn pages three times. The pages had disjoint turn IDs on every run. Median round trips were 54.5 ms for the recent page and 48.5 ms for the older page. The largest response was 1,081,203 bytes. These measurements include request, server processing, pipe transfer, and client JSON decoding. The matched desktop scrolling and streaming scenarios still require manual interaction in both apps.

The audit repair release executable was 22,187,520 bytes. In one 5.2-second startup sample, private bytes were 84.6 MiB for the frontend and 117.4 MiB for the process tree. CPU averaged 0.925% and 2.700% of machine capacity, respectively. Windows reported approximately 0.28 MB read and 0.02 MB written for the frontend, and 30.02 MB read and 2.79 MB written for the tree. This sample includes initialization and is a startup observation.

On 2026-12-09 the installed Microsoft Store package reported version `26.1201.5006.0`; the shell CLI reported `codex-cli 0.172.0`. A one-time filesystem scan found approximately **1,622.5 MB** in the installed package (2,919 files), **850.9 MB** in its app-local package directory (11,068 files), and **6,694.5 MB** in the shared `.codex` home (8,652 files). These are uncontrolled installed-state observations; the shared home includes persistent Codex data and is not a fair measure of UI footprint. The running app also contained this active chat and multiple helper processes, so its instantaneous CPU/RAM figures are not an idle baseline. Controlled workloads and repeated samples are still required before setting budgets.

## First gallery checkpoint

On 2026-12-09, the GPUI 0.3.0 gallery built in Rust **release** mode on this Windows machine (Intel Core i5-11260H, 6 cores/12 logical processors, 15.7 GiB RAM). Its executable was **15,332,352 bytes (14.62 MiB)**, including the two bundled OFL font files. A single foreground, no-interaction sample after launch measured the **frontend process only** for 12.11 seconds: working set **99.4 MiB**, private bytes **84.3 MiB**, CPU delta below the process counter's displayed resolution (**0% of one logical core**), and zero reported read/write transfer deltas. This is a first diagnostic checkpoint, not a stable idle distribution or an official-app comparison. It excludes App Server, startup latency, UI interactions, and shared Codex data; future checkpoints will use repeated controlled samples and full process-tree accounting.

## First live-client checkpoint

The v1 review binary measured **20.79 MiB** on disk. A **10.12 s** open-window sample shortly after launch measured **78.34 MiB private bytes / 107.23 MiB working set** for the frontend and **109.15 MiB private bytes / 187.63 MiB working set** for the process tree. CPU was **0.36% of machine capacity** for both scopes. The frontend reported zero read and write transfer bytes during that interval. The full tree reported **102,400 read bytes and 172,640 written bytes**. This is a startup checkpoint with a fresh window. The matched long-chat, streaming, and hidden-tray measurements still require a manual run.

A separate read-only check against Codex CLI 0.172.0 measured a 49-chat deduplicated list in about **244 ms** and consecutive recent/older pages in about **25 ms** and **52 ms**. Both pages contained 10 turns and had disjoint turn IDs. These numbers measure local App Server round trips and exclude UI layout and painting. Windows also confirmed the review build had registered its notification icon.

The live sidebar release measured **20.55 MiB** on disk. One snapshot about four seconds after launch measured **88.4 MiB private bytes** for the frontend and **118.5 MiB** across the frontend, App Server, and console host. This was a startup observation. A matched long-chat run is still needed to compare memory use as users switch chats.

The 2026-12-11 reading-controls build measured **20.46 MiB** on disk, up from **15.53 MiB** in the preceding release build after adding the Rust Mermaid renderer. A single startup snapshot measured **74.4 MiB private bytes** for the frontend and **106.3 MiB** across the frontend, App Server, and console host. It was taken before exercising history or diagrams. Measuring diagram layout and scrolling on a matched transcript remains necessary.

On 2026-12-10, the release UI executable was about **15.1 MiB**. One startup observation, roughly four seconds after launching from the project folder, reported **94.2 MiB working set** and **79.1 MiB private bytes** for the frontend process. The process tree also contained the official `codex.exe` child and a Windows console host. This was a single uncontrolled startup check, before a controlled idle period or comparable official-app run. It is not an idle benchmark or a whole-tree memory figure. The user manually confirmed a text prompt produced a Codex answer; input-to-first-update, streaming latency, CPU, and disk I/O were not timed in that check.

After adding basic Markdown rendering, the release executable measured **16,169,984 bytes (15.42 MiB)**. A single process-tree snapshot while the UI window was open showed the frontend at **86.7 MiB private / 92.9 MiB working set**, the official `codex.exe` child at **28.0 / 63.6 MiB**, and `conhost.exe` at **1.6 / 10.5 MiB**. The summed process tree was **116.3 MiB private / 167.0 MiB working set**. This was an uncontrolled snapshot, not a matched before/after benchmark; working-set sums include shared pages. User visual review and controlled latency, CPU, and disk I/O runs remain pending.

After adding table and supported Mermaid flowchart rendering, the release executable measured **16,229,376 bytes (15.48 MiB)**. One open-window snapshot reported **102.4 MiB private / 108.2 MiB working set** for the frontend and **132.0 / 182.0 MiB** summed over the frontend, official App Server, and console host. The selected chat and process activity were uncontrolled, so the increase cannot be attributed to the renderers. A matched workload, visual review, and repeated measurements are still needed.

After extending Mermaid support to inline node declarations and a recursive file tree, the executable measured **16,260,096 bytes (15.51 MiB)**. One open-window snapshot reported **91.6 MiB private / 95.4 MiB working set** for the frontend and **120.6 / 168.4 MiB** across the process tree. This snapshot is also uncontrolled and does not establish a performance improvement over the preceding sample.

After loading full turn items in bounded pages and compacting diagram layout, the executable measured **16,280,576 bytes (15.53 MiB)**. One open-window snapshot reported **97.0 MiB private / 103.1 MiB working set** for the frontend and **125.7 / 176.5 MiB** across the process tree. The user's selected chat and activity during the sample were uncontrolled. The App Server check independently confirmed three 10-turn pages covered all 28 turns and 42 user messages in the test chat; UI completeness and matched performance measurements still require review.
