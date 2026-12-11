# Consistency models and concurrent histories

**Consult when:** shared state across independent components.

## Decision and method

Define the histories clients are allowed to observe. A successful write might need immediate visibility to every later operation, visibility only to the writer, monotonic reads, or eventual convergence. Specify scope: a single object and a multi-record transaction are different guarantees. Choose the weakest guarantee that actually meets requirements, accounting for coordination cost, outages and conflict handling. Do not infer linearizability from a single-node database, eventual consistency from asynchronous code, or a guarantee from a product label. Explicitly describe allowed stale data and concurrent updates.

## Check the decision

Construct concrete concurrent histories, including partition, timeout and recovery scenarios. Check whether observed ordering and values are allowed by the stated contract; test multi-object invariants separately.

## References and further reading

[Background and further reading](https://jepsen.io/consistency/models). Adapt examples to the actual stack.
