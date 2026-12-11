# Data modeling and storage constraints

**Consult when:** durable state and relational integrity.

## Decision and method

Map logical entities, identities, relationships, cardinality, ownership and lifecycle before choosing storage representation. Express durable uniqueness and referential integrity at the storage boundary where concurrent writers cannot bypass them. For relational data, start by separating independent facts to avoid update anomalies; denormalize only for a concrete read requirement and define how copies remain consistent. Distinguish missing, unknown and deleted states. Select keys using stability and access patterns, not display labels that may change. Decide deletion and retention behavior before introducing cascades.

## Check the decision

Try duplicate creation, orphaned references, concurrent writers and deletion with dependent data. Trace the common read/write queries and confirm authoritative facts have one clear owner.

## References and further reading

[fowler](https://www.martinfowler.com/eaaCatalog/); [unique](https://www.postgresql.org/docs/current/index-unique-checks.html). Adapt examples and mechanisms to the actual stack.
