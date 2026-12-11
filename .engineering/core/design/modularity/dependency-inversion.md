# Dependency inversion and composition

**Consult when:** volatile external implementation or test seam.

## Decision and method

Distinguish the dependency used at runtime from the source dependency. Define a consumer-owned abstraction when the consumer's policy must survive changes to a mechanism. Assemble the implementation near the application entry point. Constructor or function arguments are usually adequate; dependency injection containers are justified by actual composition complexity. Avoid service locators and globally mutable registries that obscure dependencies. An interface that exactly copies every concrete method may add no isolation. Conversely, stable platform primitives can be depended on directly when the resulting coupling is acceptable.

## Check the decision

Replace the mechanism with a second real implementation or small test substitute; check that the policy and its callers need no changes and that lifecycle ownership stays explicit.

## References and further reading

[ports](https://alistair.cockburn.us/hexagonal-architecture); [parnas](https://doi.org/10.1145/361598.361623). Adapt examples and mechanisms to the actual stack.
