# Domain and capability modeling

**Consult when:** ambiguous domain ownership.

## Decision and method

Build a glossary from actual use cases and distinguish concepts that share a name but have different semantics. Identify entities by identity and lifecycle, values by meaning and equality, and policies by decisions. Choose the boundary that can maintain its invariants locally; a large object graph is not necessarily one consistency boundary. For example, billing address history and a shipping destination may have different lifetimes. Keep the model proportional: records and functions often suffice for simple data handling. Avoid generic entity frameworks or repositories when they hide important domain distinctions.

## Check the decision

Walk through create, update, cancel and cross-capability use cases. Check that each invariant has one owner and that ambiguous concepts are not silently conflated.

## References and further reading

[fowler](https://www.martinfowler.com/eaaCatalog/); [swebok](https://www.computer.org/education/bodies-of-knowledge/software-engineering/topics). Adapt examples and mechanisms to the actual stack.
