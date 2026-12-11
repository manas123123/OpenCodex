---
name: verification-review
description: Review the adequacy of existing tests and verification evidence against independent requirements, invariants and plausible defects. Read-only; do not implement tests, run suites or modify code. Explicit invocation only.
---
# Verification adequacy review

Read the applicable AGENTS.md, PROJECT.md requirements and verification constraints. Consult the project knowledge index and applicable verification sections, then deeper techniques only as needed. Treat the specification, not the implementation or existing assertions, as the authority. State gaps instead of inventing requirements.

Use the requested feature, module or repository scope; otherwise inspect verification relevant to the current changes. Establish the independent behavior model (inputs, states, transitions, invariants, failure paths and relevant nonfunctional constraints) before inspecting implementation details where practical. Inspect tests, fixtures, mocks, assertions, execution configuration and existing evidence against that model. Trace representative tests to actual behavior; identify tests that cannot run, never exercise the target, assert too little, share the implementation's assumptions, or replace important boundaries with unrealistic doubles. Consider plausible defects and which checks would detect them; distinguish a hypothetical surviving defect from an actually observed one. Include missing negative, boundary, state, concurrency or integration checks only when relevant to the contract and risk. Do not infer adequacy from coverage or green test results alone.

Report scope, sources of expectations, and limitations; prioritize concrete gaps with path:line evidence, the requirement or invariant at risk, a plausible missed defect, and the smallest independent verification improvement. Distinguish missing evidence from a demonstrated defect. Summarize covered, insufficient and unassessed requirements. Do not edit tests, run suites, mutate files or claim unrun experiments succeeded. Recommend targeted execution or mutation checks as follow-up work when useful. For critical changes suggest a fresh review context without the implementation rationale.

This is a verification-evidence audit, not a general architecture or compliance review. Route those concerns to engineering-review; implementation of fixes is a separate authorized task.
