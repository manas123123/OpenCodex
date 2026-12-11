# Idempotency and ambiguous outcomes

**Consult when:** retries of side-effecting operations.

## Decision and method

Distinguish repeated delivery from repeated intent. When a caller may lose the response after an effect commits, provide a way to retry the same logical operation without duplicating that effect. A key should be scoped to the authorized caller and operation; define expiration and behavior when the same key is reused with different arguments. Persist the key and authoritative result atomically with the effect where feasible, or use a recoverable workflow. Handle concurrent requests with the same key. Do not claim exactly-once external effects from deduplication in only one process.

## Check the decision

Simulate a lost response, replay with identical and conflicting input, and race duplicate requests. Check durable state, returned outcome and restart behavior.

## References and further reading

[idem](https://aws.amazon.com/builders-library/making-retries-safe-with-idempotent-APIs/); [http](https://www.rfc-editor.org/rfc/rfc9110.html). Adapt examples and mechanisms to the actual stack.
