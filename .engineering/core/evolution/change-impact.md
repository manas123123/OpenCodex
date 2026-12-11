# Change impact and scope

**Consult when:** modifying existing code.

## Decision and method

Establish intended behavior and current baseline. Search known entry points, callers, contracts, data and tests for affected responsibilities; expand only when evidence reveals an additional dependency. Separate the requested behavior change from optional cleanup. Identify compatibility consumers, migration obligations and rollback constraints. For a defect, find the invariant or owner that failed rather than patching each symptom. Decide whether a local fix, consolidation, refactor or replacement is justified by the actual impact. Preserve unrelated edits and avoid broad formatting churn.

## Check the decision

Predict affected components and tests before editing. Review the final diff against the prediction, explain surprising changes and verify unrelated behavior remains unchanged.

## References and further reading

[review](https://google.github.io/eng-practices/review/reviewer/looking-for.html); [refactor](https://martinfowler.com/bliki/OpportunisticRefactoring.html). Adapt examples and mechanisms to the actual stack.
