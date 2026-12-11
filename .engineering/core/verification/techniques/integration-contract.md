# Integration and consumer contract testing

**Consult when:** external adapters or multiple consumers.

## Decision and method

Test a small core in isolation, but test adapters against the real mechanism or a sufficiently faithful controlled environment. A mock that returns exactly the assumed response cannot establish provider compatibility. For independently evolving consumers/providers, derive contract examples from actual consumer needs and verify them on the provider. Avoid encoding unused provider details. End-to-end tests should cover critical workflows, while lower-level tests exercise many business rules cheaply. Choose test scope by defect and boundary, not a mandatory fixed pyramid ratio.

## Check the decision

Break a serialization field, authentication requirement or provider error mapping and confirm a realistic boundary test fails. Verify mocks do not assert implementation call order unless that order is part of the contract.

## Further topic files

- [Concurrency verification](concurrency-testing.md) — race conditions and ordering assumptions.

## References and further reading

[contract](https://martinfowler.com/articles/microservice-testing/testing-contract-introduction.html); [unit](https://abseil.io/resources/swe-book/html/ch12.html). Adapt examples and mechanisms to the actual stack.
