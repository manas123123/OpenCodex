# Official Codex reuse and compatibility

**Research baseline:** installed `codex-cli 0.172.0`, official source tag [`rust-v0.172.0`](https://github.com/openai/codex/tree/rust-v0.172.0), and [App Server documentation](https://learn.chatgpt.com/docs/app-server). Recheck this decision when upstream publishes a smaller standalone protocol or stdio client.

## Candidate official Rust components

| Component | Evidence | Fit for separate stdio child |
| --- | --- | --- |
| [`codex-app-server-client`](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/app-server-client/README.md) | Official shared client for TUI and exec. Its primary mode embeds App Server; the remote endpoint enum supports WebSocket or Unix socket, not stdio. Its [manifest](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/app-server-client/Cargo.toml) directly depends on `codex-app-server`, `codex-core`, and many harness crates. | **Poor current fit.** Pulling the server and harness into our frontend defeats the separate-process and lightweight goals. Revisit if upstream releases a small stdio facade. |
| [`codex-app-server-protocol`](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/app-server-protocol/Cargo.toml) | Official request, response, and event types. Its workspace manifest depends on multiple internal Codex crates and macros. | **Possible reference, uncertain dependency fit.** Evaluate its compiled dependency closure and ability to consume it outside the monorepo before importing it. |
| App Server generated JSON Schema | The installed CLI generated default schema files for client requests, server requests, notifications, and named types using `codex app-server generate-json-schema -o <temp>`. | **Best version-matched contract source now.** Use it to validate a minimal adapter and compatibility tests; do not hand-copy unverified method definitions. |
| Official TUI and test clients | The [App Server test client](https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/app-server-test-client/src/lib.rs) actually spawns a private stdio child, writes JSON lines, reads notifications and replies, and closes or kills the child on shutdown. Its manifest also depends on `codex-core`, so it is a test application rather than a lightweight frontend library. | **Strong stdio implementation reference.** Study its sequencing and failure cases; do not import the whole test client or its harness dependencies. |

**Decision for the first integration slice:** keep the separate official executable and supported stdio JSONL transport. Use a narrow Rust adapter around only the operations the frontend uses. Derive its wire shapes and compatibility checks from the installed generated schema and the official test client's stdio path. Do not invent protocol semantics or mirror upstream internals.

An external Cargo probe of `codex-app-server-protocol` at the matching tag could not resolve from crates.io alone: it needs the upstream patched `tokio-tungstenite`, `tungstenite`, `sqlx-core`, and `sqlx-sqlite` sources. With those exact patches, `cargo tree --target x86_64-pc-windows-msvc -e normal` resolved **704 unique packages including the probe**. A separate `serde_json`-only wire probe resolved **6 including the probe**. These are dependency graph counts, not binary-size or runtime-memory measurements; build dependencies are excluded. Compiling the official closure merely to reject it would add substantial build cost after its dependency direction and patch requirements already ruled it out for this lightweight, separate-process client. Revisit if upstream decouples the protocol crate.

The repository's `examples/app_server_smoke.rs` is a read-only wire experiment, not the production adapter. It uses no experimental capability, checks the installed executable version and initialize result, sends `initialized`, and calls `thread/list` with a limit of one. On this machine it returned zero threads from a disposable home. A nonempty-home run was rejected before spawning Codex, leaving its sentinel file intact. The example has a bounded response line but does not yet implement deadlines, event routing, approval handling, or recovery; those belong in the production adapter design.

## Version behavior

The [documented stdio protocol](https://learn.chatgpt.com/docs/app-server) omits the `jsonrpc` field on the wire, uses newline-delimited messages, and starts with `initialize` then `initialized`. The 0.172.0 generated `InitializeResponse` has `userAgent`, `platformFamily`, `platformOs`, and `codexHome`, but **no dedicated `appServerVersion` field**. Detect the local executable's version with its version command before launch, then validate the actual initialize response and required method behavior. A future server could change this; do not rely on a user-agent string as the sole version oracle.

A read-only local smoke probe with a disposable `CODEX_HOME` successfully launched `codex app-server --stdio`, completed `initialize` (the four response keys above), sent `initialized`, and received a `thread/list` result with `data`, `nextCursor`, `backwardsCursor`, and `readStates`. It then exited normally when stdin closed. This verifies the transport and handshake on this machine, not existing-history access or all feature methods.

The public documentation explicitly gates some methods and fields behind `capabilities.experimentalApi`; use the default capability set for the initial client. A request variant in the default schema is not necessarily a guaranteed cross-version contract. The docs also describe deprecated full-history responses for `thread/resume` and pagination through `thread/turns/list` and `thread/items/list`; the client should use the pagination path where supported.

**Release risk:** the [official changelog](https://learn.chatgpt.com/docs/changelog) says the `codex app-server` command is experimental and not supported for production workloads, even while the [App Server documentation](https://learn.chatgpt.com/docs/app-server) describes stdio integration for rich clients. This does not change the user's selected local-client architecture, but it prevents us from claiming a stable production compatibility guarantee. Keep the supported-version matrix and upgrade tests explicit; revisit public-release claims if upstream support status changes.

## Compatibility policy to implement with the first adapter

1. Record the tested `codex` version and schema fingerprint alongside the OpenCodex build. Resolve the executable that will actually be launched, rather than assuming the shell's first `codex` matches the desktop bundle.
2. On startup, verify the executable version, initialize, and classify missing required capabilities as `unsupported`, `temporarily unavailable`, or `protocol mismatch`. Show the reason in the UI and avoid starting a turn when a required path is unknown.
3. Treat unknown notifications and additive fields as nonfatal while preserving required event ordering; reject malformed required fields. Do not infer success from a missing event.
4. Keep one adapter owner for wire changes. Domain and UI code consume typed operations and explicit feature availability, not version checks scattered through screens.
5. For each candidate Codex update, regenerate both old and new default schemas, compare required requests/responses/events, run the protocol integration suite against both binaries where feasible, then verify a real turn and approval. Record intentional behavior differences. Never auto-enable experimental API to recover a missing stable feature.
6. Do not silently downgrade an effectful workflow after an update. If the result of a turn or approval is uncertain after a disconnect, reconcile from server state before retrying.

## Research still needed

- Measure the actual release-build binary and runtime cost of the narrow adapter once it is integrated. The official protocol crate's direct dependency and patch costs already make it unsuitable for the initial frontend; its binary cost was not measured.
- Confirm whether the bundled desktop App Server executable and the shell `codex` executable differ in version or protocol behavior.
- Probe required methods in a disposable home, including server-initiated approvals, cancellation, and long-history pagination.
- Revisit the proposed Rust module tree after the feature inventory and adapter experiment; `app_server`, `conversations`, `usage`, `local_state`, `ui`, and `app` remain provisional names.

The official Codex source was fetched directly at tag `rust-v0.172.0` (checkout commit `3d86e43b075adeba2193ec5c22ac92f55afd82e6`) into a temporary sparse checkout outside OpenCodex. This keeps our repository free of upstream code while allowing direct source inspection. Lattice was likewise fetched separately at `babb20b35049dc4320777713ceb3dcf7ed24d975` for design research. The official desktop UI is not present in the open-source Codex checkout; its behavior must be inventoried from the installed app and official product documentation.
