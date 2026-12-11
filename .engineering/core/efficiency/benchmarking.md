# Performance measurement and profiling

**Consult when:** optimization or regression claim.

## Decision and method

Establish a repeatable baseline with representative workload and environment. Measure the user-facing outcome and relevant resource costs; use profiling to locate the dominant contribution. Separate cold startup, warm steady state and long-duration behavior where relevant. Repeat experiments, vary one meaningful factor, and record variability rather than selecting the fastest run. Use a controlled comparison of equivalent results; incorrect shortcuts are not valid performance gains. Consider measurement overhead, compiler settings, cache effects and realistic data sizes.

## Check the decision

Run identical baseline and candidate workloads, check output equivalence and report distribution or repeat measurements plus conditions. Reject an optimization that gains little but substantially increases maintenance complexity.

## References and further reading

[perf](https://www.brendangregg.com/methodology.html). Adapt examples and mechanisms to the actual stack.
