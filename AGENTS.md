# Oxidise agents

Read `docs/RULES.md` in full before any search, edit, or command.

The master plan is `docs/IMPLEMENTATION_PLAN.md`. The v1+v2 schedule is `docs/V1_V2_IMPLEMENTATION_PLAN.md`. Requirements are `docs/OXIDISE_PRD.md`. The stack is `docs/TECH_STACK.md`.

## Hard rules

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

Write issues, pull requests, reviews, and comments in the first person. Do not write "Owner: X. Reviewer: Y." Status looks like "Implemented, waiting for review." Do not open bookkeeping issues. Do not name a model or a tool in GitHub text. See R-HUM-10 through R-HUM-12.
