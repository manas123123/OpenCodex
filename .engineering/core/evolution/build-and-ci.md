# Build reproducibility and continuous integration

**Consult when:** build or integration pipeline.

## Decision and method

Define the supported toolchain, dependency resolution, build entry point and required checks. Keep build configuration versioned and avoid hidden reliance on a developer machine. Run fast meaningful checks on changes and slower relevant checks at appropriate gates; retain diagnostics and fail when required checks fail. CI is frequent integration and feedback, not simply having a YAML file. Keep secrets out of untrusted jobs, minimize flaky tests by controlling external state and avoid silently rerunning until green. A small local utility may need only a reproducible command and tests.

## Check the decision

Build and test from a clean checkout with documented inputs. Break a meaningful requirement and verify the gate rejects it; check that generated artifacts correspond to recorded source and configuration.

## References and further reading

[ci](https://martinfowler.com/articles/continuousIntegration.html); [ssdf](https://csrc.nist.gov/pubs/sp/800/218/final). Adapt examples and mechanisms to the actual stack.
