# Implementation pattern selection

**Consult when:** choosing abstractions or object patterns.

## Decision and method

Begin with direct functions and data. Use strategy when behavior varies independently and callers can use the same contract; adapter when interfaces differ across a boundary; decorator for genuinely orthogonal behavior that preserves the wrapped contract; observer for independent reactions with defined lifetime and ordering. A factory earns its place when construction policy varies or is complex, not simply because constructors exist. A repository can hide persistence decisions but should not duplicate the database API. Patterns describe choices, not requirements. Do not introduce a family of classes to make code look extensible without a known variation.

## Check the decision

Compare the direct implementation and pattern version against a real second variant. Check fewer leaked decisions rather than counting classes or lines. Remove an abstraction if it introduces caller-specific modes.

## Further topic files

- [Strategy](patterns/strategy.md) — interchangeable algorithms.
- [Adapter](patterns/adapter.md) — mismatched external interfaces.
- [Decorator and middleware](patterns/decorator.md) — orthogonal operation behavior.
- [Observer and subscriptions](patterns/observer.md) — independent reactions to state changes.
- [Factories and builders](patterns/factory.md) — nontrivial construction policy.
- [Repository](patterns/repository.md) — separating domain access from persistence mechanics.

## References and further reading

[fowler](https://www.martinfowler.com/eaaCatalog/); [wrong](https://sandimetz.com/blog/2016/1/20/the-wrong-abstraction). Adapt examples and mechanisms to the actual stack.
