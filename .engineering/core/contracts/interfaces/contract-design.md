# Interface contracts

**Consult when:** new public operation or boundary.

## Decision and method

Describe an operation in terms of preconditions, result, postconditions, side effects, ownership, failure and relevant ordering. Distinguish an unsupported operation from malformed input or temporary unavailability. Make promises that callers need, not incidental details of today's implementation. A narrow operation such as reserve(quantity) is more useful than a public setter when the action must preserve stock rules. Specify whether values are copied or borrowed, whether output can be retained, and what happens on cancellation. A private function need not have a formal specification when its contract is clear and local.

## Check the decision

Write caller examples for success, rejection and a failure. Test a second consumer or implementation if substitutability matters; verify no undocumented assumptions about internal representation.

## References and further reading

[api](https://docs.cloud.google.com/apis/design/); [swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics). Adapt examples and mechanisms to the actual stack.
