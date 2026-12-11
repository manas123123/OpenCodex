# Equivalence partitions and boundaries

**Consult when:** ranges, limits and input classes.

## Decision and method

Partition inputs by behavior, not just by data type: valid accepted classes, distinct rejection classes and special cases. Select representatives from every relevant class. For ordered boundaries exercise the limit and neighbors on each side where representable, including empty, zero, one, maximum and overflow where meaningful. For multiple constraints choose combinations that isolate each reason for failure before adding interactions. Example: test a page size of 0, 1, max, max+1 and a valid size with an invalid cursor. Do not assume passing one invalid value tests all invalid types.

## Check the decision

Map each case to the rule it challenges. Deliberately remove a boundary comparison or type check and verify a specific test fails for the intended reason.

## References and further reading

[istqb](https://astqb.org/4-2-black-box-test-techniques/). Adapt examples and mechanisms to the actual stack.
