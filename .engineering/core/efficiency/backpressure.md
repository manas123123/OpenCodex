# Backpressure, bulkheads and overload

**Consult when:** queues or saturated dependencies.

## Decision and method

Identify the bottleneck and enforce a bounded admission policy. Use a bounded queue only when waiting can still meet the deadline; otherwise reject, degrade or shed work according to priority. Isolate resource pools when one traffic class could starve another. A circuit breaker can avoid repeated calls during persistent dependency failure, but adds state and recovery behavior; timeouts and bounded retries may suffice. Do not grow queues or spawn unlimited work to hide overload. Tell consumers how rejection and recovery behave.

## Check the decision

Drive arrival rate above capacity and observe queue length, tail latency, dropped work, memory and recovery. Ensure the system recovers when load subsides and protected work retains its intended share.

## References and further reading

[overload](https://sre.google/sre-book/addressing-cascading-failures/); [patterns](https://learn.microsoft.com/en-us/azure/architecture/patterns). Adapt examples and mechanisms to the actual stack.
