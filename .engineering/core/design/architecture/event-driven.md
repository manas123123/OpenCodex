# Event-driven architecture

**Consult when:** asynchronous independent consumers.

## Decision and method

Use events for facts that occurred, and commands for requested actions. Asynchronous coordination is useful when producers should not wait for independent consumers or work must be buffered; synchronous calls are simpler when an immediate decision is required. Define delivery, ordering scope, duplicate handling, retention, schema evolution and failure policy. Design consumers to tolerate the actual delivery semantics. If publishing must agree with a durable state change, use a mechanism such as a transactional outbox rather than assuming two independent writes are atomic. Do not introduce event sourcing merely because an event bus exists.

## Check the decision

Replay duplicate and reordered events within allowed delivery semantics; interrupt between durable mutation and publication, then recover. Verify resulting state and visibility guarantees.

## Further topic files

- [Pipes and filters](pipes-and-filters.md) — composable sequential data transforms.

## References and further reading

[arch](https://learn.microsoft.com/en-us/azure/architecture/guide/architecture-styles/); [patterns](https://learn.microsoft.com/en-us/azure/architecture/patterns). Adapt examples and mechanisms to the actual stack.
