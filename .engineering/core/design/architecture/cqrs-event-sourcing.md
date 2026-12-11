# CQRS and event sourcing

**Consult when:** different read/write needs or historical reconstruction.

## Decision and method

CQRS separates command and query models when read and write demands substantially differ; it need not imply two databases. Event sourcing derives state from a durable history of domain events; it is a separate choice. Choose it only when historical reconstruction or audit requirements justify replay, versioning and operational complexity. Define projection lag, read-your-writes expectations, event compatibility, snapshot rebuilding and deletion/privacy obligations. Prefer ordinary stored current state with audit records when sufficient. CQRS does not itself solve consistency, and append-only history is not automatically compliant audit evidence.

## Check the decision

Rebuild a projection from a fixture history, including old event versions. Verify duplicate handling, lag behavior and recovery, then compare complexity with an ordinary state model.

## References and further reading

[patterns](https://learn.microsoft.com/en-us/azure/architecture/patterns). Adapt examples and mechanisms to the actual stack.
