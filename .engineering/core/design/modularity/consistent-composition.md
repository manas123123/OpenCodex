# Consistent modular composition

**Consult when:** adding comparable modules, consolidating shared policies or choosing integration boundaries.

## Decision and method

Compare representative modules by responsibility, inputs/outputs, error semantics, lifecycle, diagnostics, naming and file organization. Distinguish a convention (a consistent way to implement comparable behavior) from a policy (a rule that needs an authoritative owner). Use conventions even when implementations differ; centralize behavior only when semantics and reasons to change genuinely match. Scope shared capabilities to their natural owner rather than a catch-all common module. Avoid turning independent policies into a flag-heavy abstraction. Connect compatible contracts directly; use an adapter for semantic/interface mismatch, or a connector for meaningful protocol or lifecycle management. Keep domain rules with their owners.

## Example: API gateway

A shared request-processing capability owns common prechecks and request context; the API module contains endpoint/capability modules. Peers use consistent input/response, structured logging and error conventions, retaining their own domain-specific validation and business decisions. Enforce shared checks at actual protected boundaries, including resource-specific authorization where required, and account for alternate entry points. A common logger or middleware can implement shared mechanisms without owning domain behavior. Do not create an adapter for every endpoint just to match a diagram.

## Check the decision

Trace requests through two peers, including rejection and failure. Can the same policy change be made in one owner? Can a maintainer navigate the second module using knowledge of the first? Do diagnostics and errors have consistent meanings without exposing sensitive data? Verify that domain-specific exceptions remain explicit, shared checks cannot be bypassed, and adapters preserve meaning rather than hiding failures.

## References and further reading

[Information hiding (Parnas)](https://doi.org/10.1145/361598.361623) · [API design guide](https://docs.cloud.google.com/apis/design/) · [Adapter](../implementation/patterns/adapter.md). API examples are illustrative, not universal protocol rules.
