# Domain types and invariants

**Consult when:** units, identity or impossible values.

## Decision and method

Identify distinctions that the program must preserve: currency and amount, UTC instant and local date, identifier and free text, absent and empty, valid and provisional data. Use language-supported types or validated constructors where they prevent real errors. Avoid wrapping every scalar without a meaningful invariant. Specify conversions and rounding at boundary points; never treat arbitrary floating-point comparison as a money contract. Model related fields together when their validity depends on one another. If data is mutable, enforce invariants on changes as well as construction.

## Check the decision

Test invalid construction, conversion boundaries, overflow, rounding and mismatched units. Verify external deserialization cannot create impossible states bypassing the constructor.

## References and further reading

[swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics). Adapt examples and mechanisms to the actual stack.
