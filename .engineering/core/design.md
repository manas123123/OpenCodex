# Design

Scope: conceptual architecture, module decomposition, dependency relationships, file organization, abstraction and implementation/state design. Apply to significant structural decisions; small changes need only the relevant subsection.

## D1 System decomposition

Start with intended behavior, constraints, major capabilities and quality attributes. Translate vague goals into scenarios: a user performs an operation under a stated workload, a dependency fails, or a policy changes; identify the required response. Identify the state, policies and decisions each capability needs to own. Group around decisions that can change independently, not chronological execution steps.

Sketch the simplest viable structure and trace a representative operation through it. Compare alternatives only where the boundary materially affects changeability, security, correctness, deployment or cost. For example, separate deployment is justified by an actual isolation, scaling or release need, not simply by the existence of separate modules. A single process can have strong boundaries.

For new systems or substantial capabilities, choose a thin working slice that crosses the essential boundaries; implement only the basic behavior needed to exercise real interfaces and make their contracts agree, then verify integration before adding breadth. Do not build full independent modules or disconnected stubs in anticipation of future features. For an established system, start from its working baseline instead. Check both the static structure (ownership and dependencies) and runtime paths (calls, events, state transitions and effects). Walk through a representative feature change, a replacement of a volatile dependency and a relevant failure. Prefer the design that meets the constraints with the fewest concepts a maintainer must understand. Do not create architecture documents for trivial programs.

Further detail, only if needed:
- [Incremental integration](design/architecture/incremental-integration.md) — establishing a minimal working pipeline before feature expansion
- [Quality attribute scenarios](design/architecture/quality-attributes.md) — competing quality goals
- [Model–view–controller](design/architecture/mvc.md) — separating UI interaction and domain state
- [Layered architecture](design/architecture/layered.md) — stable responsibility layers
- [Ports and adapters](design/architecture/hexagonal.md) — isolating external dependencies
- [Modular monolith](design/architecture/modular-monolith.md) — multiple capabilities in one deployment
- [Microservices](design/architecture/microservices.md) — independent deployment or scaling
- [Event-driven architecture](design/architecture/event-driven.md) — asynchronous independent consumers
- [CQRS and event sourcing](design/architecture/cqrs-event-sourcing.md) — different read/write needs or historical reconstruction

## D2 Module boundaries and granularity

For each candidate boundary, identify its responsibility, owned knowledge/state, public operations and reasons to change. Split when different policies, independent changes, trust boundaries or lifecycles require isolation; merge when separation adds navigation and forwarding without hiding decisions or protecting useful constraints. Frequent co-change is evidence to investigate, not proof that modules should merge: coordinated changes may legitimately cross stable boundaries.

Apply these criteria recursively inside complex modules: name each contained submodule’s cohesive purpose, hide its internals behind a small contract, and keep the parent responsible for composition rather than local policies. The application and every complex module should be comprehensible through its own immediate composition. Nesting depths and sizes may differ; containment is ownership, not execution order. External callers use the parent’s deliberate public surface (which may expose a chosen child contract); they do not depend on private child details. Stop when a further split only increases navigation or indirection. Evaluate both sides of a split: does each module have a cohesive purpose, and does the interface hide more complexity than it adds? Prefer a substantial cohesive implementation behind a small interface to many shallow wrappers. Keep a small independent utility when it has a real distinct purpose. Neither line count nor file count determines cohesion.

For a representative change, identify affected modules and leaked implementation assumptions. If callers must know another module's storage layout, execution steps or private policy, reconsider the boundary. Shared infrastructure may own transport or storage mechanisms without owning domain decisions. Use language module semantics rather than importing architecture terminology mechanically.

Further detail, only if needed:
- [Information hiding and module boundaries](design/modularity/boundaries.md) — choosing or changing module boundaries
- [Domain and capability modeling](design/modularity/domain-modeling.md) — ambiguous domain ownership

## D3 Dependencies and interactions

Separate dependency direction from runtime order. Identify explicit imports and implicit coupling through shared state, storage, schemas, timing or global configuration. Keep policies with their owners; do not make lower-level utilities depend on unrelated application details. Invert a dependency when needed to isolate a volatile implementation or support a real boundary, not simply to create an interface. Investigate cycles as possible ownership problems.

Give each cross-component operation an identifiable coordinator when several effects must occur in order. A feature module may coordinate its own work; a separate orchestrator earns its place only when it owns genuinely cross-module policy. Let participants retain their local decisions. For example, order fulfillment may coordinate inventory and payment, without taking ownership of stock accounting or payment processing. Avoid a generic manager that knows every module's internals.

For comparable capabilities, separate shared policies and interaction conventions from local domain decisions. Give cross-cutting behavior an appropriate owner; prefer direct compatible contracts and adapters for meaningful mismatches. Trace success, rejection, partial failure and cancellation: who authorizes, validates, mutates, commits and cleans up? Security enforcement belongs at actual trust boundaries (S1–S3); state guarantees belong to C2–C3. Runtime call order does not impose a hierarchy on files. Check import boundaries and representative execution traces; avoid extra layers that merely forward identical arguments.

