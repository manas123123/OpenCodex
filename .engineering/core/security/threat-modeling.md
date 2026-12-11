# Threat modeling and trust boundaries

**Consult when:** new capability or changed trust boundary.

## Decision and method

Identify assets, actors, entry points, trust boundaries and flows, including background jobs and administrative paths. For each flow ask whether identity, authority, confidentiality, integrity or availability can be violated. Consider a malicious caller, compromised dependency and ordinary operator mistake. Prioritize credible threats by impact and exposure; record concrete mitigations and residual risks. Use STRIDE categories as prompts if useful, not a mandated scoring exercise. Avoid assuming code inside one process or network is trustworthy. For a local offline tool, files and plugins can still cross trust boundaries.

## Check the decision

Trace a protected effect from every entry point, including alternate paths. Identify enforcement location and negative verification cases for each consequential threat.

## References and further reading

[owasp](https://cheatsheetseries.owasp.org/); [ssdf](https://csrc.nist.gov/pubs/sp/800/218/final). Adapt examples and mechanisms to the actual stack.
