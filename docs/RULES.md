# Oxidise rules

These rules apply to every task, milestone, and version, and to both developers and both agents. The master plan is `docs/IMPLEMENTATION_PLAN.md`. The v1+v2 schedule is `docs/V1_V2_IMPLEMENTATION_PLAN.md`. The stack is `docs/TECH_STACK.md`. Requirements are `docs/OXIDISE_PRD.md`.

A rule is one sentence a reviewer can answer yes or no. Hard rules use MUST or MUST NOT. Tags: `[CI]` automated check, `[HOOK]` local hook, `[REVIEW]` the other developer, `[AGENT]` the agent stops itself.

## 1. The 10 hard rules

R-HR-01. You MUST edit only paths in your ownership zone (section 4) unless the assigned issue names the path. [AGENT]
R-HR-02. You MUST NOT edit the other owner's zone; open an issue or a draft PR for that owner instead, and put any cross-zone edit in its own PR. [AGENT]
R-HR-03. You MUST land a cross-zone interface change (`L0Engine`, IR schema, CLI flags, report, certificate, or Decision Record schema) as its own PR with an ADR, merged before any dependent PR. [REVIEW]
R-HR-04. You MUST rebase onto `main` at the start of the session and before opening a PR; you MUST NOT merge `main` into a feature branch, force-push `main`, or force-push any branch except your own with `--force-with-lease`. [AGENT]
R-HR-05. You MUST keep each PR to one concern and at most 400 production lines, get the other developer to review it, and you MUST NOT self-merge or commit to `main`. [REVIEW]
R-HR-06. You MUST NOT vendor, fork, or edit C2Rust; the pin is commit `e9ccd715`, invoked only as a subprocess behind `L0Engine`. [REVIEW]
R-HR-07. You MUST NOT hand-edit `Cargo.lock` or generated files, and you MUST NOT reformat or refactor code the task did not name. [REVIEW]
R-HR-08. You MUST leave `rustfmt` and `clippy -D warnings` clean, and you MUST NOT disable a lint, hook, CI check, or test, or weaken a failing test, to go green. [CI]
R-HR-09. You MUST NOT commit secrets or present a fake implementation as done; a stub MUST return an error that names an issue and MUST NOT return success. [REVIEW]
R-HR-10. If an instruction conflicts with a hard rule, you MUST name the rule and wait for confirmation; you MUST NOT edit `docs/RULES.md`, `AGENTS.md`, or `.cursor/rules/` unless the task is a rules-change. [AGENT]

## 2. Start-of-session checklist

R-SES-01. You MUST read this file in full before the first edit of the session. [AGENT]
R-SES-02. You MUST run `git fetch` and rebase the feature branch onto `main`, and you MUST stop if the rebase conflicts. [AGENT]
R-SES-03. You MUST name the developer, the milestone id, and the issue number before editing. [AGENT]
R-SES-04. You MUST list the paths you expect to touch and reject any path outside the zone or the issue. [AGENT]
R-SES-05. You MUST read the surrounding module and match its types, errors, and module layout before adding code. [AGENT]
R-SES-06. You MUST confirm the crate, function, flag, and version you will call exist in this repo or in the pinned docs. [AGENT]
R-SES-07. You MUST NOT start a second concern because the first file looks easy to tidy. [AGENT]
R-SES-08. You MUST NOT create `oxidise-llm` or `oxidise-review` during v1, or `oxidise-plugin` during v1 or v2. [AGENT]

## 3. End-of-session checklist

R-END-01. You MUST run `cargo fmt`, `cargo clippy -- -D warnings`, and the tests that cover the change, and you MUST paste failures into the issue instead of hiding them. [AGENT]
R-END-02. You MUST rebase onto `main` again before opening or updating the PR. [AGENT]
R-END-03. You MUST fill the PR body: what, why, how verified, and risks. [REVIEW]
R-END-04. You MUST state what you could not run (no Docker, no network, no second platform). [REVIEW]
R-END-05. You MUST leave the branch with no secrets, no build output, and no untracked scratch notes. [HOOK]
R-END-06. You MUST link the issue and request the other developer as reviewer. [REVIEW]
R-END-07. You MUST NOT open the PR if clippy, fmt, or the relevant tests fail. [CI]
R-END-08. You MUST write the handoff in the issue or the PR, not in a new committed file. [AGENT]

