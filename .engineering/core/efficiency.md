# Efficiency

Scope: computational and resource cost, bounded lifecycles, concurrency, operational reliability and measurement. General decision methods are linked below; runtime-specific algorithms, mechanisms and implementation details belong in optional modules.

## E1 Cost model and design

Estimate workload, input size/growth, frequency, latency/throughput goals and resource constraints before choosing a costly architecture. Trace an entire representative operation; estimate computation, allocations, data movement, network/storage calls, synchronization and fan-out. Include multiplicative work (per item, request, tenant or retry), peak resource demand and growth, not just the cost of a local function. Choose algorithms and data structures for actual operations, including locality and I/O.

Eliminate unnecessary work before adding an optimization mechanism. For repeated queries compare consolidation/batching with latency and memory costs; for repeated computation compare caching against freshness, invalidation and storage costs. Index only when read gains justify write and storage costs. Prefer a simpler design if it meets the workload envelope. Estimate an explicit budget for scarce resources or performance-sensitive paths; validate with realistic input/load and E4. Avoid claiming efficiency purely from fewer calls or better asymptotic complexity.

Further detail, only if needed:
- [Workload and cost modeling](efficiency/cost-modeling.md) — performance-sensitive design
- [Data access, batching and indexing](efficiency/data-access.md) — expensive or repeated storage operations
- [Caching and freshness](efficiency/caching.md) — repeated expensive reads

## E2 Resource ownership and concurrency

Identify who acquires, owns, limits and releases resources: files, sockets, tasks, locks, memory, transactions and subscriptions. Define bounds on queues, inputs, parallelism and caches where growth is possible; identify behavior on saturation (reject, delay, shed or degrade as appropriate). Make startup/configuration validation, shutdown, cancellation and cleanup explicit. Ensure partial initialization and early errors release what was acquired.

Prefer sequential work when it meets the goal; add concurrency for independent work, throughput or responsiveness only when expected benefit justifies synchronization and failure complexity. Protect shared state through ownership or suitable synchronization. Avoid blocking interactive paths, holding locks across unnecessary slow operations and unbounded background tasks. Choose limits from real capacity and workload rather than arbitrary large numbers. Verify repeated operations, saturation, cancellation, early failure and shutdown using runtime evidence where relevant.

Further detail, only if needed:
- [Concurrency and synchronization](efficiency/concurrency.md) — shared state or parallel work
- [Resource ownership and lifecycle](efficiency/resource-lifecycle.md) — files, sockets, handles or background tasks

## E3 Failure and reliability

Classify failures by invalid input, permanent, transient and uncertain outcome when it changes recovery. Specify which component owns recovery and which surfaces the failure; avoid silently fabricated success. For operations that may block, choose deadlines and propagate cancellation; allocate time across dependencies. Retry only if the failure is likely transient and the operation can be safely repeated or reconciled (C3); use bounded retry budgets, appropriate backoff/jitter and one deliberate retry owner to avoid multiplicative load. A timeout is not evidence that an effect did not occur.

Protect scarce resources from overload using E2 bounds. Define partial failure, cleanup and recovery behavior according to invariants; do not silently discard required work. Degrade gracefully only if the degraded result is acceptable and distinguishable. Avoid distributed-service mechanisms for a simple local program unless relevant. Test slow, failed and recovered dependencies and representative overload; check that error reporting and recovery preserve the stated contract.

Further detail, only if needed:
- [Deadlines, retries and backoff](efficiency/retries-timeouts.md) — unreliable remote operations
- [Backpressure, bulkheads and overload](efficiency/backpressure.md) — queues or saturated dependencies
- [Durability and partial failure recovery](efficiency/durability-recovery.md) — persistent or distributed effects

## E4 Measurement and optimization

Define a reproducible problem and baseline: environment, representative inputs, workload, cold/warm state and relevant metrics. Instrument or profile before choosing an expensive optimization. For interactive or service workloads, distinguish end-to-end latency, throughput, errors and saturation; inspect CPU, memory, I/O, queueing and contention where relevant. Use distributions when variation matters. Establish useful diagnostics at meaningful boundaries: operation duration/outcome, resource pressure and correlation identifiers where needed; avoid logging secrets (S4) or unbounded telemetry. A simple local application may need only targeted measurements and useful error context.

Compare candidate changes by impact, complexity and trade-offs; rerun comparable workloads, account for noise and verify behavior. Distinguish predicted improvement from measured improvement. Do not optimize a synthetic proxy that misses the real workload or claim a speedup from a single noisy result. Stop when requirements are met or additional work offers insufficient value.

Further detail, only if needed:
- [Observability and systematic debugging](efficiency/observability-debugging.md) — unknown failure or operational diagnosis
- [Performance measurement and profiling](efficiency/benchmarking.md) — optimization or regression claim

## References

- [Brendan Gregg, Performance Analysis Methodology](https://www.brendangregg.com/methodology.html) — E1, E4; select methodology by workload.
- [Google SRE, Addressing Cascading Failures](https://sre.google/sre-book/addressing-cascading-failures/) — E2–E3, service-specific examples.
- [AWS Builders' Library, Timeouts, retries and backoff with jitter](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/) — E3, distributed interactions.
- [Google SRE, Monitoring Distributed Systems](https://sre.google/sre-book/monitoring-distributed-systems/) — E4, service-oriented diagnostics; scale to actual application.
