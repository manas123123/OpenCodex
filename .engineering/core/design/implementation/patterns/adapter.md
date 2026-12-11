# Adapter

**Consult when:** mismatched external interfaces.

## Decision and method

Translate a provider’s interface into the consumer’s domain contract. Keep conversions, error mapping, units and lifecycle assumptions in the adapter; do not silently discard meaningful provider semantics. For example, map an external shipping response to the local quote type with explicit currency and delivery guarantees. For equivalent integrations, use a consistent consumer-facing contract and error/lifecycle conventions; preserve genuine provider-specific capabilities through explicit differences. A function can be an adapter. Use a separate module if the boundary is meaningful; avoid wrapping a library that already exposes the required interface. Unlike a facade, the goal is interface compatibility, not merely a simpler API.

## Check the decision

Run the adapter against realistic provider responses, failures and missing fields. Verify the consumer receives equivalent semantics from different supported providers.

## References and further reading

[Background and further reading](https://refactoring.guru/design-patterns/catalog). Adapt examples to the actual stack.
