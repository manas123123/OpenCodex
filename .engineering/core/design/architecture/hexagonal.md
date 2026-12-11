# Ports and adapters

**Consult when:** isolating external dependencies.

## Decision and method

Place application behavior behind interfaces representing its own needs, not the shape of a vendor SDK. Driving adapters translate input into application operations; driven adapters implement outbound capabilities. For an order submission, a payment port might expose authorize rather than every provider endpoint. Keep the assembly of concrete adapters at an entry point or composition root. Introduce a port when isolation, substitutability or explicit boundary policy earns its cost. A direct dependency is fine if there is no meaningful boundary to protect. Avoid one interface per class or mirrored wrappers around stable libraries.

## Check the decision

Exercise a use case with a small alternative adapter; separately test the real adapter against its actual contract. Confirm the core does not need transport-specific types.

## References and further reading

[ports](https://alistair.cockburn.us/hexagonal-architecture). Adapt examples and mechanisms to the actual stack.
