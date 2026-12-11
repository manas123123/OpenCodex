# State machines and transitions

**Consult when:** history-dependent behavior.

## Decision and method

List states, accepted events, guards, effects and destination states. Make terminal states and invalid events explicit. If two booleans imply three legal combinations, represent the three states directly instead of permitting impossible combinations. Separate transition calculation from external effects when failure ordering matters; persist the correct transition only with its required atomic guarantees. Use a transition table or small match statement before adopting a framework. For independent state dimensions use separate models rather than multiplying the whole state space.

## Check the decision

Exercise each legal transition, forbidden transition, repeated event and restart from persisted state. Check invariants after every transition, including failed operations.

## References and further reading

[istqb](https://astqb.org/4-2-black-box-test-techniques/); [swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics). Adapt examples and mechanisms to the actual stack.
