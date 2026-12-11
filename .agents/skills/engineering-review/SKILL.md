---
name: engineering-review
description: Perform a read-only engineering compliance audit of a feature, module, diff, or repository against the project's engineering philosophy and constraints. Review structural quality, modular containment, encapsulation, coupling, clarity, minimalism, and other applicable rules. Invoke explicitly for a design/compliance review, not routine testing or implementation.
---
# Engineering compliance review

## Scope and authority

Review only; do not edit code, configuration, knowledge, tests, or project context, commit changes, or run builds/tests. Use read-only inspection. Read the applicable AGENTS.md instructions, PROJECT.md overview and relevant constraints, and .engineering/PHILOSOPHY.md. Consult .engineering/INDEX.md and applicable complete knowledge sections; follow deeper links only for decisions that need them. Apply the project's actual rules, not a duplicated or invented checklist. If the engineering environment or relevant baseline is missing, report that limitation.

Use the requested feature, module, commit/range or whole repository as scope. By default inspect staged and unstaged changes and relevant untracked source; include surrounding owners, interfaces, callers and composition as needed. If no changes exist, use an identified recent feature/commit only when supported by context; otherwise state that the baseline is unknown and perform a bounded current-structure review. For a repository-wide request map top-level responsibilities and inspect representative flows and high-risk boundaries, expanding where findings justify it. Distinguish reviewed scope from unreviewed code. Never assume a diff represents the whole system.

## Review procedure

1. Establish intended behavior and approved scope from available requirements and project context. Treat the implementation as evidence, not the authority for what should have been built. Record uncertainty about requirements and baseline.
2. Map affected responsibilities, module containment and submodule ownership, public entry points, state/policy owners, and representative interaction paths. Trace actual code and relevant dependencies across boundaries, not just filenames. Compare design with conceptual responsibilities and API vocabulary where applicable.
3. Evaluate the applicable philosophy: outside-in comprehensibility; recursive cohesive composition where meaningful; small public contracts and private internals; explicit interactions and state ownership; controlled coupling; no competing owners, unnecessary cycles, or duplicated policies; direct minimal code and no speculative features, placeholder layers or dependencies. Simple leaf modules are valid; never demand a nesting depth, file count, or pattern without evidence of benefit. Check the smallest working integration milestone and avoid assuming all features must exist. Inspect other applicable principles, including correctness and safety, efficiency, verification design (inspect existing evidence only), evolution and project-specific constraints. Compare representative peers for consistent structure, contracts, naming, errors and logging where relevant. Trace shared policy ownership and enforcement through alternate entry points; check adapters resolve meaningful mismatches rather than add forwarding. Distinguish justified variations from accidental divergence. Assess the trade-offs, not just rule keywords.
4. Challenge each possible finding against context, alternatives and legitimate exceptions. Identify the concrete consequence for maintainability, change locality, integration, safety, or cost. Separate newly introduced issues from pre-existing debt when the baseline supports that distinction. Do not invent violations or recommend a rewrite merely to match a preferred architecture. Distinguish observed evidence from hypotheses; no claim that functionality or performance has been proven by this inspection.

## Report

- Verdict: **compliant within reviewed scope**, **changes recommended**, **material violations**, or **insufficient evidence**. State scope, baseline, rules/knowledge consulted and limitations.
- Findings ordered by consequence: high / medium / low. Each includes the specific rule or principle, `path:line` evidence (or explicit missing evidence), consequence, smallest coherent correction, and whether introduced/pre-existing/unknown. Reserve high for material structural, safety, or scope problems; do not inflate severity for preferences.
- Summarize applicable principles as satisfied, violated, justified exception, not applicable, or not assessed. Do not use invented numerical scores or claim whole-repository compliance from a scoped review.
- End with a prioritized repair plan, or say no material findings were observed in the reviewed scope. Do not implement the repair plan unless the user requests a separate implementation task.

For significant milestones, recommend a fresh Codex conversation for an independent second look rather than relying on the original implementation rationale. Keep routine reviews bounded and concise; do not invoke additional agents by default.
