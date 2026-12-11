# Concurrency and synchronization

**Consult when:** shared state or parallel work.

## Decision and method

Identify independent work, shared mutable state, synchronization points and ownership. Prefer removing sharing or making operations atomic to broad locking. Bound worker counts and queue sizes according to available resources; concurrency can improve latency while increasing total contention. Avoid holding locks across unrelated blocking operations and define lock ordering when multiple locks are unavoidable. Cancellation must reach work that no longer has a consumer; arrange cleanup and joining. Parallel execution is unnecessary for work already cheap or inherently sequential.

## Check the decision

Force competing writes, cancellation during work, queue saturation and shutdown. Use race detection where supported and confirm progress, resource release and invariant preservation.

## References and further reading

[swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics); [overload](https://sre.google/sre-book/addressing-cascading-failures/). Adapt examples and mechanisms to the actual stack.
