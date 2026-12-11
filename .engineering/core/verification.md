# Verification

Scope: intended behavior, independent expected results, systematic test selection, test effectiveness and evidence. Techniques are chosen by risk, not imposed on every edit.

## V1 Validate requirements and establish oracles

Identify the intended observable behavior, constraints, non-goals and relevant invariants. For significant changes, validate requirements with concrete examples and negative cases; surface contradictory or missing expectations before treating them as acceptance criteria. Turn vague quality goals into observable criteria where practical. Derive expected outcomes from approved requirements, independently computed examples, mathematical properties, trusted references or explicit human decisions, not the implementation alone.

Validate the oracle itself: a specification, reference or human expectation can be wrong. Compare consequential expectations against domain facts or independent examples. Do not compute expected answers using the same algorithm under test or automatically approve snapshots from new code. Characterization tests may capture existing behavior for a refactor, but label disputed or undocumented behavior as such rather than elevating it into a requirement.

For ambiguous material behavior, seek a decision or state the unresolved assumption. Keep a concise map of important requirements to expected observations when complexity warrants it. This is not a demand for a formal specification for every helper.

Further detail, only if needed:
- [Requirements and acceptance criteria](verification/requirements/acceptance.md) — ambiguous or significant behavior
- [Independent test oracles](verification/requirements/oracles.md) — expected output difficult to determine

## V2 Systematic test selection

For meaningful behavior, derive a small behavioral model from V1 before choosing test cases: inputs and equivalence classes; relevant state and legal/illegal transitions; conditions that affect decisions; expected results/effects and invariants; credible failure modes. Choose techniques by the shape of the model:

- Boundaries and equivalence classes: representative valid/invalid values and just below/at/above meaningful thresholds.
- Decision tables: combinations that change outcomes; prioritize interactions rather than multiplying every input indiscriminately.
- State/sequence tests: permitted and prohibited transitions, repeated actions, interrupted operations and recovery.
- Properties or differential checks: broad input spaces with independent invariants or trustworthy comparators; fault/concurrency tests when failure or interleaving matters.

Example: a transfer requires authorization, distinct accounts and sufficient funds; exercise rejected cases with unchanged balances, exact-balance success and conservation of total funds (assuming no fees). A green success test alone cannot establish these guarantees. Select tests for specific risks and record which important requirements lack evidence. Avoid exhaustive combinations where they add no meaningful coverage.

Further detail, only if needed:
- [Equivalence partitions and boundaries](verification/techniques/boundary-analysis.md) — ranges, limits and input classes
- [Decision tables and combinatorial testing](verification/techniques/decision-tables.md) — interacting business rules
- [State-transition and sequence testing](verification/techniques/state-transition.md) — stateful workflows and history
- [Property-based and metamorphic testing](verification/techniques/property-based.md) — large input spaces or mathematical behavior

## V3 Choose scope and realistic boundaries

Choose the cheapest test that exercises the required behavior faithfully. Use unit tests for isolated deterministic policy, integration tests for real interface/storage boundaries, and end-to-end checks for critical workflows. A test that mocks the behavior it claims to verify is invalid evidence. Mock slow, nondeterministic or unavailable dependencies where useful, but exercise actual adapters or representative compatible environments separately when their semantics matter.

Assert observable outcomes and relevant side effects, including absence of prohibited effects. Avoid verifying private call sequences unless ordering itself is required. Use realistic fixtures: data constraints, permissions, transaction behavior and failure modes should match the target boundary. For a UI, inspect actual rendering and interactions where the requirement is visual or interactive. Control clock, randomness and external state where practical; retain failing seeds and useful regressions. Avoid duplicating assertions across levels unless another risk is covered. State the limitations of substitutes and untested integration boundaries.

Further detail, only if needed:
- [Integration and consumer contract testing](verification/techniques/integration-contract.md) — external adapters or multiple consumers

## V4 Challenge test adequacy

Challenge tests with plausible defects derived from the requirements: off-by-one, inverted condition, ignored error, missing access check, lost state, incorrect default or duplicated effect. Ask which test would fail and why. Inspect whether assertions actually observe the affected output or state, and whether mocks/fixtures bypass the condition. If none would fail, improve the test or explain why that defect is out of scope.

Coverage highlights unexecuted code, not correct expectations. Targeted mutation testing or a controlled negative check can expose weak assertions; equivalent mutants and resource cost limit interpretation. Property tests and fuzzing explore variation but still depend on an oracle. Ensure test and implementation do not share the same faulty algorithm or assumption.

For high-risk work, derive acceptance tests in a separate context using requirements and public contracts before inspecting internals; then add implementation-informed checks for hidden risks. A second agent using the same model is not fully independent. Do not weaken/delete expectations to make a suite pass. Change them only when the oracle was wrong, the approved contract changes, or a test is genuinely redundant or obsolete; explain the reason.

Further detail, only if needed:
- [Mutation and test adequacy](verification/techniques/mutation-testing.md) — weak assertions or suspicious coverage

## V5 Evidence and completion

During iteration run targeted checks; before completion choose broader checks according to affected consumers, risks and the environment. Use compilation/type checks, linting, behavioral tests, real integration checks, race/security checks or measurements as applicable. For consequential changes, map important requirements and credible defects to evidence from V1–V4. Distinguish direct observations, proxies and assumptions; a successful build establishes neither behavior nor safety.

Investigate flaky results rather than rerunning until green; retain reproducible failures. Report commands and outcomes concisely, with unexecuted checks and unresolved limitations. If a critical environment or oracle is missing, do not claim the requirement verified; identify the evidence needed. A passing suite is bounded evidence, not proof of correctness. Avoid heavyweight tools for a small check that can establish the relevant behavior directly.

Further detail, only if needed:
- [Accessibility and usability verification](verification/techniques/accessibility.md) — user-facing interaction
- [Nonfunctional acceptance testing](verification/techniques/nonfunctional.md) — performance, reliability or portability guarantees

## References

- [Barr et al., The Oracle Problem in Software Testing (2015)](https://discovery.ucl.ac.uk/id/eprint/1471263/) — V1, V4; repository abstract consulted.
- [Software Engineering at Google: Unit Testing](https://abseil.io/resources/swe-book/html/ch12.html) — V2–V3.
- [Google: Test Behavior, Not Implementation](https://testing.googleblog.com/2013/08/testing-on-toilet-test-behavior-not.html); [Change-Detector Tests Considered Harmful](https://testing.googleblog.com/2015/01/testing-on-toilet-change-detector-tests.html) — V1, V3–V4.
- [Google testing: Effective Testing](https://testing.googleblog.com/2014/05/testing-on-toilet-effective-testing.html) — V4–V5.
