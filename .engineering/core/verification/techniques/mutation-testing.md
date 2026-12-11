# Mutation and test adequacy

**Consult when:** weak assertions or suspicious coverage.

## Decision and method

Select plausible defects from requirements: reversed authorization condition, omitted tenant filter, wrong rounding, boundary shifted by one, partial write or hardcoded example. Introduce each into a disposable candidate, execute the suite, and check whether the intended failure is detected. A compilation error is not evidence that a semantic test caught a defect. Equivalent changes may legitimately survive; distinguish them from missing checks. Coverage helps locate unexercised code, but high coverage cannot establish adequate assertions. Use targeted mutations before expensive broad mutation runs.

## Check the decision

Confirm the unmodified reference passes, the mutated candidate builds where applicable, and the relevant assertion fails. Restore original files and report surviving or inconclusive mutations.

## References and further reading

[unit](https://abseil.io/resources/swe-book/html/ch12.html); [oracle](https://discovery.ucl.ac.uk/id/eprint/1471263/). Adapt examples and mechanisms to the actual stack.
