# Plugin architecture

**Consult when:** genuine extension points.

## Decision and method

Separate a stable host capability from extensions that can be added or replaced independently. Define extension contract, compatibility, discovery, configuration and lifecycle. Prefer static registration for internal variants; dynamic loading is justified when third-party or runtime extensibility is required. Treat untrusted extensions as a security boundary: in-process interfaces alone do not sandbox code. Avoid plugins communicating through hidden shared state or requiring every host release to change their private API. Do not design an extensibility platform for hypothetical plugins.

## Check the decision

Implement a second extension, reject incompatible versions, and exercise initialization failure and unloading. Verify promised isolation with the actual runtime mechanism.

## References and further reading

[Background and further reading](https://www.oreilly.com/content/software-architecture-patterns/). Adapt examples to the actual stack.