Further detail, only if needed:
- [Dependency inversion and composition](design/modularity/dependency-inversion.md) — volatile external implementation or test seam
- [Composition and orchestration](design/modularity/orchestration.md) — multiple effects in a use case
- [Consistent modular composition](design/modularity/consistent-composition.md) — comparable modules, shared policies and integration conventions

## D4 File organization

Organize directories and files around recognizable responsibilities and the language's actual module/package rules. Use domain or capability names when they make common changes local; isolate transport or infrastructure when their decisions vary independently. An API's resource/capability organization can guide module naming, but endpoints sharing a policy may belong in the same module. Do not reproduce a route tree mechanically.

Expose a clear public surface at each meaningful module boundary, group private submodules beneath their owner where the language supports it, and avoid exposing internal paths as public APIs. A developer should be able to inspect the immediate structure at each level without opening all descendants. Use actual visibility/import rules where available; do not create a façade or directory solely to enforce a visual tree. Locate entry points, domain ownership, configuration and integration boundaries without searching unrelated folders. Avoid ambiguous dumping grounds such as helpers/common when they mix unrelated policies; a small focused shared utility is fine. Match names to concepts already established in the system, and preserve useful ecosystem conventions. Comparable modules should have recognizable entry points, naming and organization; let meaningful differences justify variation, not arbitrary styles. Group tests according to their purpose and language conventions.

To evaluate a proposed tree, pick a common feature or bug fix and predict where its changes belong. If multiple directories plausibly own the same behavior, clarify ownership before moving files. Avoid symmetrical folder scaffolding, empty layers and moving files solely for aesthetics.

Further detail, only if needed:
- [Feature and layer file organization](design/modularity/file-organization.md) — repository tree redesign

## D5 Abstraction and complexity

Before extracting shared code, identify the knowledge being centralized, the semantics callers share and their reasons to change. Similar syntax is not sufficient. A shared business rule generally deserves one authoritative implementation; independently evolving policies can remain separate even if their code looks similar.

Compare direct implementation, a focused helper, composition and a generalized abstraction. Count the concepts callers must understand, configuration and exceptional cases the interface introduces, and coupling between users. Prefer an abstraction when it hides meaningful complexity or protects an actual boundary. Flags for unrelated caller behavior, pass-through wrappers and chains of tiny helpers are warning signs, not automatic defects. Undo a wrong abstraction before adding more modes (M2).

When selecting a dependency, compare the cost of implementing the required capability correctly with the dependency's API surface, transitive footprint, maintenance and integration burden; review trust and provenance using S4. Do not reinvent security primitives to avoid a package. Check the whole system's complexity, not merely shorter functions or a smaller diff. Preserve necessary validation and diagnostics.

Further detail, only if needed:
- [Implementation pattern selection](design/implementation/pattern-selection.md) — choosing abstractions or object patterns
- [Dependency selection and build-versus-buy](design/implementation/dependency-selection.md) — new library or framework

## D6 Implementation and state design

For nontrivial logic, separate the core decision from incidental parsing, I/O and presentation when that makes the decision independently understandable or testable. Keep simple operations together rather than creating a pipeline of tiny functions. Use names that express domain meaning, inputs and effects; keep control flow and mutation visible. Extract a function when it names a meaningful operation or hides details, not just to meet a length target.

For behavior with history, identify states, legal transitions, event/command inputs and invariants before choosing data structures. A few independent flags can suffice if combinations are truly independent; when combinations are mutually exclusive, use a state representation that excludes impossible combinations where practical. Define state ownership and atomicity using C2; verify transitions using V2. Avoid implicit cross-module writes and duplicated mutable state.

Check that a reader can follow the normal and failure paths, identify effects and locate the actual policy. Use direct code unless a pattern buys a concrete benefit; do not require every function to be pure or introduce a state-machine framework for simple logic.

Further detail, only if needed:
- [State machines and transitions](design/implementation/state-machines.md) — history-dependent behavior
- [Pure decisions and effect boundaries](design/implementation/data-flow.md) — complex logic mixed with I/O

## References

- [Parnas, modular decomposition (1972)](https://doi.org/10.1145/361598.361623) — D1–D3.
- [Ousterhout, Stanford modular design lecture](https://web.stanford.edu/~ouster/cgi-bin/cs190-spring16/lecture.php?topic=modularDesign) — D2–D5.
- [Google engineering practices: review design and complexity](https://google.github.io/eng-practices/review/reviewer/looking-for.html) — D1, D4–D6.
- [Metz, The Wrong Abstraction](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction); [Fowler, YAGNI](https://martinfowler.com/bliki/Yagni.html) — D5. Practitioner guidance, not universal empirical laws.
