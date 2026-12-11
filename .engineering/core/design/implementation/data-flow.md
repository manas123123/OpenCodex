# Pure decisions and effect boundaries

**Consult when:** complex logic mixed with I/O.

## Decision and method

Locate policy decisions embedded in parsing, presentation, database access or time-dependent code. Separate a deterministic decision from effect execution if it becomes easier to understand and independently verify. Pass meaningful inputs rather than global state; make time, randomness and external outcomes explicit where they influence behavior. Avoid a massive context object that turns every function into an implicit dependency. A simple single effect need not be wrapped in an elaborate architecture. Use immutable values or explicit ownership when accidental mutation creates aliasing risk.

## Check the decision

Run the same decision with controlled inputs twice and compare results; check that rejection does not trigger an effect. Verify the effect adapter separately with realistic integration checks.

## References and further reading

[review](https://google.github.io/eng-practices/review/reviewer/looking-for.html); [unit](https://abseil.io/resources/swe-book/html/ch12.html). Adapt examples and mechanisms to the actual stack.
