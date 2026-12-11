# Modular monolith

**Consult when:** multiple capabilities in one deployment.

## Decision and method

Start with one deployment when operational and scaling requirements do not demand separation. Define capability modules with private implementation and owned policies. Permit communication through narrow public operations; do not allow unrelated modules to write another module’s data directly merely because they share a database. A cross-module operation may use a local transaction where that matches invariants. Shared process does not imply shared everything. Split deployment later only when independent release, resource isolation, failure containment or ownership genuinely requires it. Do not add message brokers or internal networking to simulate microservices prematurely.

## Check the decision

Trace a cross-capability operation and a module-internal schema change. Confirm that public contract boundaries hold and unrelated modules need not change.

## Further topic files

- [Plugin architecture](plugin-architecture.md) — genuine extension points.

## References and further reading

[parnas](https://doi.org/10.1145/361598.361623); [arch](https://learn.microsoft.com/en-us/azure/architecture/guide/architecture-styles/). Adapt examples and mechanisms to the actual stack.
