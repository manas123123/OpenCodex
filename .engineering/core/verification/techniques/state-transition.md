# State-transition and sequence testing

**Consult when:** stateful workflows and history.

## Decision and method

Derive a transition model from intended behavior: state, event, guard, destination and effects. Cover initial and terminal states, legal transitions, illegal transitions, repeated events, cancellation and recovery. Test sequences rather than independent calls when history matters; verify invariants after each step. A small hand-authored reference model may generate longer sequences. Avoid copying the implementation's state machine into the oracle. If concurrent operations can interleave, model meaningful schedules or force specific races; sequential state coverage does not prove concurrency correctness.

## Check the decision

Check an invalid event preserves state and does not leak effects. Run a sequence containing failure then retry, and verify the model and observed state agree at each step.

## References and further reading

[istqb](https://astqb.org/4-2-black-box-test-techniques/); [property](https://hypothesis.readthedocs.io/en/latest/tutorial/introduction.html). Adapt examples and mechanisms to the actual stack.
