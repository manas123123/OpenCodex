# Algorithm and data structure selection

**Consult when:** nontrivial algorithmic choice.

## Decision and method

Derive operations, cardinality, distribution, update frequency, ordering, memory and worst-case needs. Use arrays for compact iteration, hash maps for key lookup when hashing is appropriate, ordered trees or sorted sequences for range queries, heaps for repeated extremum selection, and graphs for explicit relationships. Consider setup cost, mutation cost and locality as well as asymptotic bounds. Prefer a simple proven library algorithm over custom implementation unless requirements differ. For scheduling, search or optimization specify the objective and constraints before selecting greedy, dynamic programming or another approach; a greedy choice needs justification.

## Check the decision

Compare against an exhaustive or simpler reference on small cases, then measure representative large inputs including worst plausible distributions. Check correctness, memory and runtime.

## References and further reading

[Background and further reading](https://ocw.mit.edu/courses/6-046j-introduction-to-algorithms-sma-5503-fall-2005/). Adapt examples to the actual stack.