## 4. Ownership zones and conflict avoidance

Zone owner is the workstream primary from master section 6.2. The secondary reviews. Crates match `docs/TECH_STACK.md` section 3.4. A path not in this table and not in section 5 is unowned: do not create it without an issue.

| Workstream | Path glob | Owner | Secondary |
|---|---|---|---|
| Frontend and IR | `crates/oxidise-frontend/**` | Gaarth | Siddhant |
| Frontend and IR | `crates/oxidise-ir/**` | Gaarth | Siddhant |
| Frontend and IR | `crates/oxidise-store/**` | Gaarth | Siddhant |
| Frontend and IR | `cpp/oxidise-clang-shim/**` | Gaarth | Siddhant |
| Analysis | `crates/oxidise-analysis/**` | Siddhant | Gaarth |
| Transpiler ladder (L1, L2) | `crates/oxidise-ladder/**` | Gaarth | Siddhant |
| L0 adapter | `crates/oxidise-l0/**` | Gaarth | Siddhant |
| Source mapping | `crates/oxidise-l0/src/mapping/**` | Gaarth | Siddhant |
| Own L0 backend | `crates/oxidise-l0/src/backends/own/**` | Gaarth | Siddhant |
| Verification | `crates/oxidise-verify/**` | Siddhant | Gaarth |
| LLM layer | `crates/oxidise-llm/**` | Siddhant | Gaarth |
| Interop and CLI | `crates/oxidise/**` | Gaarth | Siddhant |
| Interop and CLI | `crates/oxidise-ingest/**` | Gaarth | Siddhant |
| Interop and CLI | `crates/oxidise-plan/**` | Gaarth | Siddhant |
| Reports and certificates | `crates/oxidise-report/**` | Siddhant | Gaarth |
| Review TUI | `crates/oxidise-review/**` | Gaarth | Siddhant |
| Web review | `crates/oxidise-web/**` | Siddhant | Gaarth |
| C++ S1–S2 | `cpp/oxidise-clang-shim/**` | Gaarth | Siddhant |
| C++ S3 and S4 detector | `crates/oxidise-analysis/src/cxx/**` | Siddhant | Gaarth |
| Infra and docs | `crates/xtask/**` | Gaarth | Siddhant |

R-OWN-01. You MUST treat two globs with the same owner as one zone, and you MUST NOT treat a shared file in section 5 as owned. [AGENT]
R-OWN-02. You MUST NOT create `crates/oxidise-l0/src/backends/own/**` or `crates/oxidise-web/**` before the master schedule says so (M3.0 and SP-08). [REVIEW]
R-OWN-03. You MUST put source-mapping code only under `crates/oxidise-l0/src/mapping/**`. [REVIEW]
R-OWN-04. You MUST put the S4 detector only under `crates/oxidise-analysis/src/cxx/**`, not in the C++ shim. [REVIEW]
R-OWN-05. You MUST leave `docs/**`, `.github/**`, and `.devcontainer/**` to section 5. [AGENT]
R-OWN-06. The secondary MUST review every PR in the primary's zone and MUST NOT push commits onto that branch. [REVIEW]

`crates/oxidise-plan/**` is Gaarth's by R-OWN-01 because the master has no separate plan workstream. `[ASSUMPTION]`
`crates/oxidise-l0/src/mapping/**` and `crates/oxidise-l0/src/backends/own/**` are not named in the layout. `[ASSUMPTION]`
`crates/oxidise-analysis/src/cxx/**` is not named in the layout. `[ASSUMPTION]`
`crates/oxidise-web/**` is not a crate in the stack; the stack defers the web UI to SP-08. `[ASSUMPTION]`
`crates/xtask/**` matches the layout tree; the binary name in the stack is `oxidise-xtask`. `[ASSUMPTION]`
Infra primary flips to Siddhant in v3 (master section 6.2). These rules keep `crates/xtask/**` with Gaarth; Siddhant edits it only when an issue names the path. `[ASSUMPTION]`

