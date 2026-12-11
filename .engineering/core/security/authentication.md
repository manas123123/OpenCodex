# Authentication and session lifecycle

**Consult when:** identity or credentials.

## Decision and method

Prefer established identity mechanisms and maintained libraries. Define trusted issuer, intended audience, credential validity and identity mapping; do not infer identity from client-submitted labels. Plan session issuance, rotation, expiry, revocation and account recovery according to actual risk. Separate authentication from permission checks. When credentials are stored, transmitted or cached, use platform-recommended protections and do not log secrets. Avoid designing proprietary authentication protocols. Local single-user software may rely on the OS identity boundary if its threat model supports that assumption.

## Check the decision

Test missing, invalid, expired and revoked credentials, identity switching and recovery; verify failure does not grant privileges. Consult the actual protocol and platform security specifications.

## References and further reading

[owasp](https://cheatsheetseries.owasp.org/). Adapt examples and mechanisms to the actual stack.
