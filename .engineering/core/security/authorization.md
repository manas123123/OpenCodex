# Authorization and tenancy

**Consult when:** protected resources or actions.

## Decision and method

Express permissions as actor, action, resource and relevant context. Prefer default denial and enforcement at the effect boundary. Role checks alone may not establish access to a particular record; use ownership, tenant and resource relationships where required. Apply equivalent policy to list, bulk, export and indirect access paths, including background jobs. Do not accept the tenant from an untrusted request as authority. Centralize common policy while keeping resource-specific checks close to the owner. Consider revoked privileges during long-running operations and cache invalidation.

## Check the decision

Test two permitted actors with distinct resources, cross-tenant reads and writes, unauthenticated access, bulk queries and alternate entry points. Confirm denied operations produce no protected effect.

## References and further reading

[auth](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html). Adapt examples and mechanisms to the actual stack.
