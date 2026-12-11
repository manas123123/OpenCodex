# Input validation and safe interpretation

**Consult when:** untrusted inputs, queries, commands or files.

## Decision and method

Treat data from clients, files and integrations as untrusted. Bound size and complexity before expensive processing; parse using the expected format, then validate meaning, ownership and invariants. Do not use validation alone to prevent injection. Use parameterized queries, structured process arguments, contextual output encoding and safe parsers appropriate to the sink. For files, constrain paths and access using robust platform mechanisms; string-prefix checks can miss traversal or links. Avoid dangerous dynamic evaluation and protect against unexpected nested inputs. If accepting intentionally rich content, use a maintained context-appropriate sanitizer.

## Check the decision

Exercise malformed, oversized and semantically invalid input, alternate encodings and unsafe output contexts. Confirm no execution or protected write occurs when rejected.

## References and further reading

[input](https://cheatsheetseries.owasp.org/cheatsheets/Input_Validation_Cheat_Sheet.html); [owasp](https://cheatsheetseries.owasp.org/). Adapt examples and mechanisms to the actual stack.
