# Schema and API compatibility

**Consult when:** changing published interfaces.

## Decision and method

Identify consumers, supported versions and which guarantees matter: source, binary, wire and behavioral compatibility differ. Adding a field can break strict decoders; adding an enum case can break exhaustive switches; changing a default can alter results without changing a schema. Prefer additive changes where consumers can tolerate them, document deprecation and migration, and version incompatible semantics deliberately. Distinguish persisted data compatibility from API compatibility. A private interface with all callers under one coordinated change may not need multi-version support.

## Check the decision

Run representative old consumers against the new implementation and new consumers against supported old versions. Check persisted fixtures and missing/unknown fields; test downgrade only if promised.

## References and further reading

[compat](https://google.aip.dev/180). Adapt examples and mechanisms to the actual stack.
