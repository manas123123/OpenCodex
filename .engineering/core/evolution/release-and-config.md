# Release, deployment and configuration

**Consult when:** packaging or rollout.

## Decision and method

Define artifact identity, runtime requirements, configuration schema, defaults and environment-specific values. Separate secrets from ordinary settings and fail clearly when required values are missing. Prefer one reproducible artifact promoted through environments where practical. Choose direct release, staged rollout or feature flag based on blast radius, observability and rollback needs. Feature flags need safe defaults and removal criteria. Treat schema changes and external state separately from code rollback. For desktop or CLI tools, include installation, upgrade and uninstall behavior for supported platforms.

## Check the decision

Install or deploy from clean inputs, test upgrade from supported versions, exercise invalid configuration and rollback/recovery. Check the actual delivered artifact rather than only source-tree execution.

## References and further reading

[ci](https://martinfowler.com/articles/continuousIntegration.html); [ssdf](https://csrc.nist.gov/pubs/sp/800/218/final). Adapt examples and mechanisms to the actual stack.
