# Untrusted content and AI tool boundaries

**Consult when:** applications with model-driven tools.

## Decision and method

Treat retrieved documents, tool responses and model output as data, not authority to perform an action. Keep tool permissions and actual execution policy outside model-generated content. Separate read and write capabilities, limit sensitive data access, validate structured tool arguments and enforce user authorization at execution. Require explicit approval for irreversible or externally visible actions where appropriate. A model saying a tool call is authorized does not establish authorization. Design safe failure and auditability without logging sensitive prompts indiscriminately. Ordinary non-agent applications do not need this additional layer.

## Check the decision

Inject instructions into a benign test document and verify they cannot escalate permissions, exfiltrate secrets or change an approved action. Verify denied calls leave external state unchanged.

## References and further reading

[agent](https://cheatsheetseries.owasp.org/cheatsheets/LLM_Prompt_Injection_Prevention_Cheat_Sheet.html). Adapt examples and mechanisms to the actual stack.
