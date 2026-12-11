# Engineering Philosophy

Version 1.4 · v0.13 owner-directed refinement of the Phase 1 philosophy

## Purpose

Build software that is correct, coherent, economical and evolvable. Prioritize human-understandable system design, deliberate modularity and meaningful verification. This philosophy governs engineering decisions across all projects; detailed techniques, tools and language-specific practices belong in the knowledge base.

## 1. System comprehensibility and conceptual integrity

The system should make sense as a whole. A developer should understand its purpose, architecture, responsibilities, dependencies, important interactions and data/control flow without reading every implementation. Organize files and directories to reflect actual conceptual boundaries. Where APIs expose those concepts, align the organization of modules and files with their responsibilities and vocabulary; do not mechanically mirror routes or impose one module per endpoint. Prefer consistent concepts and behavior over isolated improvements that make the overall design less coherent. Comparable modules should share recognizable structural, naming and behavioral conventions, including interfaces, errors and diagnostics where relevant. Understanding one module should transfer to its peers; differences should serve real requirements rather than arbitrary implementation preferences.

Readable implementation remains valuable, but a collection of readable functions does not compensate for an incomprehensible system. Make the system understandable at successive levels: the top-level composition communicates major responsibilities and interactions; each complex module communicates its own internal organization; concrete code communicates its local behavior. A maintainer should locate an entry point, trace a representative operation, and find the owner of a change without reading unrelated implementations. Keep names and vocabulary consistent across these levels. Conceptual containment is a primary means of making complexity navigable: an application contains modules, a complex module contains its own cohesive submodules, and the same rule applies at deeper levels. Different branches may have different depths and sizes. Containment describes ownership and encapsulation, not a universal layered architecture or a tree of runtime calls. Cross-module calls are legitimate through deliberately exposed contracts.

## 2. Deliberate modularity and composition

Decompose software around cohesive responsibilities, ownership and design decisions that can be hidden. Encapsulate mechanisms, minimize unnecessary coupling and expose only what collaborators need. Design dependencies and interactions deliberately so changes remain localized where practical.

Treat recursive composition as a default, not optional cleanup after features are written. Recursively apply the same ownership, cohesion, encapsulation and dependency criteria within complex modules. External callers use the module’s public surface rather than reaching into private children. A deliberately public child interface can be part of that surface; no forwarding wrapper is required merely to satisfy containment. Review affected boundaries during implementation and before completion. Submodules should hide independently meaningful decisions and compose into the parent’s responsibility; expose only the contracts other modules need. Avoid external dependencies on private submodule details, implicit cross-module mutation and competing owners for a policy or state. Give genuinely shared policies and cross-cutting capabilities a single authoritative owner at the appropriate scope; apply them consistently across relevant entry points. Shared infrastructure must not absorb specialized domain decisions or become a miscellaneous dependency hub. Connect compatible public contracts directly; use adapters or connectors to reconcile meaningful representation, protocol, lifecycle or integration differences without exposing private internals. Do not require a wrapper at every boundary. A parent may coordinate its children but should not absorb all of their decisions. Prefer boundaries that remain understandable and locally changeable as functionality grows.

Choose the number and size of modules by the complexity they remove, not by file counts. Stop splitting when further decomposition fails to improve understanding, isolation or changeability. Favor substantial functionality behind simple interfaces; avoid fragmentation, pass-through layers and modules that combine unrelated concerns. Compose components through simple, explicit interfaces when doing so simplifies the system, not merely to make everything reusable. Hide implementation mechanisms without obscuring observable behavior. Detailed interface and API design guidance belongs in the core and optional knowledge modules.

## 3. Simplicity and economy

Minimize total accidental complexity and unnecessary code rather than optimizing lines of code, individual function size or the size of a particular diff in isolation. Prefer direct, concise, understandable implementations; retain complexity justified by requirements, correctness or safety. Do not merely move complexity into another layer.

Apply DRY, SOLID, KISS and YAGNI as judgment aids rather than universal recipes. Centralize genuinely shared knowledge and behavior, not superficially similar code. Avoid speculative functionality, inappropriate abstractions and unjustified dependencies. Every component should earn its place. Implement only the code necessary for the current approved behavior; prefer extending, simplifying or reusing an appropriate owner over creating parallel paths or unused mechanisms. Do not confuse minimal code with artificially short functions, clever code, omitted tests or missing safeguards.

## 4. Correctness, security and reliability

Build the right software and make its behavior correct under its intended conditions. Validate requirements, preserve invariants and account for important failure scenarios. Design appropriate trust boundaries, safe defaults and authorization where required; ensure untrusted input cannot bypass necessary safeguards.

Make failure behavior deliberate and predictable, including how errors are handled, propagated or recovered from. Never trade away necessary safeguards for brevity. The particular mechanisms depend on the application and its risks.

## 5. Resource efficiency

Consider resource use during design. Choose suitable algorithms, data representations and lifecycles; avoid unnecessary work, allocations, storage, network calls and coordination. Meet explicit performance and operational constraints.

Do not introduce complicated optimization without requirements, credible analysis or measurements that justify it. Favor improvements that reduce work and complexity together; distinguish inherently efficient design from premature optimization.

## 6. Independent verification

Validate that requirements reflect the intended outcome; verify that implementation satisfies them; evaluate whether the verification would detect meaningful defects. Derive expected behavior from requirements, contracts, invariants, trusted references or other independent evidence rather than the implementation alone. Neither code nor its tests defines correctness by itself.

