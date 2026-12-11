# Accessibility and usability verification

**Consult when:** user-facing interaction.

## Decision and method

Identify applicable accessibility standards and platform conventions. Check user journeys with keyboard-only navigation, visible focus, assistive technology labels, reasonable reading order, contrast and scaling; include error and loading states. Automated scans catch some issues but cannot prove usable interaction. Use native controls when they meet requirements; custom controls must provide equivalent interaction and semantics. Test representative users and devices proportional to risk. For desktop software use its platform accessibility APIs and guidance rather than assuming web-specific tests are enough.

## Check the decision

Complete a representative workflow without a mouse, inspect assistive technology announcements and verify zoom or text scaling does not hide essential controls. Record which standards and platforms were actually evaluated.

## References and further reading

[a11y](https://www.w3.org/WAI/test-evaluate/). Adapt examples and mechanisms to the actual stack.
