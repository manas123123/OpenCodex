# Microservices

**Consult when:** independent deployment or scaling.

## Decision and method

Consider separate services when capabilities require independent rollout, security isolation, load scaling or failure containment that cannot be achieved economically in one process. Choose service boundaries around cohesive business ownership and data authority. Treat network calls as unreliable and latency-bearing; make operation and recovery contracts explicit. A shared database schema that all services modify undermines autonomy. Budget observability, integration, deployment and incident response before choosing separation. A small team or strongly atomic workflow often benefits more from an in-process boundary. Avoid distributed monoliths whose services must deploy in lockstep.

## Check the decision

Test independent rollout and failure of a downstream service. Trace end-to-end latency, authorization and partial completion. If services require coordinated changes for ordinary features, reconsider the boundary.

## References and further reading

[arch](https://learn.microsoft.com/en-us/azure/architecture/guide/architecture-styles/). Adapt examples and mechanisms to the actual stack.
