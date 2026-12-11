# Incremental integration and minimal working slices

**Consult when:** starting a new application or a substantial capability, establishing a pipeline, or deciding how to stage development across modules.

## Decision and method

Identify one useful observable outcome, the essential components and contracts it crosses, and the state/effects each owns. Establish the smallest coherent structure and implement a thin end-to-end slice, including real integration boundaries and the minimum necessary validation and failure handling. Prefer working production paths over disconnected demos; use explicit, bounded substitutes only for unavailable dependencies and record what remains unverified. Do not build full feature sets, empty layers, generic extension mechanisms or comprehensive future schemas before a concrete need exists. Use a concrete first milestone, such as one request traversing validation, domain logic and storage, with minimal real behavior at each boundary. Confirm contracts agree before adding endpoints or more policies. Prefer an existing valid owner or focused implementation to new wrappers. A small increment must still satisfy its own correctness, security and acceptance requirements.

For each increment, trace the flow, establish independent acceptance criteria, implement, integrate and verify. Expand by adding behavior to its appropriate owner, decomposing complex modules into private cohesive submodules when useful. Revisit interfaces when experience reveals a poor boundary; avoid both rigid early design and uncontrolled patching. In an existing system, start from the verified current path rather than rebuilding the architecture unnecessarily. Some high-risk constraints require prior design or technical experiments; minimal scope never excuses correctness, security or required compatibility.

## Check the decision

Demonstrate one representative success path and relevant rejection/failure behavior through the real composition. Confirm that module contracts agree, each state change has an owner, and the next increment can be located without unrelated changes. Record any substituted integration or unverified constraint. Repeat relevant checks before expanding scope.

## References and further reading

Owner-directed development preference; related existing foundations: [Fowler, evolutionary design](https://martinfowler.com/articles/designDead.html), [Google, small changes](https://google.github.io/eng-practices/review/developer/small-cls.html). Adapt to actual requirements; this is not a prescribed architecture or release cadence.
