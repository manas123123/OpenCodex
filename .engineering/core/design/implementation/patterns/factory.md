# Factories and builders

**Consult when:** nontrivial construction policy.

## Decision and method

Centralize construction when choosing a concrete implementation or enforcing multi-step initialization is a meaningful decision. Prefer a validated constructor for one type; use a factory function when selection depends on configuration or runtime capability. Use a builder only if there are numerous optional settings or staged construction constraints; ensure build validates the complete result. Do not expose half-constructed objects or create factories for every ordinary constructor. Keep ownership and cleanup clear if construction allocates external resources.

## Check the decision

Test invalid configurations, failure halfway through initialization and each supported implementation selection. Ensure the result satisfies the same public invariants.

## References and further reading

[Background and further reading](https://refactoring.guru/design-patterns/catalog). Adapt examples to the actual stack.
