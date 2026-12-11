# Information hiding and module boundaries

**Consult when:** choosing or changing module boundaries.

## Decision and method

Create a small ownership map: responsibility, decisions hidden, state owned, public operations, consumers, changes likely to affect it. Compare two candidate partitions by tracing the same three changes: policy update, storage replacement, new consumer. A good boundary localizes change without exposing the mechanism. Co-change between two modules may result from a shared feature, not a bad boundary; investigate whether their interfaces leak policy or representation. Separate independently changing policy from mechanism. Repeat the ownership map within a complex module: identify children that hide real decisions, the parent’s composition responsibility and the operations exposed to callers. Keep sibling interaction explicit; do not route all calls through a generic manager or expose child internals simply to reduce forwarding. A nested directory is not itself an encapsulation boundary; use the language’s visibility and import mechanisms. Stop at cohesive, easily understood implementations. Prefer merging shallow modules that only forward calls, unless they enforce real isolation. Keep independently meaningful small utilities.

## Containment example

An application may contain A, B, C and D. A contains AA and AB; D contains DA and DB; B and C are cohesive leaf modules. AB or DA may later contain children if complexity warrants it. This describes responsibility ownership, not who calls whom. If D needs a service from A, use A's public contract (which may deliberately expose an operation provided by AB); do not reach into AB's private implementation. Within A, AA and AB can collaborate through explicit local contracts. The same rule applies at every depth. Keep a simple leaf simple; do not add artificial parent wrappers or require symmetrical nesting. Use package visibility, import conventions, tests or existing dependency checks as appropriate to the stack.

## Check the decision

For each proposed module name one private decision a caller need not know; identify every external dependency on its internal data. Trace a representative end-to-end operation, then zoom into one complex module. Check that its internal change does not require unrelated callers to change, and that a reader can locate the actual owner without opening unrelated code. Reject a split that only adds navigation.

## References and further reading

[parnas](https://doi.org/10.1145/361598.361623). Adapt examples and mechanisms to the actual stack.