## 5. Shared and high-conflict files

R-SHR-01. You MUST change `Cargo.toml` only in a one-line dependency or member PR, and you MUST merge it before the PR that uses the new crate. [REVIEW]
R-SHR-02. You MUST NOT hand-edit `Cargo.lock`; you MUST regenerate it with the Cargo command that changed the manifest and commit only that result. [CI]
R-SHR-03. You MUST change `rust-toolchain.toml`, `rustfmt.toml`, or `clippy.toml` only in a dedicated pin PR with an ADR. [REVIEW]
R-SHR-04. You MUST change `.github/workflows/**` only in a CI PR that does not include product code, and Gaarth opens it in v1 and v2 unless the issue names Siddhant. [REVIEW]
R-SHR-05. You MUST change `.devcontainer/**` only in a toolchain PR owned by the SP-01 or pin issue. [REVIEW]
R-SHR-06. You MUST change `docs/schemas/**`, the IR schema, and public traits only under R-HR-03. [REVIEW]
R-SHR-07. You MUST add a `CHANGELOG.md` entry only under `## [Unreleased]`, one line per PR, in that same PR. [REVIEW]
R-SHR-08. You MUST NOT edit generated files, `target/`, or `benchmarks/baselines/` output by hand. [REVIEW]
R-SHR-09. You MUST edit `docs/**` in a docs PR or in the same PR as the code it describes, and the other developer MUST review it. [REVIEW]
R-SHR-10. You MUST edit `tests/fixtures/**` and `tests/gold/**` only in the PR for the crate under test, and you MUST NOT replace the other owner's gold files. [REVIEW]
R-SHR-11. You MUST edit `NOTICE` and `third_party/licenses/**` only when the dependency or the C2Rust pin changes, in that same PR. [REVIEW]
R-SHR-12. You MUST resolve a shared-file conflict by rebasing and reapplying your hunk, and you MUST NOT take "ours" or "theirs" for the whole file. [AGENT]

## 6. Git and PR workflow

Trunk-based, from master section 12.2. The 400-line cap is that section's limit, excluding fixtures and gold data.

R-GIT-01. You MUST name the branch `{gaarth|siddhant}/{milestone}-{slug}` (example `gaarth/m15-source-map`). [REVIEW]
R-GIT-02. You MUST keep the branch shorter than five working days, or the PR body MUST say why it is still open. [REVIEW]
R-GIT-03. You MUST use a Conventional Commits squash title: `feat`, `fix`, `docs`, `test`, `chore`, or `refactor`. [REVIEW]
R-GIT-04. You MUST squash-merge into `main`. [CI]
R-GIT-05. You MUST rebase onto `main` at session start and before the PR, and you MUST NOT merge `main` into the feature branch. [AGENT]
R-GIT-06. You MUST NOT force-push `main`, and you MUST force-push a feature branch only with `--force-with-lease` on a branch you own. [AGENT]
R-GIT-07. You MUST split a PR that mixes two concerns or exceeds 400 production lines, or the body MUST say why it cannot be split. [REVIEW]
R-GIT-08. You MUST open a draft PR when the interface exists and before the branch is half done. [AGENT]
R-GIT-09. You MUST link an issue whose title starts with the milestone id. [REVIEW]
R-GIT-10. You MUST include PR fields what, why, how verified, and risks. [REVIEW]
R-GIT-11. The other developer MUST approve before merge, and you MUST NOT approve your own PR. [CI]

`{gaarth|siddhant}/{milestone}-{slug}` is not in the master. `[ASSUMPTION]`
Issue titles starting with the milestone id are not in the master. `[ASSUMPTION]`

## 7. Task claiming and coordination

