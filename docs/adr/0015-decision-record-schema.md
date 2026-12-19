ADR-015: Decision Record schema 1.0.0

Status: accepted

Context: Ladder, verification, and the report need one record shape. Gaarth's ladder currently records rule ids and does not attach a confidence percentage (ADR-009). v1 has no calibrator.

Decision: Publish `docs/schemas/decision-record-1.0.0.json`. A record carries id, kind, module, C and Rust locations, chosen option, alternatives, evidence, verifier build status, evidence tier, confidence, band, action, and the id it supersedes. Confidence is capped by tier: PROVEN 1.0, VERIFIED 0.95, HEURISTIC 0.80, NEEDS_HUMAN 0.40. Default bands are HIGH at or above 0.85, MEDIUM at or above 0.60, otherwise LOW. Both the caps and the band edges are configurable per project. A later record with the same id is a new row that names the previous id in `supersedes`. The report lists LOW items first and always includes a not-verified section. v1 text does not say "verified" as a product claim.

Alternatives considered: Reusing the illustrative PRD JSON with model provenance fields in v1. Leaving the schema unpublished until the calibrator exists.

Consequences: `oxidise-report` reads this schema. The CLI report command stays in Gaarth's zone until issue 6. A confidence above the tier cap is rejected.

Evidence: `docs/OXIDISE_PRD.md` FR-CNF-001, FR-CNF-002, FR-CNF-006, FR-CNF-007, FR-CNF-010, FR-RPT-001, FR-RPT-002, FR-RPT-009. `docs/V1_V2_IMPLEMENTATION_PLAN.md` section 3, v1 week 18.
