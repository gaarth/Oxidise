ADR-009: Confidence is not a model score

Status: accepted

Context: A number on a migration decision has to come from evidence the project computed. v1 has no calibrator and no model.

Decision: The ladder records rule ids and versions. It does not attach a confidence percentage. Reports that need bands belong with the Decision Record schema, which is not in this workspace.

Alternatives considered: A fixed confidence on every L1 lift. Reading a score from a model response.

Consequences: `oxidise bench` prints `not measured` for rates that have not been run. It does not print a success percentage.

Evidence: `docs/OXIDISE_PRD.md` section 9.2 and FR-CNF-003.
