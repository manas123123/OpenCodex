# Concurrency verification

**Consult when:** race conditions and ordering assumptions.

## Decision and method

Specify the race or ordering defect to expose. Use barriers or controlled synchronization in a disposable test to force competing operations at a relevant point instead of relying on arbitrary sleeps. Repeat schedules and use race detectors or systematic schedulers where supported; neither guarantees semantic atomicity. Check state and effects after cancellation, concurrent retries and shutdown. For data stores use real transactions with independently controlled connections when isolation matters. Prefer tests that reproduce a specific failure rather than merely starting many threads.

## Check the decision

Force a known unsafe check-then-write or lost-update variant and verify the test rejects it. Record schedule, seed and toolchain; preserve a reproducible failing sequence.

## References and further reading

[Background and further reading](https://jepsen.io/consistency/models). Adapt examples to the actual stack.
