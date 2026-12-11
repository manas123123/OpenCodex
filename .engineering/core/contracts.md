# Contracts

Scope: behavior at module and application boundaries, interface/API design, state ownership, error semantics and compatibility. This is practical knowledge, not a separate mandatory philosophy principle. Use protocol-specific documentation for HTTP, RPC, event formats and framework conventions.

## C1 Interface semantics

Start with the consumer's operation, not the provider's implementation. Identify accepted inputs, result meaning, observable effects, preconditions and guarantees. Specify defaults, units, limits, ordering or timing only where they affect consumers; distinguish absent, empty and invalid values when their meanings differ. Keep the public surface tied to actual use cases. Avoid exposing storage shapes or sequence-of-calls requirements merely because the current implementation uses them.

Prefer distinct named operations over a mode parameter when modes have different guarantees or authorization rules. Use a common operation when semantics genuinely match. A small internal function may need only types and a brief contract; a shared or public interface may warrant examples or a machine-readable schema. Make the easy use correct, and the invalid use difficult. Use consistent interface and error semantics for equivalent operations; differences should reflect real guarantees. Check whether an independent consumer can perform the task and interpret outcomes without reading provider internals. Do not promise implementation details as stable behavior unless consumers need that guarantee.

Further detail, only if needed:
- [Interface contracts](contracts/interfaces/contract-design.md) — new public operation or boundary

## C2 Ownership, types and invariants

Identify the authoritative owner of each mutable fact, allowed writers and consistency boundary. Derived copies require explicit freshness expectations if staleness matters; do not create multiple authorities accidentally. Model meaningful distinctions in types or constraints where feasible (units, identity, absence, legal states). Use an explicit transition model for mutually exclusive states (D6); define preconditions, effects and invariants at operation boundaries.

Identify which updates must be atomic to preserve invariants. If two operations may race, define conflict behavior or the consistency guarantee; avoid assuming a prior read remains current. Specify what remains true after a failed or interrupted operation. Prefer constraints at the authoritative write boundary to repeated caller-side checks. Separate external DTOs from internal/persistent representations when their meanings or evolution differ; do not add mapping layers when representations genuinely coincide.

Check legal and illegal transitions, concurrent writers where applicable, and loss of information at conversions. Security enforcement is covered by S1–S3; verify expected behavior with V1–V2.

Further detail, only if needed:
- [Domain types and invariants](contracts/data/domain-types.md) — units, identity or impossible values
- [Data modeling and storage constraints](contracts/data/storage-modeling.md) — durable state and relational integrity
- [Transactions and isolation](contracts/data/transactions.md) — multi-write invariants or concurrent updates

## C3 API organization and failures

Organize APIs around coherent resources or capabilities; align module/file responsibilities where meaningful (D4). Choose operation semantics first, then the protocol's conventions. Distinguish structural validity from whether an operation is allowed in the current state. Define absent, invalid, forbidden, conflicting, transient and successful outcomes only as applicable; map them consistently to the chosen interface. A violated internal invariant is not automatically a recoverable user error. Preserve useful error context without exposing sensitive internals.

For a potentially large collection, define limits, filtering, ordering and pagination from consumer and workload needs; if stable traversal matters, specify tie-breakers and what changes during traversal can do. For an effectful operation that can be retried after an uncertain result, define whether repeating it repeats the effect. Use an idempotent operation, scoped request identity with a deduplication lifetime, or reconciliation when required; a retry alone is not safe. Specify concurrency/conflict and partial-success behavior where meaningful (E3 handles execution policy).

Test representative requests against the actual boundary, including edge cases in documented guarantees. Use current protocol-specific guidance; HTTP conventions are not universal.

Further detail, only if needed:
- [Resource and operation API design](contracts/api/resource-design.md) — resource-oriented or command interfaces
- [Error taxonomy and recovery](contracts/api/errors.md) — failures across boundaries
- [Idempotency and ambiguous outcomes](contracts/api/idempotency.md) — retries of side-effecting operations
- [Pagination, filtering and ordering](contracts/api/pagination.md) — bounded collection queries

## C4 Compatibility and contract evolution

Identify actual consumers, stability commitments and deployment constraints before modifying an interface. Compatibility includes source/build, wire/schema and observable behavior. A field addition can break strict consumers; a changed default, new limit or changed ordering may break behavior without changing a schema. Distinguish guarantees from incidental behavior, but investigate actual reliance before removing the latter.

If consumers can be updated together, direct replacement may be simpler than supporting two versions. If they cannot, compare additive change, a versioned contract or a deliberate transition with deprecation and removal conditions (M3). Do not retain unused paths merely because compatibility is theoretically possible. Check representative old-client/new-provider combinations, error meanings and semantic expectations, not schema compilation alone. Document deliberate breaking changes, and keep tests tied to the approved contract rather than automatically accepting new outputs.

Further detail, only if needed:
- [Schema and API compatibility](contracts/api/schema-compatibility.md) — changing published interfaces

## References

- [Joshua Bloch, How to design a good API](https://research.google/pubs/how-to-design-a-good-api-and-why-it-matters/) — API design background, C1–C3.
- [Google Cloud API design guide](https://docs.cloud.google.com/apis/design/) — resource-oriented examples, C3; its conventions are not universal protocol rules.
- [Google AIP-180, Backwards compatibility](https://google.aip.dev/180) — C4, source/wire/semantic compatibility in its API context.
- [Microsoft Azure API design](https://learn.microsoft.com/en-us/azure/architecture/microservices/design/api-design) — network API trade-offs, C3–C4.
- [Google AIP-155, Request identification](https://google.aip.dev/155); [AIP-158, Pagination](https://google.aip.dev/158) — C3, examples for resource APIs; not universal requirements.
