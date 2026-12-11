# Resource ownership and lifecycle

**Consult when:** files, sockets, handles or background tasks.

## Decision and method

Assign each resource a creator, owner and release condition, including failure and cancellation paths. Reuse costly resources where safe, but do not share objects beyond their supported thread or lifetime rules. Bound pools and define acquisition timeouts. Start background work with an owner that can stop and join it; avoid detached tasks that silently continue after failure. Use language-supported scoped cleanup where available. On shutdown stop accepting new work, bound draining, release resources and make interrupted operations recoverable.

## Check the decision

Repeat successful and failing operations, inspect handles, memory and background task counts, then cancel and shut down under load. Verify resources return to a stable baseline.

## References and further reading

[swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics); [perf](https://www.brendangregg.com/methodology.html). Adapt examples and mechanisms to the actual stack.
