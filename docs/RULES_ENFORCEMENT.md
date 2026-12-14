# Rule enforcement plan

Plan only. This file does not add a hook, a workflow, or a config. Tools match `docs/IMPLEMENTATION_PLAN.md` section 12 and `docs/TECH_STACK.md` section 10. "First milestone" means M1.1. A GitHub ruleset checkbox that this session did not re-read in GitHub's own docs is marked `[UNVERIFIED]`.

| Rule | Tool | When |
|---|---|---|
| R-HR-08 | GitHub Actions: `cargo fmt --check`, `cargo clippy -- -D warnings` on 1.100.1, tests on 1.89 and 1.100.1 | First milestone |
| R-END-05 | `cargo xtask` pre-commit hook refuses `target/` and a `.env` file. A general secret scanner is not chosen. `[ASSUMPTION]` the entry point is xtask, not a third-party hook framework | First milestone |
| R-END-07 | Same fmt, clippy, and test jobs as R-HR-08. Branch protection marks them required. The ruleset UI label is `[UNVERIFIED]` | First milestone |
| R-SHR-02 | `cargo metadata --locked` on 1.100.1. A consistent hand-edit still needs the reviewer | First milestone |
| R-GIT-04 | GitHub ruleset: squash merge only. `[UNVERIFIED]` the current checkbox name | First milestone |
| R-GIT-11 | GitHub ruleset: one approving review, dismiss stale approvals, no self-approval. `[UNVERIFIED]` the current checkbox name. CODEOWNERS from master section 12.1 names the reviewer per path | First milestone |
| R-CODE-01 | `cargo fmt --check` | First milestone |
| R-CODE-02 | `cargo clippy -- -D warnings` on 1.100.1 | First milestone |
| R-CODE-09 | `cargo clippy -- -D warnings` covers unused code. No stock lint was verified here for "a trait with one caller" or "an empty crate". `[UNVERIFIED]` | First milestone for clippy; the rest stays review until a check exists |
| R-CODE-13 | `cargo doc -D warnings` | First milestone |
| R-TST-05 | CI fails a PR whose diff adds `#[ignore]` or deletes a `#[test]` without a linked issue. The workflow text is not written yet. `[UNVERIFIED]` | First milestone |
| R-DEP-02 | `cargo deny` 0.22.3 on the workspace | First milestone |
| R-DEP-07 | Second GitHub Actions job: checkout `e9ccd715` only, run `cargo deny` and `cargo about`. `cargo-about` version stays `[UNVERIFIED]` until M1.1 pins it | First milestone |
| R-DOC-01 | `cargo doc -D warnings` | First milestone |
| R-AGT-08 | Same xtask hook as R-END-05, plus CI `cargo deny` secrets are not a substitute. The hook does not see files that were never committed | First milestone |
| R-FOR-06 | `cargo metadata --locked`, same job as R-SHR-02 | First milestone |
| R-FOR-08 | GitHub ruleset blocks pushes to `main`. `[UNVERIFIED]` the current checkbox name | First milestone |
| R-FOR-09 | The xtask hook runs the fmt check. `--no-verify` skips that hook by git's own behaviour; the required CI jobs are the backstop | First milestone |
| R-CFL-02 | Required status checks. A workflow edit that deletes a job is a separate review under R-FOR-07 | First milestone |
| R-DOD-02 | The fmt, clippy, test, and review checks above. A changelog line is a PR template field in M1.1, not a linter. A CI check that the changelog changed is `[UNVERIFIED]` and is later | First milestone for fmt, clippy, tests, and review. Later for a changelog bot |

PR template fields to add in M1.1, not created here: what, why, how verified, risks, AI assistance. Labels to add beside the master's list: `rules-change`, `interface-change`. `[ASSUMPTION]` those two labels.

CODEOWNERS paths, when that file is created in M1.1, follow `docs/RULES.md` section 4. Do not give one glob two owners. `docs/**`, `.github/**`, and `.devcontainer/**` stay shared: both developers are listed, and the other reviews.
