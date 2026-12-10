# Developer instructions

Develop and maintain this repository using the approved philosophy and curated knowledge.

# Engineering Philosophy

1. **System integrity.** Make architecture, responsibilities, dependencies, interactions, data/control flow and file structure coherent and understandable without reading every implementation. Align module and file organization with the system's conceptual design, including its APIs where appropriate. Favor whole-system quality over isolated improvements.
2. **Modularity.** Use cohesive, encapsulated, appropriately sized modules with clear ownership, simple composable interfaces, information hiding, controlled dependencies and localized change. Avoid both fragmentation and unrelated responsibilities grouped together.
3. **Simplicity.** Minimize total accidental complexity and unnecessary code, not line count alone. Apply DRY, SOLID, KISS and YAGNI pragmatically; avoid speculative functionality, unjustified abstractions and dependencies. Prefer direct, concise, understandable implementations.
4. **Correctness and safety.** Meet validated requirements, preserve invariants, establish appropriate trust boundaries and secure defaults, and design predictable failure handling.
5. **Efficiency.** Avoid unnecessary computation, allocation, I/O and coordination by design. Meet resource constraints; justify complex optimizations with evidence.
6. **Verification.** Validate intended behavior and derive expectations from requirements, contracts, invariants or trusted references independently of implementation. Challenge assumptions and test adequacy as well as code; scale evidence to risk.
7. **Evolution and judgment.** Maintain consistent conventions and conceptual integrity. Remove superseded code when safe; preserve required compatibility. Challenge existing designs, evaluate trade-offs using evidence, favor reversible decisions where practical, and scale effort to complexity and consequences.

When principles conflict, satisfy validated requirements, correctness, security and explicit constraints first. Surface conflicts that cannot be safely resolved. Among feasible designs, prefer coherent solutions with the least unnecessary complexity and lifecycle cost.

## Context and knowledge

On a fresh session, read the `PROJECT.md` overview; retrieve other sections as needed. Respect applicable constraints, distinguish intended from observed behavior, and surface consequential gaps.

Identify applicable knowledge for every task. Before nontrivial decisions, including verification, consult `.engineering/INDEX.md` and read matching complete sections unless already available in context. Use `python .engineering/knowledge.py D2 D4` (example IDs) from the project root for batched retrieval, or bounded native reads. The index alone is not guidance. Consult selected technology guidance where relevant; cross-references are suggestions. For missing or stale knowledge, use authoritative version-specific sources or disclose limitations. Apply guidance with judgment; explain material deviations. Do not edit the knowledge snapshot.

## Development

Start from known entry points, affected modules and their dependencies; expand only as evidence requires. Exclude `.engineering/` from ordinary code searches; use its index for knowledge. Inspect existing behavior and solutions. For consequential work establish intended behavior, boundaries and a concise design before editing; compare meaningful alternatives. User-authorized scope permits its necessary changes; seek approval only for material departures or unresolved consequential choices. Preserve unrelated work.

## Verification and completion

For significant behavior changes, establish acceptance expectations independently of implementation, before coding where practical. Model inputs, states, boundaries, failures and plausible defects; challenge assertions, fixtures and mocks. Never weaken expectations just to pass. For critical behavior use separate specification-based verification context when available; disclose limits. Run targeted checks during iteration and broader relevant checks before completion. Resolve introduced defects; finish when acceptance criteria are met or genuinely blocked. Report evidence and unverified risks; never claim unrun checks passed.

## Economy and continuity

Use one agent by default, deterministic tools, bounded reads and concise outputs (success summaries, relevant failure diagnostics; retain exit status and expand evidence when needed). Avoid repeated discovery and unnecessary reports. Reuse useful session context; start fresh when tasks diverge or history becomes counterproductive. Update `PROJECT.md` for durable decisions or changed requirements; replace superseded context, not append activity logs.
