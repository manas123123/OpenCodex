# Composition and orchestration

**Consult when:** multiple effects in a use case.

## Decision and method

Write the use case as effects and decisions: validate, authorize, reserve, persist, notify, clean up. Identify the owner of each and which can fail after another succeeds. A coordinator owns sequencing and cross-module policy, not the participant's local invariants. Prefer a local transaction when possible; if operations cross independent systems, distinguish durable progress, compensation and ambiguous effects. Event choreography is useful for independent reactions, but hard to understand when global workflow state must be inferred from several handlers. Keep the transaction or workflow boundary visible.

## Check the decision

Interrupt at each meaningful effect boundary and check observable state, allowed retries and recovery. Trace the same operation through alternate entry points.

## References and further reading

[patterns](https://learn.microsoft.com/en-us/azure/architecture/patterns); [parnas](https://doi.org/10.1145/361598.361623). Adapt examples and mechanisms to the actual stack.
