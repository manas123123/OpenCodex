# Technical debt and replacement decisions

**Consult when:** deciding whether to rewrite or extend.

## Decision and method

Identify concrete cost of the current design: recurring defects, changes spanning unrelated modules, operational burden or blocked requirements. Compare repairing the owner, consolidating duplicates, replacing a bounded component and full rewrite. Include migration, hidden requirements, compatibility and user disruption in the estimate. A different architecture is not inherently better; avoid a rewrite based on aesthetics alone. Temporary parallel implementations need ownership, exit criteria and a removal plan. Prefer the smallest coherent intervention that solves the underlying problem.

## Check the decision

Demonstrate the targeted cost before and after using a real change scenario or failure. Verify replacement equivalence where required and ensure obsolete paths are removed after migration.

## References and further reading

[wrong](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction); [refactor](https://martinfowler.com/bliki/OpportunisticRefactoring.html). Adapt examples and mechanisms to the actual stack.
