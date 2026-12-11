# Security verification and abuse cases

**Consult when:** high-risk changes and threat coverage.

## Decision and method

Derive security tests from threats and protected effects, not merely from public endpoint count. Include denied operations, resource-specific authorization, misuse of valid inputs, bypass through alternate entry points and failures of dependencies or enforcement. Test deployed configuration assumptions, not only unit logic. For high-impact boundaries use independent review and threat-specific tools in authorized environments. Distinguish scanner findings, proven vulnerabilities and unverified hypotheses. Do not infer security from passing functionality or a clean scan.

## Check the decision

Map each high-priority threat to an enforcement location, an attempted bypass and evidence. Record uncovered surfaces and unresolved assumptions rather than claiming comprehensive security.

## References and further reading

[ssdf](https://csrc.nist.gov/pubs/sp/800/218/final); [auth](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html). Adapt examples and mechanisms to the actual stack.