R-TSK-01. You MUST claim work by assigning a GitHub issue to one person, and you MUST NOT keep a committed status file. [AGENT]
R-TSK-02. You MUST stop and comment on both issues when two open issues name the same path. [AGENT]
R-TSK-03. You MUST put handoff notes in the issue or the PR. [AGENT]
R-TSK-04. You MUST ask the other developer in the issue, and you MUST NOT encode the question as a code comment. [AGENT]
R-TSK-05. You MUST NOT take a milestone the week table gives the other person. [AGENT]
R-TSK-06. A weekly sync decision MUST become an ADR or a milestone note, not a scratch file under `docs/notes/`, unless the master section 6.1 case applies (a decision was made and the note is that decision). [REVIEW]

## 8. Code quality standards for Rust

Versions and policy: master section 12.4 and `docs/TECH_STACK.md`. Libraries use `thiserror` 2.0.21. The `oxidise` binary and xtask may use `anyhow` 1.0.105. Libraries MUST NOT return `anyhow::Error`.

R-CODE-01. You MUST leave the change `rustfmt`-clean. [CI]
R-CODE-02. You MUST leave `cargo clippy -- -D warnings` clean on 1.100.1. [CI]
R-CODE-03. You MUST follow the Rust API Guidelines for public items. [REVIEW]
R-CODE-04. You MUST use `thiserror` in library crates and `anyhow` only in the binary and xtask. [REVIEW]
R-CODE-05. You MUST NOT use `unwrap`, `expect`, or `panic` outside tests unless the same statement carries a one-line invariant. [REVIEW]
R-CODE-06. You MUST isolate `unsafe` in its own block with a `SAFETY` comment and a test that exercises that block. [REVIEW]
R-CODE-07. You MUST split a function that needs two tests to explain it. [REVIEW]
R-CODE-08. You MUST name items for the domain, and you MUST NOT add a new abbreviation. [REVIEW]
R-CODE-09. You MUST NOT add dead code, a trait with one caller, or an empty crate for a later version. [CI]
R-CODE-10. You MUST NOT commit commented-out code. [REVIEW]
R-CODE-11. You MUST NOT add a speculative trait, builder, or generic that the task did not require. [REVIEW]
R-CODE-12. You MUST NOT add a `TODO` that lacks an issue URL. [REVIEW]
R-CODE-13. You MUST document every public item so `cargo doc -D warnings` passes. [CI]
R-CODE-14. You MUST NOT add a catch-all `util` module. [REVIEW]
R-CODE-15. You MUST NOT copy a block; you MUST call the existing function. [REVIEW]
R-CODE-16. You MUST match the error type and module shape of the surrounding crate before introducing a new one. [REVIEW]
R-CODE-17. A stub MUST return an error that names the requirement id and the issue, and it MUST NOT return `Ok`. [REVIEW]

## 9. Looks human-written

R-HUM-01. You MUST NOT add a comment that restates the next line. [REVIEW]
R-HUM-02. You MUST NOT add a section-banner comment. [REVIEW]
R-HUM-03. You MUST NOT add emoji in source, commits, or PR text. [REVIEW]
R-HUM-04. You MUST NOT add a doc comment that only repeats the item name. [REVIEW]
R-HUM-05. You MUST NOT add a generic, builder, or newtype the call sites do not need. [REVIEW]
R-HUM-06. You MUST use the names already used in the crate for the same idea. [REVIEW]
R-HUM-07. You MUST leave a diff that contains only the task's lines. [REVIEW]
R-HUM-08. You MUST NOT reformat or rename an untouched file in a feature PR. [REVIEW]
R-HUM-09. You MUST write the commit subject and the PR body as plain sentences that name the behaviour. [REVIEW]
R-HUM-10. You MUST write issues, pull requests, reviews, and comments in the first person. You MUST NOT write "Owner: X. Reviewer: Y.", "X implements", or "Y reviews". Status is a sentence such as "Implemented, waiting for review." [REVIEW]
R-HUM-11. You MUST NOT open an issue or a pull request for bookkeeping that does not change the product, such as renaming a login or restating who owns a crate. [REVIEW]
R-HUM-12. You MUST NOT name a model, an agent, or a tool in an issue, a pull request, a review, or a comment. [REVIEW]

## 10. Testing rules

