# Dependency selection and build-versus-buy

**Consult when:** new library or framework.

## Decision and method

Define required capability and its hard parts. Compare built-in support, a focused library, and a larger framework using interface fit, maintenance, dependency tree, portability, licensing, security and migration cost. Inspect real release history and current version documentation before committing. A small implementation can be cheaper for ordinary transformations; do not implement cryptography, complex parsers or security protocols casually. Avoid bringing in a large stack for one helper. Isolate the dependency only when its volatility or surface justifies a boundary. Record an exit strategy for critical vendor coupling.

## Check the decision

Prototype the hardest integration and verify the dependency's real behavior under failure; review licenses, lockfile and package provenance. Measure startup, size or runtime only where relevant.

## References and further reading

[ssdf](https://csrc.nist.gov/pubs/sp/800/218/final); [review](https://google.github.io/eng-practices/review/reviewer/looking-for.html). Adapt examples and mechanisms to the actual stack.
