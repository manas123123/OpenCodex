# Security

Scope: technology-independent secure design and boundary reasoning. Use relevant platform standards and threat-specific references for implementation; web application controls are not automatically required for offline software.

## S1 Threats and trust boundaries

Identify assets, actors, entry points, privileged effects, dependencies and trust boundaries. Trace untrusted input, files, network data or external processes to sensitive effects. Consider abuse cases by impact and plausible exposure; a short threat assessment can suffice for a small application. Match controls to actual threats, including local threats where relevant. Do not add identity infrastructure without an identity boundary.

Place protection where all relevant paths to the protected effect must pass it. Use least privilege and fail-safe defaults; decide what happens when a dependency or policy source is unavailable. Add independent defenses when a realistic failure of one control would otherwise cause substantial harm; duplicate checks with the same blind spot are not meaningful defense in depth. Verify alternate entry points and privilege boundaries, and revise the threat assessment when exposure or assets change.

Further detail, only if needed:
- [Threat modeling and trust boundaries](security/threat-modeling.md) — new capability or changed trust boundary

## S2 Authentication and authorization

Authentication establishes identity; authorization determines whether that identity may perform a specific action on a resource. Enforce policy at the authoritative effect boundary, including alternate handlers, background jobs and direct service calls that can reach protected state. Do not rely on UI visibility, externally supplied ownership fields or a valid session alone. Legitimate public operations must be intentionally public; deny protected operations when necessary identity or policy evidence is missing.

Centralize common policy when semantics match, but keep resource-specific decisions where authoritative data is available. Consider whether ownership or permissions can change between checking and committing; enforce the invariant at the appropriate consistency boundary. Consider session expiry, revocation and tenant isolation according to the actual threat. Test anonymous, wrong-role, wrong-owner and alternate-path access, with assertions that forbidden effects never occur. Prefer established platform mechanisms over custom authentication or cryptography.

Further detail, only if needed:
- [Authentication and session lifecycle](security/authentication.md) — identity or credentials
- [Authorization and tenancy](security/authorization.md) — protected resources or actions

## S3 Input and dangerous operations

Bound untrusted input size and complexity before expensive processing. Parse into constrained forms, validate structural requirements and operation-specific semantics where authoritative context exists. Do not confuse validation with making a dangerous sink safe. Use parameterized query APIs, structured process arguments, context-appropriate output encoding and safe file/URL handling appropriate to the threat. Consider canonicalization, redirects and alternate representations when interpreting paths or URLs; enforce constraints on the actual destination/effect, not only the original string.

Avoid unsafe deserialization or interpreter evaluation of untrusted data. Preserve validated representations internally where useful; check again when crossing a distinct trust boundary or when assumptions may have changed. Do not duplicate identical validation at every call as a substitute for responsibility ownership. Test malformed, oversized and unauthorized input and verify rejection before forbidden effects. Consult technology-specific guidance for actual sink protections; a generic validation helper is not a universal sanitizer.

Further detail, only if needed:
- [Input validation and safe interpretation](security/input-and-injection.md) — untrusted inputs, queries, commands or files
- [Untrusted content and AI tool boundaries](security/agent-boundaries.md) — applications with model-driven tools

## S4 Secrets, dependencies and exposure

Minimize sensitive data collection, privileges and exposure throughout storage, transit, processing, logs, backups and deletion. Choose protections based on the asset and threat; use established cryptography/protocols, not homegrown schemes. Keep secrets out of source, build artifacts, logs and client-side bundles; use appropriate credential storage, narrow scope, and rotation/revocation plans where needed. Validate deployed defaults and redact diagnostics.

Treat build tools, dependencies and updates as part of the trust chain. Before introducing a dependency, review provenance, required privileges, maintenance, transitive dependencies and known vulnerabilities; weigh capability/complexity with D5. Use appropriate lockfiles, trusted registries, artifact integrity and controlled build/update paths for the ecosystem. Avoid untrusted install scripts and unexpected permissions. Do not assume pinned or signed software is harmless. Check release artifacts and deployment settings, not just source. Scanners find classes of known problems; plan for updating or replacing affected components.

Further detail, only if needed:
- [Secrets and sensitive data lifecycle](security/secrets-and-data.md) — credentials, PII or confidential information
- [Software supply-chain integrity](security/supply-chain.md) — dependency or release changes

## S5 Security evidence

Use S1's threat assessment to select security evidence: trace actual protected effects, test control failures and alternate entry points, inspect configuration and release artifacts for exposure, and verify relevant access-control and disclosure regressions. Test that an unauthorized or rejected action leaves protected state unchanged, not merely that an error is returned. Select static analysis, dependency scanning and applicable standards according to risk. OWASP ASVS is useful for web applications, not a universal checklist.

For high-impact changes, seek independent review or specialized assessment where appropriate. Do not treat a scan without findings as evidence of complete security. Record unresolved threats, untested deployment assumptions and relevant environment limitations. Use V4 to challenge test adequacy rather than adding redundant security test procedures here.

Further detail, only if needed:
- [Security verification and abuse cases](security/security-verification.md) — high-risk changes and threat coverage

## References

- [Saltzer and Schroeder, Protection of Information in Computer Systems (1975)](https://www.cs.virginia.edu/~evans/cs551/saltzer/) — S1–S2.
- [OWASP Threat Modeling](https://cheatsheetseries.owasp.org/cheatsheets/Threat_Modeling_Cheat_Sheet.html) — S1, S5.
- [OWASP Authorization](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html) — S2.
- [OWASP Input Validation](https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html); [Secure Product Design](https://cheatsheetseries.owasp.org/cheatsheets/Secure_Product_Design_Cheat_Sheet.html) — S3–S4.
- [OWASP ASVS](https://owasp.org/projects/asvs/) — S5, web application scope.
- [OWASP Secrets Management](https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html); [Software Supply Chain Security](https://cheatsheetseries.owasp.org/cheatsheets/Software_Supply_Chain_Security_Cheat_Sheet.html) — S4, adapt to actual environment.
