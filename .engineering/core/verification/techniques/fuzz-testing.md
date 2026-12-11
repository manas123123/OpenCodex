# Fuzz testing

**Consult when:** parsers or unexpected input combinations.

## Decision and method

Use an isolated deterministic entry point, seeded with valid and invalid examples, and an oracle for crashes, hangs, invariant violations or incorrect output. Coverage-guided tools can explore new paths; structured generators help when raw random bytes rarely reach meaningful logic. Bound time, memory and input size, and prevent access to real external resources. Fuzzing is not just random valid tests, and absence of crashes does not establish semantic correctness. Retain minimized failures as regression fixtures.

## Check the decision

Seed with a known failing input or deliberately introduced defect, ensure the tool reports it, and record runtime, corpus and limits. Reproduce and fix failures with focused tests.

## References and further reading

[Background and further reading](https://llvm.org/docs/LibFuzzer.html). Adapt examples to the actual stack.
