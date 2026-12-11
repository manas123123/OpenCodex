# Deadlines, retries and backoff

**Consult when:** unreliable remote operations.

## Decision and method

Give a logical operation a total deadline and allocate remaining time to dependencies. Distinguish connect, response and overall time limits according to the runtime. Retry only transient failures when the operation can safely be retried; a timeout does not establish that the original effect failed. Bound attempts and use backoff with jitter where many clients may synchronize. Avoid independently retrying at every layer because attempts multiply. Propagate cancellation and define what happens when retry budget expires. For side effects consult [Idempotency](../contracts/api/idempotency.md).

## Check the decision

Inject transient and persistent failure, lost responses and slow dependencies. Verify total deadline, maximum attempts, no duplicate effects and predictable terminal state.

## References and further reading

[retry](https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/); [idem](https://aws.amazon.com/builders-library/making-retries-safe-with-idempotent-APIs/). Adapt examples and mechanisms to the actual stack.
