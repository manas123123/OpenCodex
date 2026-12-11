# Strategy

**Consult when:** interchangeable algorithms.

## Decision and method

Give the consumer one behavioral contract, with a separate choice of how to implement it. For a discount calculator, pass a pricing function or small strategy object selected by the actual pricing rule. Avoid dynamic dispatch and a hierarchy when a single simple conditional is sufficient. A strategy is appropriate when alternatives vary independently, need separate testing, or are injected by configuration. Do not let the consumer branch on strategy-specific details; if it must, reconsider the common contract. Distinguish strategy (choosing behavior) from adapter (fitting an external interface).

## Check the decision

Test the contract for each actual strategy, including rejection cases. Add a representative second strategy without changing the consumer; check that the selection mechanism remains simple.

## References and further reading

[Background and further reading](https://refactoring.guru/design-patterns/catalog). Adapt examples to the actual stack.
