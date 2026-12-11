# Evolution

Scope: changing existing systems safely, refactoring, simplification, migration, technical decisions and review. Use alongside design, contracts and verification when a change affects them.

## M1 Scope and baseline

For a new capability, choose a minimal end-to-end increment with observable acceptance criteria; verify the real integration before extending functionality. For established software, preserve a verified baseline and add reviewable increments. Do not fill every anticipated module or create unused extension points in advance. Add only behavior necessary to the current increment; review affected ownership, contained submodules and interfaces as functionality grows, rather than postponing structural integrity until cleanup. See [incremental integration](design/architecture/incremental-integration.md).

Classify the requested change: defect fix, new/changed behavior, behavior-preserving refactor or migration. Establish intended acceptance criteria (V1) and a baseline appropriate to risk. Inspect affected code and existing uncommitted changes without overwriting unrelated work. Trace the relevant callers, owned data, configuration, public contracts, dependencies and tests; include runtime consumers or dynamic registration where they matter. A textual search alone cannot establish all usage.

Identify the underlying cause and its ownership. Compare modifying the existing owner, consolidating duplicate policies, coherent replacement and broader restructuring when warranted. Prefer the least lifecycle cost that solves the problem, not simply the smallest patch. Identify consequences for compatibility, security and performance; avoid broad audits for unrelated minor edits. For significant behavior changes, separate intentional differences from behavior that must remain. Preserve relevant evidence and state assumptions about unknown consumers.

Further detail, only if needed:
- [Change impact and scope](evolution/change-impact.md) — modifying existing code

## M2 Refactor, consolidate and delete

Start with existing responsibility owners, repeated policies, obsolete paths and the reason the design became complicated. Choose the intervention:

- Sound owner, local defect: fix its underlying logic directly.
- Multiple authorities for one policy: consolidate behind its appropriate owner.
- Abstraction with divergent caller policies: inline or separate them, then extract only genuine shared knowledge (D5).
- Structure no longer fits requirements: consider coherent replacement rather than another adapter. Compare benefit and migration cost before rewriting functional code.

For behavior-preserving changes, use reviewable steps and a relevant behavioral baseline; separate intentional fixes from refactoring. Remove replaced paths, unused dependencies, config and obsolete tests only after checking actual callers, dynamic use, deployment and compatibility. Retain necessary security/validation and genuinely distinct behavior. Temporary bridges need removal conditions (M3).

Inspect the resulting diff and representative flows: are there fewer competing authorities, forwarding layers and places to change the same rule? Check behavior as you go. A reduced line count or a new directory structure alone is not evidence of simplification.

Further detail, only if needed:
- [Refactoring and simplification](evolution/refactoring.md) — structural change preserving behavior
- [Technical debt and replacement decisions](evolution/technical-debt.md) — deciding whether to rewrite or extend

## M3 Migration and compatibility

Identify actual compatibility obligations (C4), deployment order, data durability, consumers that cannot update together and recovery feasibility. For coordinated internal changes, direct replacement may be simpler and safer. If coexistence is required, introduce a compatible new path/schema, migrate consumers or data, verify their adoption, then remove the obsolete path when explicit conditions hold. Keep one authoritative state where possible; dual reads/writes require consistency and reconciliation semantics.

Temporary adapters need an owner, purpose, exit condition and a way to observe remaining usage. For data migrations, establish how to detect partial progress, safely resume or recover, and verify invariants before retiring the old representation. Do not promise rollback of irreversible effects without a recovery plan. Verify mixed-version behavior, partial failure/recovery and data integrity where applicable; avoid unnecessarily retaining two implementations.

Further detail, only if needed:
- [Schema and interface migrations](evolution/migrations.md) — changing persisted data or deployed contracts

## M4 Decisions and review

Record a durable decision only when its rationale would otherwise be costly to rediscover. Include context, selected option, material alternatives and trade-offs, constraints and conditions for revisiting. Keep it near the relevant project context rather than creating a document for every edit. Spend more analysis on high-consequence, difficult-to-reverse decisions; make routine reversible choices efficiently. Escalate unresolved material requirement or contract conflicts rather than guessing.

Keep durable context synchronized with accepted design changes, not transient activity or discoverable file inventories. Review a previously accepted architecture when real evidence shows it no longer fits; do not preserve or replace it out of habit. For change review use M5.

Further detail, only if needed:
- [Architecture decisions and rationale](evolution/decisions.md) — durable consequential choice

## M5 Review and integration

Review the actual change and affected consumers against intended behavior and project constraints. Trace critical changed flows, ownership and dependencies; check whether the change centralizes or duplicates decisions, bypasses boundaries, adds unneeded mechanisms or introduces inconsistent conventions. Inspect error, resource and security implications relevant to the changed paths. Use V4–V5 to assess verification rather than equating green checks with correctness.

Prioritize concrete defects with a failure scenario, affected contract or demonstrable maintenance cost; distinguish suggestions and subjective style from required fixes. Look for superseded code/config left behind, migration obligations and unrelated churn. Avoid making further unrelated changes simply because a review found potential improvements. For significant changes, use a fresh review perspective when warranted, but do not require an extra agent for every diff. Report unresolved risks, verification gaps and deliberate departures from the existing design; update durable context only when affected.

Further detail, only if needed:
- [Build reproducibility and continuous integration](evolution/build-and-ci.md) — build or integration pipeline
- [Release, deployment and configuration](evolution/release-and-config.md) — packaging or rollout
- [Risk-based engineering review](evolution/code-review.md) — substantial change before integration

## References

- [Fowler, Opportunistic Refactoring](https://martinfowler.com/bliki/OpportunisticRefactoring.html) — M1–M2.
- [Metz, The Wrong Abstraction](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction) — M2.
- [Sato, Parallel Change](https://martinfowler.com/bliki/ParallelChange.html) — M3; use only where coexistence is justified.
- [Google engineering practices: What to look for in a code review](https://google.github.io/eng-practices/review/reviewer/looking-for.html) — M4–M5.
- [Google engineering practices: Small changes](https://google.github.io/eng-practices/review/developer/small-cls.html) — M1–M2, M5; reviewability guidance, not a fixed size limit.
