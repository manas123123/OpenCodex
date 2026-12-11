# Resource and operation API design

**Consult when:** resource-oriented or command interfaces.

## Decision and method

Start from caller goals and domain ownership, not existing database tables. Expose resources when identity and lifecycle are central; expose explicit operations for domain actions that cannot be expressed honestly as a field update. Group operations by coherent capabilities and name them using domain vocabulary. For HTTP respect method safety and idempotence, status semantics, representation and cache rules; verify protocol details rather than forcing HTTP conventions on local APIs. Avoid both a single opaque action endpoint for unrelated work and dozens of endpoint-specific copies of one policy.

## Check the decision

Trace create, query, update, deletion and domain-specific commands where applicable. Check that public operation boundaries enforce the same invariants and do not leak persistence layout unnecessarily.

## References and further reading

[api](https://docs.cloud.google.com/apis/design/); [http](https://www.rfc-editor.org/rfc/rfc9110.html). Adapt examples and mechanisms to the actual stack.