R-TST-01. You MUST assert an observable result, not that the function returned. [REVIEW]
R-TST-02. You MUST add a regression test in the same PR as a bug fix. [REVIEW]
R-TST-03. You MUST add a unit test for a new L1 rule, plus the precondition-failure and rollback tests master section 4 requires for M2.3. [REVIEW]
R-TST-04. You MUST add a property test for a codec and a golden file for a report, as master section 12.4 states. [REVIEW]
R-TST-05. You MUST NOT weaken, skip, delete, or `#[ignore]` a failing test to make CI pass. [CI]
R-TST-06. You MUST fix the cause or open an issue and leave the test failing in draft. [REVIEW]
R-TST-07. You MUST NOT mock `oxidise-verify` or the C2Rust subprocess in a test described as end-to-end. [REVIEW]
R-TST-08. You MUST put test inputs in `tests/fixtures/` or `tests/gold/`, and you MUST NOT inline a fixture longer than 40 lines. [REVIEW]

The 40-line inline cap is not in the master. `[ASSUMPTION]`

## 11. Dependencies and supply chain

R-DEP-01. You MUST justify a new crate in the PR: why, the alternative rejected, the licence, and who maintains it. [REVIEW]
R-DEP-02. You MUST make `cargo deny` 0.22.3 pass on the workspace. [CI]
R-DEP-03. You MUST pin the version the tech stack already names, and you MUST NOT bump it outside a pin PR. [REVIEW]
R-DEP-04. You MUST NOT add a crate to replace fewer than ten lines of local code. [REVIEW]
R-DEP-05. You MUST NOT vendor or edit C2Rust, and you MUST NOT add it as a path dependency. [REVIEW]
R-DEP-06. You MUST update `third_party/licenses/` and `NOTICE` in the PR that adds the dependency or moves the pin. [REVIEW]
R-DEP-07. You MUST keep the C2Rust licence job on commit `e9ccd715`, and you MUST NOT point it at `master`. [CI]

The ten-line cutoff is not in the master. `[ASSUMPTION]`

## 12. Documentation rules

R-DOC-01. You MUST update rustdoc in the same PR as the public item. [CI]
R-DOC-02. You MUST add or update an ADR in `docs/adr/` for an architecture or interface change, using the PRD Appendix C form. [REVIEW]
R-DOC-03. You MUST update the mdBook page in `docs/book/` in the same PR as a user-facing CLI change, once that book exists (M1.8). [REVIEW]
R-DOC-04. You MUST add one `CHANGELOG.md` line under `## [Unreleased]` for a user-visible change. [REVIEW]
R-DOC-05. You MUST NOT document a command, flag, or metric the code does not implement. [REVIEW]
R-DOC-06. You MUST point sub-plans at the master instead of copying a second point total. [REVIEW]

## 13. Rules for AI agents

R-AGT-01. You MUST read the callers and the neighbouring files before writing. [AGENT]
R-AGT-02. You MUST compile or open the doc for every crate, function, flag, and API you name, and you MUST NOT invent one. [AGENT]
R-AGT-03. You MUST run fmt, clippy, and the relevant tests before saying the task is done. [AGENT]
R-AGT-04. You MUST keep the diff inside the issue's paths. [AGENT]
R-AGT-05. You MUST stop and ask when the owner, the interface, or the acceptance check is ambiguous. [AGENT]
R-AGT-06. You MUST report an unrelated failure in the issue, and you MUST NOT "fix" it in this PR. [AGENT]
R-AGT-07. You MUST NOT disable a lint, a CI job, a hook, or a test. [AGENT]
R-AGT-08. You MUST NOT commit a secret, an API key, a large binary, or anything under `target/`. [HOOK]
R-AGT-09. You MUST NOT rewrite history on `main` or on the other developer's branch. [AGENT]
R-AGT-10. You MUST NOT ship a placeholder that looks like a finished function. [REVIEW]
R-AGT-11. You MUST name, in the PR, every check you did not run. [REVIEW]
R-AGT-12. The human who opens the PR MUST be able to explain every line, or the PR MUST NOT merge. [REVIEW]

## 14. Forbidden actions

