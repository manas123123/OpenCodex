# Independent test oracles

**Consult when:** expected output difficult to determine.

## Decision and method

An oracle is the basis for deciding whether an observation is correct. Prefer explicit requirements, hand-computed small examples, independent reference models, verified fixtures or trusted external specifications. A second implementation is useful only when its assumptions and failure modes differ. Avoid generating expected values by invoking the same function under test or updating snapshots because the output changed. When exact expected output is impractical, use properties, relations or bounded tolerances and state what they do not prove. Separate observed legacy behavior from intended behavior.

## Check the decision

Change a plausible defect in a disposable copy and verify the oracle rejects it. Trace the expected outcome to its source without reading the candidate's implementation.

## References and further reading

[oracle](https://discovery.ucl.ac.uk/id/eprint/1471263/); [unit](https://abseil.io/resources/swe-book/html/ch12.html). Adapt examples and mechanisms to the actual stack.
