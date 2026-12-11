# Data access, batching and indexing

**Consult when:** expensive or repeated storage operations.

## Decision and method

Trace how many storage operations and rows/bytes an application action requests. Look for per-item queries, repeated scans, unnecessary columns and sorting. Batch when it reduces total I/O without violating latency or isolation; cap batch size. Select indexes from actual query predicates, ordering and cardinality; they cost storage and write work. Use the engine's query plan and representative data rather than guessing. Avoid eager loading entire graphs to eliminate queries when most data is unused. Preserve pagination, authorization and consistency semantics when changing query shape.

## Check the decision

Measure query count, scanned versus returned rows and latency under realistic cardinalities. Test sparse results, ordering, empty input and maximum batch sizes.

## References and further reading

[perf](https://www.brendangregg.com/methodology.html); [unique](https://www.postgresql.org/docs/current/index-unique-checks.html). Adapt examples and mechanisms to the actual stack.
