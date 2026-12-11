# Refactoring and simplification

**Consult when:** structural change preserving behavior.

## Decision and method

Establish trustworthy characterization and requirement-based checks; they serve different purposes because existing behavior may include bugs. Identify the specific complexity or leaked responsibility. Perform coherent steps: move policy to its owner, reduce shared mutable state, inline trivial forwarding, separate wrongly generalized cases, and delete obsolete code. Prefer small reviewable transitions where compatibility or uncertainty is high; a coordinated replacement may be simpler for private code with comprehensive tests. Do not silently change public behavior under the label refactoring.

## Check the decision

Run behavioral checks before and after, inspect dependencies and compare representative changes. Confirm old paths have no required consumers before removing them; document deliberate behavior changes separately.

## References and further reading

[refactor](https://martinfowler.com/bliki/OpportunisticRefactoring.html); [wrong](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction). Adapt examples and mechanisms to the actual stack.
