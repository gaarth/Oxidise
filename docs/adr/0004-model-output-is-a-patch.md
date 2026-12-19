ADR-004: Model output is a patch, not a decision

Status: accepted

Context: v2 may ask a model for a patch. v1 does not call a model. The binary has no model client.

Decision: A future model output is a schema-checked patch. The verifier accepts or rejects it. Confidence is not read from the model. v1 manifest field `model.policy` is `none`.

Alternatives considered: Letting a model choose a safe Rust type in v1. Shipping a provider client behind a disabled flag.

Consequences: `oxidise-llm` is not in the v1 workspace. A command that needs a model is absent.

Evidence: `docs/OXIDISE_PRD.md` section 9.2 and Appendix E. `docs/TECH_STACK.md` section 7.
