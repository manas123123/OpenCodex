# Software supply-chain integrity

**Consult when:** dependency or release changes.

## Decision and method

Review package origin, maintenance, license, permissions and transitive dependencies. Pin or lock resolved dependencies where the ecosystem supports it and use trusted registries. Verify downloaded artifacts or signed releases when appropriate to the distribution model. Keep build credentials narrowly scoped and separate untrusted pull-request builds from release credentials. Treat generated code, install scripts and build plugins as executable code. Vulnerability scans support triage but cannot prove absence of malicious behavior or exploitable paths; evaluate actual reachability and patches. Prefer removing unnecessary dependencies over maintaining a large unused attack surface.

## Check the decision

Rebuild from the recorded inputs, inspect dependency changes, test artifact verification and check that untrusted build contexts cannot access release secrets.

## References and further reading

[ssdf](https://csrc.nist.gov/pubs/sp/800/218/final); [owasp](https://cheatsheetseries.owasp.org/). Adapt examples and mechanisms to the actual stack.
