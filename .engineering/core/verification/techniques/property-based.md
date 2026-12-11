# Property-based and metamorphic testing

**Consult when:** large input spaces or mathematical behavior.

## Decision and method

Write properties that follow from requirements: round trips, conservation, bounds, monotonicity or invariance under permitted transformations. Generate valid and invalid data intentionally; avoid generators that mostly discard examples or only produce easy cases. A round trip alone can hide matching encoder/decoder bugs; pair with known examples and independent format constraints. For a function without a cheap oracle, compare results across a transformation whose relation is known, such as permuting unordered inputs. Save failing seeds and minimize counterexamples. Use deterministic examples for crucial rules even when generators exist.

## Check the decision

Demonstrate a counterexample to a plausible incorrect implementation and ensure the property is non-vacuous. Inspect generated distributions and edge cases rather than only run count.

## Further topic files

- [Fuzz testing](fuzz-testing.md) — parsers or unexpected input combinations.

## References and further reading

[property](https://hypothesis.readthedocs.io/en/latest/tutorial/introduction.html); [oracle](https://discovery.ucl.ac.uk/id/eprint/1471263/). Adapt examples and mechanisms to the actual stack.
