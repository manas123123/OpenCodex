# Nonfunctional acceptance testing

**Consult when:** performance, reliability or portability guarantees.

## Decision and method

Convert each quality requirement into a workload, environment, metric and acceptable bound. Exercise startup, steady state, sustained load, shutdown and adverse conditions as relevant. For portability test supported OS/runtime combinations, paths, locales and realistic packaging. For resource constraints inspect tail latency, memory growth, file descriptors, disk usage or other limiting resources instead of a single average. Distinguish capacity tests from stress tests that deliberately exceed capacity. Do not claim universal performance from one development machine.

## Check the decision

Record version, hardware, dataset, workload and repeatability. Confirm both normal guarantees and degradation behavior, and explicitly mark environments or conditions not tested.

## References and further reading

[swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics); [sre](https://sre.google/sre-book/monitoring-distributed-systems/). Adapt examples and mechanisms to the actual stack.
