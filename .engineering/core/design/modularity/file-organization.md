# Feature and layer file organization

**Consult when:** repository tree redesign.

## Decision and method

Choose the primary organizing axis by common changes: capability-oriented organization often helps end-to-end features; technical layers help when a single mechanism evolves across capabilities. Combine them where useful: capability folders may contain transport and policy files, shared infrastructure may sit outside. Follow the compiler/package rules and existing language conventions. Keep public entry points easy to locate and group contained private implementation under its responsibility owner wherever language rules permit. A reader should be able to zoom from the application to a module and its immediate children, then deeper as needed; sibling branches need not be equally deep. Avoid folders for a single trivial file unless they serve a real namespace, and name shared code by purpose. Do not mechanically mirror every route, class, data type or test into a separate directory.

## Check the decision

Pick three realistic work items and identify the expected files without opening unrelated code. Check imports, discoverability and whether names agree with the API and domain vocabulary.

## References and further reading

[parnas](https://doi.org/10.1145/361598.361623); [review](https://google.github.io/eng-practices/review/reviewer/looking-for.html). Adapt examples and mechanisms to the actual stack.
