# Risk-based engineering review

**Consult when:** substantial change before integration.

## Decision and method

Review the requested outcome and independent evidence first. Trace architecture, ownership, contracts and protected effects, then inspect implementation complexity, error handling, resource lifecycle, tests and docs. Prioritize real defects and design risks above style preferences. Look for new dependencies, duplicated policy, misleading tests and superseded code left behind. An independently reviewed diff is valuable for high-impact changes; a second agent is not mandatory for every edit. Separate blockers from improvements and do not inflate findings with speculative concerns.

## Check the decision

For each blocker cite a violated requirement, reproducible failure or concrete risk. Confirm corrections address the cause, run relevant checks and report the limitations of review.

## References and further reading

[review](https://google.github.io/eng-practices/review/reviewer/looking-for.html); [ssdf](https://csrc.nist.gov/pubs/sp/800/218/final). Adapt examples and mechanisms to the actual stack.
