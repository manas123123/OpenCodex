# Decision tables and combinatorial testing

**Consult when:** interacting business rules.

## Decision and method

List conditions that determine an outcome and actions each rule permits. Build feasible rows, excluding impossible combinations with documented reasons. Include denial and default behavior; distinguish precedence when rules conflict. Reduce equivalent rows only when the omitted conditions provably do not affect the result. For a large parameter space, use pairwise or higher-order combinations to exercise interactions but retain explicit high-risk combinations that such coverage can miss. Pairwise is not exhaustive. Decision tables are especially useful for permissions, eligibility and pricing rules.

## Check the decision

Trace every feasible decision row to a test or justified omission. Alter a priority or condition and confirm the suite detects the changed rule.

## References and further reading

[istqb](https://astqb.org/4-2-black-box-test-techniques/). Adapt examples and mechanisms to the actual stack.
