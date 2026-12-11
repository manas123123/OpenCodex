# Workload and cost modeling

**Consult when:** performance-sensitive design.

## Decision and method

Identify the operation, input cardinality, request frequency, data size, concurrency and limiting resource. Estimate work per request and multiply by workload: CPU, allocation, storage I/O, network transfers and fan-out. Choose algorithms/data structures by required operations and realistic distribution, not only worst-case complexity. A linear scan may be cheaper for a tiny collection; an index may earn its cost for repeated large lookups. Consider write amplification and memory overhead. Trace cross-boundary work, including hidden serialization and repeated fetching, before micro-optimizing local functions.

## Check the decision

Compare estimated and measured resource use at representative and upper-bound inputs. Explain deviations and verify optimization has not moved the bottleneck or changed behavior.

## Further topic files

- [Algorithm and data structure selection](algorithms-and-data-structures.md) — nontrivial algorithmic choice.

## References and further reading

[perf](https://www.brendangregg.com/methodology.html). Adapt examples and mechanisms to the actual stack.