R-FOR-01. You MUST NOT force-push `main`. [AGENT]
R-FOR-02. You MUST NOT edit the other owner's zone without an issue that names the path. [AGENT]
R-FOR-03. You MUST NOT mass-reformat. [REVIEW]
R-FOR-04. You MUST NOT rename or move a file the task did not name. [REVIEW]
R-FOR-05. You MUST NOT bump the toolchain or a dependency outside a pin PR. [REVIEW]
R-FOR-06. You MUST NOT hand-edit `Cargo.lock` or a generated file. [CI]
R-FOR-07. You MUST NOT edit a workflow to make a red job green. [REVIEW]
R-FOR-08. You MUST NOT commit directly to `main`. [CI]
R-FOR-09. You MUST NOT pass `--no-verify` to `git commit` or `git push`. [HOOK]
R-FOR-10. You MUST NOT edit C2Rust or commit a checkout of it into this repo. [REVIEW]

## 15. Conflict and failure handling

R-CFL-01. On a rebase conflict, you MUST keep both intent hunks, re-run the tests, and you MUST ask the other author in the issue if the hunks disagree. [AGENT]
R-CFL-02. When CI is red, you MUST fix the cause on the same branch or convert the PR to draft, and you MUST NOT rerun until green by disabling the job. [CI]
R-CFL-03. When a test flakes, you MUST open an issue with the log and you MUST NOT add `#[ignore]`. [REVIEW]
R-CFL-04. When two PRs touch one file, the later author MUST rebase after the first merges and MUST NOT combine the PRs. [AGENT]
R-CFL-05. When you are blocked, you MUST write what you know, what you tried, and the next decision in the issue, and you MUST stop. [AGENT]
R-CFL-06. You MUST NOT guess an owner, a schema field, or an acceptance number that the master does not state. [AGENT]

## 16. Definition of done

R-DOD-01. A task is done only when the issue's acceptance check passes on the author's machine and the PR lists every check not run. [REVIEW]
R-DOD-02. A PR is done only when fmt, clippy, and the relevant tests are green, the other developer has approved, and the changelog line exists if the change is user-visible. [CI]
R-DOD-03. A PR is not done if the author cannot explain a line an agent wrote. [REVIEW]
R-DOD-04. A milestone is not done in this file; master section 15 is the milestone bar. [AGENT]

## 17. Rule governance

R-GOV-01. You MUST apply these rules on every task, including spikes and docs. [AGENT]
R-GOV-02. You MUST change a rule only by a PR that both developers approve and that carries the label `rules-change`. [REVIEW]
R-GOV-03. You MUST NOT edit `docs/RULES.md`, `AGENTS.md`, or `.cursor/rules/**` unless the issue says `rules-change`. [AGENT]
R-GOV-04. You MUST cite the rule id when you refuse an instruction, and you MUST wait if that instruction conflicts with section 1. [AGENT]
R-GOV-05. You MUST update `docs/RULES_ENFORCEMENT.md` in the same PR as a new `[CI]` or `[HOOK]` rule. [REVIEW]

The label `rules-change` is not in the master's label list. `[ASSUMPTION]`
The label `interface-change` is not in the master's label list; use it on R-HR-03 PRs. `[ASSUMPTION]`

## Assumptions

- Branch names are `{gaarth|siddhant}/{milestone}-{slug}`.
- Issue titles start with the milestone id.
- `crates/oxidise-plan/**` belongs to the interop and CLI workstream.
- Source mapping lives in `crates/oxidise-l0/src/mapping/**`.
- The future in-tree L0 backend lives in `crates/oxidise-l0/src/backends/own/**` and is not created in v1 or v2.
- The S4 detector lives in `crates/oxidise-analysis/src/cxx/**`.
- The web UI crate path `crates/oxidise-web/**` is reserved and is not created before SP-08.
- `crates/xtask/**` stays Gaarth's zone after v3's infra primary flips; an issue can assign it.
- Inline fixtures cap at 40 lines.
- A new crate is unjustified when it replaces fewer than ten lines.
- Labels `rules-change` and `interface-change` are added in M1.1.
- The local hook entry point is `cargo xtask`, not a third-party hook framework.
