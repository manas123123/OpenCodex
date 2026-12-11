# Layered architecture

**Consult when:** stable responsibility layers.

## Decision and method

Use layers when responsibilities naturally differ: presentation/transport, application coordination, domain policy and infrastructure. Choose dependency constraints explicitly; do not confuse layer with process or deployment tier. A domain policy should not import HTTP or database transport simply because the request starts there. An application operation can coordinate domain decisions and persistence. Bypass a layer only where its abstraction adds no value and boundary rules permit it. Avoid mandatory controller-service-repository wrappers for simple CRUD; use the smallest meaningful structure. Separate a layer when it owns decisions or isolates variation, not because a template has a folder.

## Check the decision

Trace one request and one policy change. Inspect imports, identify the owner of the rule, and count pass-through layers that make no meaningful decision.

## References and further reading

[arch](https://learn.microsoft.com/en-us/azure/architecture/guide/architecture-styles/); [fowler](https://www.martinfowler.com/eaaCatalog/). Adapt examples and mechanisms to the actual stack.
