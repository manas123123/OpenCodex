# Quality attribute scenarios

**Consult when:** competing quality goals.

## Decision and method

Convert an adjective into a decision constraint: stimulus, actor/source, operating condition, affected component, expected response, measurable bound. Example: after a dependency becomes unavailable during a normal request, return a bounded error without writing partial state. Identify which requirements are mandatory versus preferences. Compare at least the simplest viable alternative and the candidate under the same scenarios; identify where each moves complexity and cost. Record assumptions that would invalidate the choice. Avoid assigning arbitrary latency or availability targets without a workload or user need.

## Check the decision

Trace a normal operation, an adverse condition and a plausible future change. Measure or simulate the response where the architecture claims a numerical guarantee; mark estimates as estimates.

## References and further reading

[sei](https://www.sei.cmu.edu/library/modifiability-tactics/); [swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics). Adapt examples and mechanisms to the actual stack.
