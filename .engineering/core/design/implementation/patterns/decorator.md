# Decorator and middleware

**Consult when:** orthogonal operation behavior.

## Decision and method

Wrap an operation with a behavior such as timing, access enforcement or tracing only when the wrapper preserves the intended contract and owns a coherent concern. Ordering matters: authorization must occur before protected effects, and retry wrappers must not duplicate unsafe operations. Use ordinary function composition where possible. Document short-circuiting, cancellation and error propagation; avoid multiple hidden chains whose order is determined accidentally by registration. An observer is different because it reacts to a notification rather than wrapping execution.

## Check the decision

Test the wrapped and unwrapped contract and the actual composition order. Inject rejection and failure to verify that later effects do not execute incorrectly.

## References and further reading

[Background and further reading](https://refactoring.guru/design-patterns/catalog). Adapt examples to the actual stack.
