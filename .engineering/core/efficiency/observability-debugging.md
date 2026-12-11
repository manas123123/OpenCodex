# Observability and systematic debugging

**Consult when:** unknown failure or operational diagnosis.

## Decision and method

Start from a reproducible symptom and expected behavior. Narrow by time, affected inputs, version and subsystem; form hypotheses that predict different observations, then choose the cheapest discriminating experiment. Use structured diagnostic events with correlation and safe context; monitor relevant latency, traffic, errors and saturation when operating a service. Trace cross-component work only where useful. Avoid logging secrets, unbounded payloads or high-cardinality labels that explode storage. Distinguish root cause from symptoms and avoid rewriting code before understanding the failure.

## Check the decision

Reproduce the symptom before the fix, show which observation disproved alternatives, then verify the repair and regression. Check that useful diagnostics remain available without excessive noise.

## References and further reading

[sre](https://sre.google/sre-book/monitoring-distributed-systems/); [perf](https://www.brendangregg.com/methodology.html). Adapt examples and mechanisms to the actual stack.
