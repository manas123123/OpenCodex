# Repository

**Consult when:** separating domain access from persistence mechanics.

## Decision and method

Expose collection-like or operation-oriented access required by a domain rather than mirroring every storage query. For example, reserve inventory atomically may be a better persistence contract than fetch and save if concurrent changes are possible. Keep transaction boundaries explicit; do not hide important consistency or performance guarantees behind a generic CRUD interface. A repository is valuable when domain logic must not know storage mechanics, but simple data-oriented applications may use their database library directly. Avoid building a universal repository with unbounded filters.

## Check the decision

Verify query semantics and atomic operations against the real storage implementation. Check callers do not depend on private schema details and that the interface does not create N+1 access patterns.

## References and further reading

[Background and further reading](https://www.martinfowler.com/eaaCatalog/). Adapt examples to the actual stack.
