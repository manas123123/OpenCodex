# Pipes and filters

**Consult when:** composable sequential data transforms.

## Decision and method

Define stages by input/output contract and independent transformation. Prefer in-process iteration for simple transformations; use streams or queues when data is large or stages truly need independent execution. Specify error propagation, ordering, buffering and cancellation. Separate validation that rejects a record from optional enrichment that can fail gracefully. Avoid excessive serialization or buffering between tiny stages. Parallelize only where stage independence and ordering requirements permit it. This is about data flow, not necessarily a distributed system.

## Check the decision

Test each stage independently and run an end-to-end fixture. Exercise slow consumers, malformed records and cancellation; ensure memory remains bounded.

## References and further reading

[Background and further reading](https://learn.microsoft.com/en-us/azure/architecture/patterns/pipes-and-filters). Adapt examples to the actual stack.