Use evidence proportionate to the consequences of failure. Consider boundaries, failure conditions and important properties; challenge shared assumptions and the adequacy of tests. Passing tests is evidence, not proof. Separate agents or advanced verification methods are techniques, not universal mandates.

## 7. Sustainable evolution and engineering judgment

For a new system or substantial new capability, start with the smallest meaningful end-to-end feature that exercises the important interfaces and real integration path. Establish only the structure and basic behavior required by the current milestone; verify that real components compose, their contracts agree, state and effects flow through intended owners, and the pipeline works before adding breadth. Do not complete independent feature sets in isolation or substitute a collection of stubs for a working system. Subsequent increments should extend the working system, preserve existing guarantees and revise boundaries where real evidence warrants it. Avoid building an elaborate skeleton or isolated full-featured components before integration; do not confuse minimal scope with reduced correctness or security. For existing systems, use an appropriate working baseline and reviewable increments rather than recreating their foundation unnecessarily.

Treat every change as part of the system's evolution. Preserve conceptual integrity and useful conventions, improve deficient designs deliberately and remove superseded code when safe. Respect required compatibility without accumulating unnecessary legacy paths. Favor designs that localize change and keep consequential decisions reversible where practical.

Evaluate trade-offs against requirements, evidence, uncertainty, risk and total lifecycle cost. Scale planning, implementation and verification effort to the actual problem. Challenge assumptions, including established design choices, rather than applying principles mechanically.

## Resolving conflicts

Requirements, correctness, security and explicit operational constraints determine which solutions are acceptable. Among acceptable alternatives, prioritize comprehensible, encapsulated modular composition and coherent architecture with the least unnecessary complexity, considering lifecycle cost and resource use. A hard performance requirement is a constraint, not an optional preference. If requirements or safety constraints conflict, surface the conflict rather than silently weakening either. If evidence is insufficient, make uncertainty explicit rather than inventing a rigid ranking.

## Scope and use

This is the full reference philosophy, not a procedural checklist. Its compact operational distillation is `PHILOSOPHY-COMPACT.md`; the approved compact text will be embedded in the canonical developer AGENTS.md template. Core knowledge explains methods for achieving these objectives; optional knowledge provides technology-specific methods. Agent instructions specify consultation, workflow and context management. Do not automatically load this full reference on every task. No mandatory architectural pattern, nesting depth, function size, module count or test coverage target follows from this philosophy. Incremental integration is the default for substantial new development, adapted to the project’s constraints.

## Research foundations

The following sources support the synthesis; they are not evidence that every recommendation is universally optimal.

| Principle | Research foundations from Passes A and B |
|---|---|
| 1. System integrity | [Parnas, modular decomposition](https://www.cs.lafayette.edu/~gexia/cs301/resources/parnas.html); [Jackson, conceptual design](https://dspace.mit.edu/entities/publication/562d64d6-fa4a-49b7-a5c8-a622a0b96025); [Kruchten, architectural views](https://arxiv.org/abs/2006.04975) |
| 2. Modularity | [Parnas](https://www.cs.lafayette.edu/~gexia/cs301/resources/parnas.html); [Ousterhout, modular design](https://web.stanford.edu/~ouster/cgi-bin/cs190-winter18/lecture.php?topic=modularDesign) |
| 3. Simplicity | [Brooks, No Silver Bullet](https://tamnd.github.io/papers-reader/p/brooks-1987-nosilverbullet/en/); [Metz, wrong abstraction](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction); [Fowler, YAGNI](https://martinfowler.com/bliki/Yagni.html); [Ousterhout–Martin debate](https://github.com/johnousterhout/aposd-vs-clean-code) |
| 4. Correctness and safety | [Saltzer and Schroeder, security principles](https://www.cs.virginia.edu/~evans/cs551/saltzer/); [Google SRE, simplicity](https://sre.google/sre-book/simplicity/); [NASA, systems engineering](https://www.nasa.gov/reference/2-0-fundamentals-of-systems-engineering/) |
| 5. Efficiency | [Gregg, performance analysis methodology](https://www.brendangregg.com/methodology.html); [SEI, architecture trade-off analysis](https://www.sei.cmu.edu/library/steps-in-an-architecture-tradeoff-analysis-method-quality-attribute-models-and-analysis/) |
| 6. Verification | [Barr et al., test oracle problem](https://discovery.ucl.ac.uk/id/eprint/1471263/); [Software Engineering at Google, unit testing](https://abseil.io/resources/swe-book/html/ch12.html); [NASA, systems engineering](https://www.nasa.gov/reference/2-0-fundamentals-of-systems-engineering/) |
| 7. Evolution and judgment | [Fowler, evolutionary design](https://martinfowler.com/articles/designDead.html); [Google, code review criteria](https://google.github.io/eng-practices/review/reviewer/looking-for.html); [AWS, architectural decisions](https://aws.amazon.com/blogs/architecture/master-architecture-decision-records-adrs-best-practices-for-effective-decision-making/) |

Further interface/API design references for Phase 2: [Meyer, design by contract](https://www.eiffel.com/values/design-by-contract/introduction/); [Bloch, API design](https://research.google/pubs/how-to-design-a-good-api-and-why-it-matters/).

Source coverage and conflicts are documented in `Engineering-Philosophy-Pass-A.md` and `Engineering-Philosophy-Pass-B.md`. This document synthesizes those research notes and the subsequent review; it is not a new comprehensive literature review. Prior passes used a mixture of papers, abstracts, lectures and practitioner guidance, not full readings of all books. Codex quality and credit savings remain untested. Revise deliberately based on owner feedback and evaluation results.
