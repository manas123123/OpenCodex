# Error taxonomy and recovery

**Consult when:** failures across boundaries.

## Decision and method

Separate invalid requests, failed preconditions, forbidden actions, absent resources, conflicts, transient dependency failures and unexpected defects when consumers need different actions. Define a stable machine-readable category, safe human explanation and diagnostic correlation when useful. Do not use success responses for failed effects or expose internal exceptions as contracts. An empty collection and a missing collection owner may have different meaning. Propagate contextual causes internally; translate at the boundary. A retryable code requires an actual safe retry policy; security-sensitive differences may need intentionally indistinguishable responses.

## Check the decision

Construct an error matrix mapping cause to public category, resulting state and caller action. Exercise ambiguous outcomes, unexpected failures and sensitive information leakage.

## References and further reading

[api](https://docs.cloud.google.com/apis/design/); [http](https://www.rfc-editor.org/rfc/rfc9110.html). Adapt examples and mechanisms to the actual stack.
