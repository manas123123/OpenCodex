# Transactions and isolation

**Consult when:** multi-write invariants or concurrent updates.

## Decision and method

List invariants that must hold together and identify the smallest atomic operation that maintains them. A check followed by a write is not automatically safe under concurrency. Use a conditional update, unique constraint, lock, version check or transaction isolation appropriate to the actual storage engine. Isolation level names alone do not establish every anomaly guarantee; consult the engine's documented behavior. Keep transactions short and avoid blocking network calls within them unless deliberately designed. Across independent stores, do not promise atomicity without a mechanism; define recovery or compensation.

## Check the decision

Force two concurrent operations to compete for the same resource, and inject failure between writes. Verify neither overselling nor partial mutation occurs; test conflict retries against the complete transaction.

## Further topic files

- [Consistency models and concurrent histories](consistency-models.md) — shared state across independent components.

## References and further reading

[pg](https://www.postgresql.org/docs/current/sql-set-transaction.html); [unique](https://www.postgresql.org/docs/current/index-unique-checks.html). Adapt examples and mechanisms to the actual stack.
