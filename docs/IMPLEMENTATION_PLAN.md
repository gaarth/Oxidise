# Oxidise implementation plan

**Status:** planning baseline, 14 December 2026
**Readers:** Gaarth and Siddhant
**Pairs with:** [TECH_STACK.md](TECH_STACK.md) and [OXIDISE_PRD.md](OXIDISE_PRD.md)

Requirement IDs are not restated. They are assigned. An editable planning choice is marked `[ASSUMPTION]`. A fact we did not check against an upstream page is marked `[UNVERIFIED]`.

## 1. Purpose and how to use this document

This is the programme plan for the whole product. It is not a ticket list.

Use it as follows:

1. Pick the current version. Do not pull a later version's IDs forward without an ADR that names the ID and the ID that will slip to make room.
2. The milestone is the unit of completion. A milestone is done only when its acceptance checks pass.
3. Sub-plans are derived, not invented. A version sub-plan copies that version's milestones, the traceability rows for those milestones, the risks whose owner is active, and the decisions whose deadline is inside the version. It does not add scope.
4. When a sub-plan task is created, its title carries the milestone id (`M1.4`) and the requirement ids it implements. If a task has no requirement id and no hygiene-rule id, it does not belong.
5. Effort points in this document are the balance sheet. If a monthly retro shows the two actual totals more than 10% apart, the next milestone's split changes before new work starts. Section 6 states the rule.
6. The trailing buffer is not a feature bucket. Section 8 says what may enter it.

Versions in the PRD (P0, P1, P2) are priorities, not these versions. v1, v2, and v3 here are the delivery slices.

## 2. Assumptions

1 effort point = 1 person-week = 18 focused hours. `[ASSUMPTION]` The editable range is 15–20 hours per person per week. At 15 hours, calendar dates slip by about 20%. At 20 hours, they pull in by about 10%. Points do not change when the hour assumption changes. The calendar does.

There is no measured velocity. Ranges are the point estimate widened for learning. The learning factor versus a pair who already know Clang and dataflow is about 1.5× on frontend, analysis, and proof work, and about 1.2× elsewhere. `[ASSUMPTION]` That factor is already inside the ranges. It is not applied a second time.

Buffer is 25% of planned work weeks for v1 and v2 (5 weeks after 20) and 27% for v3 (6 weeks after 22). Both sit inside the required 20–30% band. Buffer is trailing. It is drawn on the timeline. It is not hidden inside the points.

| Id | Assumption | Value | If wrong |
|---|---|---|---|
| A-01 | Focused hours per person per week | 18 (range 15–20) `[ASSUMPTION]` | Rescale calendar only |
| A-02 | People | Gaarth and Siddhant, 50/50 of points `[ASSUMPTION]` | Rebalance at the monthly retro |
| A-03 | Compiler and program-analysis experience | Neither person has deep experience `[ASSUMPTION]` | Ranges already include the learning factor. A spike that fails does not get a second unpaid week |
| A-04 | Reference machine | 16-core workstation, as in NFR-003 `[ASSUMPTION]` | If our machines are smaller, the hosted Linux runner is the measurement machine and the README says so |
| A-05 | Code host | GitHub, GitHub Actions `[ASSUMPTION]` | If the host changes, section 10 of the tech stack is revised before M1.1 ends |
| A-06 | Project licence | MIT OR Apache-2.0, decision D-01 `[ASSUMPTION]` until D-01 is signed | A different licence is an M1.1 blocker, not a later cleanup |
| A-07 | Model and API budget for v1 | 0. v1 makes no model calls `[ASSUMPTION]` | A model call in v1 is a scope break |
| A-08 | Model and API budget for v2 | 200 USD per person per month for eval and repair loops `[ASSUMPTION]` | If the cap is lower, FR-LLM-012 ceilings shrink first. Quality targets do not silently drop |
| A-09 | Model and API budget for v3 | Same cap unless a design partner pays the difference `[ASSUMPTION]` | Enterprise mode must run with the local provider and zero hosted spend |
| A-10 | C2Rust pin | Tag v0.22.1, commit `e9ccd715597f7d63e8635629f4450e040a230118`, confirmed from a local clone on 14 December 2026. `rust-toolchain.toml` at that commit is `nightly-2022-08-08`. `c2rust-refactor` needs that nightly (`#![feature(rustc_private)]`). README says the transpile crates can also build on stable. CI does not run that stable command, and no container build was run, so the stable install stays `[UNVERIFIED]`. Remote `HEAD` `2002a713` has `nightly-2025-01-01` and is not the pin | Do not build from master. SP-09 still has to build the pin |
| A-11 | Name and trademark | "Oxidise" and the `oxidise` binary name are usable until a clearance check `[ASSUMPTION]` | D-10, deadline M1.8, before a public tag |
| A-12 | First persona | Tested C libraries in a security-sensitive domain (PRD section 15.2) `[ASSUMPTION]` | A different persona is D-04 and must be written down before M1.2 picks corpus projects |

## 3. Version overview

Calendar ranges include buffer. Nominal length is the point-estimate critical path plus the trailing buffer. The guidance band from the planning brief is recorded so the change is visible.

### v1 — Verified C core

| | |
|---|---|
| Theme | A C-only pipeline that ingests a real build, wraps C2Rust for L0, checks it, and writes an honest report |
| Guidance band | 16–22 weeks |
| Our band | 23–29 calendar weeks. Nominal 26 (21 work on the critical path + 5 buffer, 24%) |
| Why the band moved | The walking skeleton, Clang, IR, the C2Rust adapter, source mapping, core L1, differential tests, and shims do not fit in 16–22 weeks for this team without dropping the verifier. Dropping the verifier makes v1 unshippable. Wrapping L0 shortened Gaarth's chain by a week and lengthened analysis by a week, so the clock is Siddhant's 21 weeks |
| Headline outcomes | `oxidise migrate` on C. Tiers A and B in the scorecard. Heuristic Decision Records. ABI shims. No model |
| Explicitly not included | Config splitting, macro reconstruction, L2, any LLM, numeric calibrator, mutation kill-rate claim, TUI, C++, `no_std`, web UI, plugin API, 1M-LOC gate |
| Demo that proves it | One tested module from a Tier A or B library: `cargo test` passes, layout assertions match, the original C tests pass through the shim, the report shows evidence tiers and a "not verified" section |

v1 does not use the word "verified" in release text (D-06). The PRD kill signal still applies to a broken pipeline (PRD section 12.3). The comparison is no longer "beat C2Rust": C2Rust is the engine. The adapter must not score worse than a direct `c2rust transpile` at the same pin on compile rate plus test rate. If it does, the wrapper is wrong. Stop and fix that before opening v2.

### v2 — Trustworthy and idiomatic

| | |
|---|---|
| Theme | Macros, full analysis, idiomatic edits under a verifier, a calibrated score, a TUI |
| Guidance band | 16–22 weeks |
| Our band | 22–28 calendar weeks. Nominal 25 (20 work + 5 buffer) |
| Why the band moved | Macro splitting, points-to, the model loop, the calibrator, and the TUI are each multi-week for non-specialists |
| Headline outcomes | Tiers C and D. L2 gated by the full v2 stack. ECE measured. Mutation kill rate measured. Review TUI. CI pulls. Drift detection. Local-model mode |
| Explicitly not included | C++ stages, embedded profile, web console, distributed workers, compliance exports, public leaderboard, plugin API as a supported surface |
| Demo that proves it | A Tier C module with macros: L1 then L2, a certificate that states what was not verified, a TUI override that becomes a project rule, and a kill rate printed from the mutation harness |

Kill signals for this version are in section 5. If they fire, we narrow to the L0+L1 product and we do not market a probability.

### v3 — Scale and breadth

| | |
|---|---|
| Theme | C++ through S3, refuse S4, embedded profile, scale, a web console |
| Guidance band | 20–26 weeks |
| Our band | 30–38 calendar weeks. Nominal 33 (26 work on Gaarth's chain + 7 buffer, 27% of work weeks) |
| Why the band moved | C++ S1–S3 plus detect-and-refuse is the largest unknown, 1M-LOC behaviour is unmeasured, and M3.0 (own L0) was added because v1 no longer writes an emitter. C++ cannot go through C2Rust |
| Headline outcomes | Own L0 at parity with the C2Rust baseline on the C corpus, C++ S1–S3 on the corpus, S4 reported not translated, `no_std` profile, plugin API, web review, a scale number on 1M LOC or an honest miss, compliance export, public leaderboard |
| Explicitly not included | Native Windows (OD-08). Whole-OS migration (NG5). GPU kernels and inline asm translation (NG4). A guarantee of zero `unsafe` (NG1). The VS Code extension clause of FR-REV-008 |
| Demo that proves it | A C++ S2 library module migrated under the same certificate shape as C, an S4 construct refused with a reason, and a 1M-LOC IR query that returns or degrades without crashing |

## 4. Milestones

Points are unbuffered person-weeks at 18 hours. Ranges are the planning uncertainty, not the schedule buffer. Review time for the non-owner sits inside the reviewer's own milestone points. It is not added on top. Basis for every range: the point estimate, widened because we have no velocity and because A-03 applies.

### v1

#### M1.1 Walking skeleton and learning spikes

- **Goal:** One C file goes through shim, IR, `L0Engine` (C2Rust), source mapping, `cargo check`, and a layout assertion. The repo rules exist. Spikes SP-01, SP-02, and SP-09 finish. SP-03 is not a second experiment.
- **Deliverables:** Workspace skeleton, `rust-toolchain.toml` pin, devcontainer that builds the shim and contains the pinned `c2rust` binary, fixture test, ADR-001 through ADR-009 as one-page seeds, hygiene files listed in section 12, spike notes for SP-01, SP-02, and SP-09.
- **Epics:** Pin LLVM 23.1.7 and record checksums. Pin C2Rust commit `e9ccd715`. Copy its `LICENSE` into `third_party/licenses/`. Add `NOTICE`. Configure `cargo deny` with the allowlist. Add the C2Rust checkout job for `cargo deny` and `cargo about` (`cargo-about` version `[UNVERIFIED]` until pinned that week). Implement protocol v1 for one function and one struct. Translate the fixture by spawning C2Rust, not by an in-tree emitter. Stand up CI with fmt, clippy, test, deny, audit, and the licence report. Time-box the spikes. Do not widen the C subset. Do not edit C2Rust.
- **PRD IDs:** FR-SEC-002 (no outbound connection from the fixture run), NFR-014 (licence files and deny config). Other v1 IDs are not claimed here. The skeleton is a path, not the acceptance of those IDs.
- **Owner:** both. Gaarth leads the shim and the `L0Engine` fixture path. Siddhant leads the fixture IR types and the CI test job. Each reviews the other.
- **Effort:** 8 person-weeks point (4 each). Range 6–10. Basis: 4 calendar weeks, both people, spikes capped at 1 week each.
- **Dependencies:** none.
- **Acceptance:** `cargo test` of the fixture is green on a clean devcontainer. The shim is a separate process. A killed shim becomes a recorded error, not a hang. `cargo deny check` exits 0. No network call appears in a packet capture or an equivalent egress test of the fixture command.
- **Metrics:** NFR-008's 30-minute first report is not claimed. Milestone metric: the fixture command completes in under 2 minutes on the reference machine. Section 12 has no 2-minute number; this is a skeleton budget so the later 30-minute target is even plausible.
- **Demo:** Gaarth and Siddhant both run the fixture from a fresh container and explain every stage.
- **Risks:** SP-01 fails to link LibTooling. Trigger: no successful shim binary by the end of week 2. Response: stay on 23.1.7, drop optional LLVM components, do not switch majors.

#### M1.2 Ingestion and build capture

- **Goal:** A CMake project and a Make project produce a manifest, toolchain facts, a test inventory, and a dependency graph without a hand-written compile database.
- **Deliverables:** `oxidise init`, `oxidise.toml` schema, compile-command ingestion, CMake and Make adapters, vendor-dir exclusion, graph JSON.
- **Epics:** Parse `compile_commands.json`. Generate it for CMake and Make. Record compiler, triple, data model, endianness, and sizes. Discover CTest and `make check`. Exclude `third_party/` and `vendor/` by default. Validate the manifest. Attempt Meson, Autotools, and Bazel reference projects inside this milestone, not as a later silent drop.
- **PRD IDs:** FR-ING-001, FR-ING-002, FR-ING-003, FR-ING-004, FR-ING-005, FR-ING-006, FR-ING-007, FR-ING-008, FR-ING-010, FR-CLI-005.
- **Owner:** Gaarth. Reviewer: Siddhant.
- **Effort:** 3 person-weeks point, all Gaarth. Range 2–4.
- **Dependencies:** M1.1.
- **Acceptance:** Reference CMake and Make projects: `oxidise init` writes a manifest that validates, and every compile command is parsed or reported invalid. A containerised init (`--container`) reproduces the same manifest hash on two machines. A standard CMake project needs no hand-written config (FR-CLI-005). Meson, Autotools, and Bazel either pass one reference project each or the milestone review records a dated exception. An exception does not delete FR-ING-002. It consumes buffer or slips the v1 exit. It is not reclassified as v2.
- **Metrics:** NFR-008: first useful report within 30 minutes is a v1 exit (M1.8), not this milestone. Here: `init` on the reference CMake project finishes in under 10 minutes.
- **Demo:** `init` on a public CMake library, show the graph JSON and the test command.
- **Risks:** Bazel. Likelihood high. Mitigation: interception via a recorded `compile_commands.json` producer, not a Bazel expert rewrite. Trigger: no Bazel reference by week 2 of this milestone. Owner: Gaarth.

#### M1.3 Frontend and IR v1

- **Goal:** Clang produces a versioned IR for C89 through C17, with macro provenance and stable ids, stored in SQLite.
- **Deliverables:** Shim covering functions, types, CFG, includes. IR schema 1.0.0. JSON round trip. Stable ids. Source back-links. The schema file is reviewed before ladder or analysis code depends on it.
- **Epics:** Map AST and CFG into IR. Record expansion chains (FR-FE-003). Flag unsupported GNU extensions rather than guessing (FR-FE-002). Include graph and header ownership (FR-FE-007). Content hashes (DATA-001). SP-05 chooses the compact binary codec. Partial TU failure stays partial (NFR-007). UTF-8 paths (NFR-016).
- **PRD IDs:** FR-FE-001, FR-FE-002, FR-FE-003, FR-FE-007, FR-IR-001, FR-IR-002, FR-IR-003, FR-IR-004, FR-IR-008, DATA-001, NFR-007, NFR-016.
- **Owner:** Gaarth (shim and mapping, 5 points). Siddhant (schema review and store, 2 points). Each reviews the other. The schema is written down before either side codes against it.
- **Effort:** 7 person-weeks point. Range 6–9.
- **Dependencies:** M1.1. Runs in parallel with the end of M1.2.
- **Acceptance:** On Tiers A and B, at least 98% of TUs ingest or the failure is reported per TU (FR-FE-001's 98% is stated for A–C; C is measured again in v2, and a v1 miss on C is not a v1 failure). Property test: JSON round trip. Ids stable across two runs of unchanged input. Every IR node used in the fixture report has a source location. A deliberately crashing TU does not abort the project.
- **Metrics:** Section 12 compile rates are not this milestone. Frontend metric from FR-FE-001: at least 98% TU ingest on the v1 corpus once M1.8 has it. Until then, 100% of the fixture set.
- **Demo:** Open a function in the store and show the C lines and the macro chain.
- **Risks:** Macro provenance is incomplete for token paste. Trigger: a fixture macro has no chain. Response: flag the node, do not invent a chain. Reconstruction is v2 (FR-FE-006).

#### M1.4 Core analysis

- **Goal:** Alloc/free, nullability, buffer/length, and integer-site facts exist as evidence, with a conservative fallback.
- **Deliverables:** Worklist analyses, evidence objects, a seed gold set large enough to score the v1 metrics, a seeded bug suite for alloc/free (Tier G starts here, at least 100 cases by v1 exit).
- **Epics:** Pair malloc/calloc/realloc/free. Nullability dataflow. Buffer and length pairing. Classify arithmetic sites. Emit evidence or an explicit unknown. Never upgrade an unknown to a safe type.
- **PRD IDs:** FR-ANA-002, FR-ANA-004, FR-ANA-005, FR-ANA-011, FR-ANA-017, FR-ANA-018.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 6 person-weeks point. Range 5–8. Can start on hand-written IR fixtures as soon as the M1.3 schema is frozen, before the shim is finished. The sixth week is the same analyses on IR that came through C2Rust and source mapping, so the seeded suite is not only hand-shaped. That week is the analysis share of the retired emitter estimate.
- **Dependencies:** IR schema from M1.3. Not the full shim.
- **Acceptance:** Seeded alloc/free suite: at least 95% of true leaks and double-frees found, under 5% false positives (FR-ANA-002, section 12). Nullability precision at least 97% on the v1 labelled set (FR-ANA-004, section 12). Buffer pairing recall at least 80% and precision at least 95% (FR-ANA-005, section 12). Every arithmetic site in the fixture is classified. Every pointer is annotated, unknown allowed (FR-IR-002). A case the analysis cannot prove stays raw and is marked `HEURISTIC` or `NEEDS_HUMAN`.
- **Metrics:** the three section 12 analysis rows above. Ownership-kind accuracy (at least 85% / 95%) is FR-ANA-003 in v2, not a v1 claim. Basic ownership heuristics may appear as evidence inside FR-ANA-002 and FR-ANA-005. They are not the FR-ANA-003 number.
- **Demo:** One function, three evidence objects, one deliberate unknown.
- **Risks:** The 97% nullability number is missed. Trigger: below 97% at the end of the milestone with the labelled set frozen. Response: tighten the labelled set definition or lower the auto-apply band. Do not relabel failures as out of scope.

#### M1.5 `L0Engine` adapter and source mapping

- **Goal:** C2Rust runs as a subprocess behind `L0Engine`, and its output is mapped into our IR with original C locations. We do not write an emitter.
- **Deliverables:** `oxidise-l0` with the trait and the `c2rust` backend. A test double backend. Source-mapping records (file, line) on our IR. Flagged stubs where C2Rust does not translate (`setjmp`/`longjmp` are in the pin's known-limitations as likely unsupported). Workspace output via `--emit-build-files` or our own Cargo wrapper around the emitted files. The trait contract is written before L1 or the verifier depends on it.
- **Epics:** Spawn the pinned binary on `compile_commands.json`. Parse the Rust only far enough to attach locations and to hand a crate to `cargo check`. Do not store C2Rust ASTs. Reject unknown fields from any sidecar we define. Keep C2Rust types out of `oxidise-ir`. One alternate backend must compile against the trait in a unit test even if the only other backend is the test double.
- **PRD IDs:** FR-L0-001, FR-L0-002, FR-L0-003, FR-L0-004, FR-L0-005, FR-L0-006, FR-INT-001.
- **Owner:** Gaarth (primary, adapter and mapper). Reviewer: Siddhant (secondary on both).
- **Effort:** 3 person-weeks point. Range 2–4. Basis: `[ASSUMPTION]` 1 week for the subprocess and the trait, 2 weeks for source mapping. The previous 4-week figure included about 3 weeks of writing an emitter. Those 3 weeks are now 2 here (mapping) and 1 on L1 in M1.7. Analysis took a further week in M1.4, which is why v1 points are 20 and 21 rather than 20 and 20. Verification stays at 5: the harness was already sized for a real L0, and its input is now this adapter's output.
- **Dependencies:** M1.3 for the IR schema. SP-09's go decision. Analysis is not required for L0.
- **Acceptance:** Tier A: at least 99% of functions pass `cargo check`. Tier B: at least 95% (section 12, FR-L0-001). Tier C's 85% is measured when that corpus exists in v2; the id stays in v1 and the v2 scorecard records the C number against this id. FFI-visible layouts match 100% on the v1 corpus (FR-L0-003). Flagged constructs are listed, never invented (FR-L0-004). `cargo check` on the generated workspace passes (FR-L0-005). A second backend (the test double) produces a record the ladder can read without a code change (FR-L0-006). On the demo module, at least 95% of functions have a Decision Record or IR node whose file and line exist in the project source. `[ASSUMPTION]` 95% is the milestone bar; the v1 exit repeats it on Tiers A and B. A line that exists only in a preprocessed temporary is a miss.
- **Metrics:** section 12 compile rate, A and B columns, L0 row. The 95% mapping figure is not a section 12 row. It is the gate for this decision.
- **Demo:** A Tier A file, C2Rust invoked by `oxidise`, `cargo check`, one layout assertion failure injected and caught, and one function opened on its original C line.
- **Risks:** R-27. GNU C in Tier B is flagged, not patched into C2Rust. Trigger: compile rate under 90% on Tier B with two weeks left. Response: cut the corpus entry or spend buffer on the mapper. Do not fork.

#### M1.6 Verification v1

- **Goal:** Build, ported tests, differential runs, sanitizers, and layout checks gate a change. Project C runs in a container.
- **Deliverables:** Layer runners, behaviour contract per module, ASan and UBSan on Linux x86-64, differential harness, sandbox image, UB inventory.
- **Epics:** `cargo check/build/clippy/rustfmt` as a gate. Run the project's tests through the shim ABI. Differential comparison on the contract. Layout equality. Sanitizer cross-check. Egress test. Resource limits.
- **PRD IDs:** FR-VER-001, FR-VER-002, FR-VER-003, FR-VER-005, FR-VER-006, FR-VER-013, FR-ANA-012, FR-SEC-009, NFR-001.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 5 person-weeks point. Range 4–7. The harness starts on fixtures during M1.5.
- **Dependencies:** M1.1 container, M1.5 output for real modules, fixtures earlier.
- **Acceptance:** Tier A and B: at least 98% of original tests pass on Rust (section 12). Layout match 100% on FFI-visible types. A sanitizer finding on C is labelled source UB, not a migration bug. An injected differential bug fails the gate. The sandbox has no network and a memory limit. A verifier failure rolls the module back (no partial accept).
- **Metrics:** section 12 test pass rate at least 98% (A–B). Divergence: 0 per 10M execs is the PRD target. v1 exit requires either 10M execs with 0 untriaged divergences on the demo module, or the report states the exec count and does not claim the 10M row. Fuzz coverage 90/80 is v2 (FR-VER-004).
- **Demo:** A seeded behaviour change is caught. A sanitizer finding on the C side is shown in the UB list.
- **Risks:** Tests that cannot be ported. Trigger: a Tier B project with no runnable test command. Response: it does not enter the v1 corpus. FR-ING-007 already required a command.

#### M1.7 Ladder core, records, report, shims, CLI

- **Goal:** The core L1 rewrites are transactional. Every decision has a record. The report and the CLI can drive a module. C callers still link.
- **Deliverables:** L1 rules for Box/Vec, slices, Option, and unsafe isolation. Decision Record schema. Heuristic bands. Report in HTML, Markdown, and JSON. `extern "C"` shims. CLI commands required for the v1 demo. Rollback.
- **Epics:** Apply, compile, test, keep or revert. Version each rule. Tag every remaining unsafe block with the Appendix D reason and a one-line invariant. Bands HIGH, MEDIUM, LOW with configurable thresholds. Cap confidence by tier (FR-CNF-007) even though the number is heuristic, not calibrated. CMake and Make `--use-rust` switch. Bindings regenerated from the headers. Panic abort or `catch_unwind` at the boundary. Resumable commands, dry-run, deterministic outputs.
- **PRD IDs:** FR-L1-001, FR-L1-002, FR-L1-003, FR-L1-012, FR-L1-100, FR-L1-101, FR-L1-103, FR-CNF-001, FR-CNF-002, FR-CNF-006, FR-CNF-007, FR-CNF-010, FR-CNF-011, FR-INT-003, FR-INT-004, FR-INP-001, FR-INP-002, FR-INP-003, FR-INP-006, FR-INP-007, FR-RPT-001, FR-RPT-002, FR-RPT-003, FR-RPT-009, FR-CLI-001, FR-CLI-002, FR-CLI-003, FR-PLN-001, FR-PLN-002, FR-PLN-003, FR-PLN-006, FR-OBS-001, DATA-003, DATA-004, NFR-010, NFR-011.
- **Owner:** Gaarth (ladder, shims, CLI, 4 points). Siddhant (records, report, provenance, 3 points). Contracts for the Decision Record and the verifier result are written before either side codes the consumer. The extra Gaarth point is the L1 share of the retired emitter estimate: C2Rust output stays unsafe, so the lifts carry more of the product.
- **Effort:** 7 person-weeks point. Range 6–9.
- **Dependencies:** M1.4, M1.5, M1.6.
- **Acceptance:** A rewrite that drops a test is rolled back (FR-L1-100). 100% of remaining unsafe blocks in the demo have a taxonomy reason and an invariant (section 12, justified-unsafe). The report lists worst items first and has a "not verified" section. Mixed C/Rust build: the original test suite passes (FR-INP-001). `--dry-run` writes nothing. Two runs with the same config produce the same report ids. Records are append-only: an edit inserts a new row.
- **Metrics:** section 12 justified-unsafe 100%. Unsafe density under 15% after L1 on A–B is a v1 exit target (section 12). Raw-pointer deref reduction at least 60% versus L0 on A–B (section 12). If either density target misses, v1 still ships and the miss is the top line of the release note. It is not relabelled as success.
- **Demo:** L0 then L1 on the demo module, report open in a browser, shim linked into the original test binary.
- **Risks:** L1 rewrites thrash the build. Trigger: more than half of applications roll back on Tier A. Response: disable the rule by id, keep the test, do not weaken the test.

#### M1.8 Corpus, scorecard, integration

- **Goal:** Tiers A and B run as one command, against a C2Rust baseline, and the v1 exit gate is computable.
- **Deliverables:** Corpus manifest, `oxidise bench`, baseline instructions for C2Rust 0.22.1, integration fixes, first user-guide chapter.
- **Epics:** Choose projects that match A-12. Record licences. Run the scorecard. Compare the wrapped run to a direct `c2rust transpile` at commit `e9ccd715` on the same corpus. A wrap that is worse on compile rate or test rate is an adapter bug. Write the v1 release note without the word "verified", with factual C2Rust attribution and no endorsement.
- **PRD IDs:** NFR-008. The scorecard computes the other v1 metrics; it does not own their ids.
- **Owner:** both, 1 point each. Siddhant owns the harness. Gaarth owns corpus licensing and the baseline run.
- **Effort:** 2 person-weeks point. Range 2–3.
- **Dependencies:** M1.7.
- **Acceptance:** At least 10 Tier A and 15 Tier B entries are listed, or the gap is named with a licence reason. `oxidise bench --tier A,B` prints compile rate, test pass rate, unsafe density, and layout mismatches. A new contributor follows the README to the fixture test. On a standard CMake project, a useful report exists within 30 minutes (NFR-008).
- **Metrics:** section 12 compile and test rows for A and B, as measured, published even if missed.
- **Demo:** Scorecard table for A and B next to the C2Rust numbers.
- **Risks:** Corpus licensing. Trigger: a project whose licence we cannot explain. Response: drop the project. Do not vendor unclear code.

### v2

#### M2.1 Macros and configuration splitting

- **Goal:** Every non-dead line is covered by a configuration, and macros are classified and reconstructed or explicitly expanded.
- **Deliverables:** `#if` coverage report, macro classifier, reconstruction rules, incremental re-parse, dead-config report.
- **Epics:** This is the preprocessor layer on top of C2Rust. C2Rust runs the preprocessor first (v0.22.1 README FAQ), and its known-limitations list macros as unimplemented, so the wrap does not keep `#ifdef` structure or macro abstractions. Feed one `compile_commands.json` per configuration into `L0Engine`, or reconstruct from the Clang provenance map when the preprocessed output has already dropped the macro. Classify the eight macro classes plus other. Reconstruct const, inline fn, generics, or `macro_rules` where the rule's tests pass. Fall back to the expansion and flag it. Re-parse a 1% change. FR-FE-003 stays owned by M1.3 (the Clang map). This milestone consumes that map. It does not take the id.
- **PRD IDs:** FR-FE-004, FR-FE-005, FR-FE-006, FR-FE-008, FR-FE-010.
- **Owner:** Gaarth. Reviewer: Siddhant.
- **Effort:** 5 person-weeks point. Range 4–6.
- **Dependencies:** v1 exit.
- **Acceptance:** At least 90% accuracy on 500 hand-labelled macros (FR-FE-004). Every non-dead line sits in at least one config task, and uncovered lines are listed (FR-FE-005). Each class has a reconstruction test and a fallback test (FR-FE-006). A 1% source change re-analyses in under 5% of the full time on a Tier C project (FR-FE-008, section 12 incremental row).
- **Metrics:** section 12 incremental rerun under 5% of full time. The 500-macro accuracy is the FR-FE-004 number, not a section 12 row. Both are exit checks for this milestone.
- **Demo:** One X-macro, shown as a Rust construct or as a flagged expansion. A config coverage report.
- **Risks:** Hayroll-class preprocessor code is a research problem. Trigger: accuracy under 70% at week 3. Response: ship the fallback path, keep the 90% target as the milestone fail, spend buffer on the classifier only.

#### M2.2 Full semantic analysis

- **Goal:** Points-to and the remaining inferences produce evidence and a gold-set score.
- **Deliverables:** Alias analysis, pointer-kind gold set, lifetimes, error conventions, out-params, tagged unions, concurrency facts, cyclic structures, function pointers, globals, string kinds, effects, gold-set CI job. SP-04 decides `ascent` versus the worklist.
- **Epics:** Seeded alias tests. Gold set toward the PRD's ~300 functions. Evidence for every new fact. Schema migration for stored IR (FR-IR-005). Pseudo-C printer for Tier A and B round trip (FR-IR-006).
- **PRD IDs:** FR-ANA-001, FR-ANA-003, FR-ANA-006, FR-ANA-007, FR-ANA-008, FR-ANA-009, FR-ANA-010, FR-ANA-013, FR-ANA-014, FR-ANA-015, FR-ANA-016, FR-ANA-019, FR-IR-005, FR-IR-006, FR-IR-007, DATA-002.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 5 person-weeks point. Range 4–7. Runs in parallel with M2.1.
- **Dependencies:** v1 analysis, frozen IR schema.
- **Acceptance:** Pointer-kind accuracy at least 85% overall and at least 95% on the high-confidence tier (section 12, FR-ANA-003). Out-parameter precision at least 95% (FR-ANA-008). Alias suite has no missed must-alias case we seeded. Old IR still loads (FR-IR-005). CI prints accuracy per release (FR-ANA-019).
- **Metrics:** section 12 ownership-kind row. FR-ANA-001 also says the analysis scales to 1M LOC. That number is an acceptance check here. If it fails, the v2 exit records the miss against FR-ANA-001. The id is not moved to v3. NFR-004 (5M) and FR-IR-009 (interactive 1M store) remain v3.
- **Demo:** A gold-set scoreboard and one indirect call resolved or over-approximated.
- **Risks:** SP-04 consumes the week and the analysis does not start. The spike ends on day 5 even if the answer is "keep the worklist".

#### M2.3 Interface-first translation

- **Goal:** Signatures use the simplest types the facts support, and a human can freeze them.
- **Deliverables:** Constraint-solved signatures, transactional call-site updates, internal module boundaries documented.
- **Epics:** Prefer references, slices, and Option when the facts prove them. Propagate a signature change or roll it back. Document crate boundaries so a later plugin API has somewhere to attach (NFR-012).
- **PRD IDs:** FR-INT-002, FR-INT-005, NFR-012, FR-L1-004, FR-L1-005, FR-L1-006, FR-L1-007, FR-L1-008, FR-L1-009, FR-L1-102.
- **Owner:** Gaarth. Reviewer: Siddhant. The extra L1 rules sit here because they are ladder work and they need M2.2's facts. Their points are Gaarth's, not Siddhant's.
- **Effort:** 5 person-weeks point. Range 4–7.
- **Dependencies:** M2.2 facts. M2.1 macro names where a signature includes a reconstructed type.
- **Acceptance:** For each Tier A and B signature, either a semantics-preserving safe type or an explicit mark (FR-INT-002). A signature edit has zero dangling references in the generated workspace (FR-INT-005). A broken propagation fails the build. Each new L1 rule has a unit test, a precondition failure test, and a rollback test (FR-L1-101, FR-L1-100). Rewrites run to a fixed point and the report says how many applications stuck (FR-L1-102).
- **Metrics:** section 12 raw-pointer reduction is re-measured after interfaces, target still at least 60% versus L0 on A–B and at least 40% on C once Tier C exists.
- **Demo:** One function whose L0 signature was `*mut` and whose interface is `&mut [T]`, with the evidence ids.
- **Risks:** The solver oscillates. Trigger: a module does not reach a fixed signature in 3 passes. Response: freeze the last compiling signature and emit `NEEDS_HUMAN`.

#### M2.4 LLM orchestration

- **Goal:** A provider-agnostic client returns schema-valid patches, with cache, budget, and secrets handling. No model name is compiled in.
- **Deliverables:** `oxidise-llm`, prompt registry with one eval, JSON Schema gate, cache, repair-loop API, hallucination checks, injection fixture, budget counters, deployment-mode switch.
- **Epics:** Trait plus one hosted adapter and a fake adapter for tests. Context built from IR, not from raw files pasted blindly. Reject unknown crates and unresolved imports. Strip secrets. Treat comments as data. Log prompt hashes and model ids from config.
- **PRD IDs:** FR-LLM-001, FR-LLM-002, FR-LLM-003, FR-LLM-004, FR-LLM-005, FR-LLM-006, FR-LLM-007, FR-LLM-008, FR-LLM-010, FR-LLM-011, FR-LLM-012, FR-L2-002, FR-SEC-001, FR-SEC-003, FR-SEC-004, FR-SEC-007, FR-SEC-010, FR-OBS-002, FR-OBS-004, NFR-002.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 4 person-weeks point. Range 3–5.
- **Dependencies:** v1 IR and records. Can overlap M2.2's tail using fixtures.
- **Acceptance:** Switching provider id in config changes the adapter without a code edit (FR-LLM-001). A prompt without an eval fixture fails CI (FR-LLM-002). Malformed output is rejected and counted (FR-LLM-004). A second run with the same pin is a cache hit (FR-LLM-007). At least 95% of functions are reproducible given pins (NFR-002, section 12). The red-team fixture passes (FR-LLM-011). A budget of zero model calls leaves L1 output untouched. An unresolved symbol is never applied (FR-LLM-010).
- **Metrics:** section 12 reproducibility at least 95% of functions. Cost per KLOC is tracked (section 12). No currency target is invented. The A-08 cap is the budget.
- **Demo:** Fake provider in CI, and one recorded real call outside CI, with the cache replayed.
- **Risks:** A-08 is too small to run the eval. Trigger: eval spend forecast over the cap. Response: cut samples (FR-LLM-005 k), do not skip the schema check.

#### M2.5 L2 loop and local model

- **Goal:** Per-function propose, compile, test, differential, repair, bounded retries. A local provider runs with the network off.
- **Deliverables:** L2 passes listed in FR-L2-003, critic hook, style-guide enforcement, local provider, the remaining L1 rewrites that needed v2 analysis.
- **Epics:** Three-repair bound. Second model only on high-risk diffs. Clippy pedantic delta. Local provider selected by config, network off.
- **PRD IDs:** FR-L2-001, FR-L2-003, FR-L2-004, FR-L2-005, FR-L2-007, FR-LLM-009, FR-LLM-015.
- **Owner:** Siddhant (L2 and local model, 4 points). Reviewer: Gaarth. L1 rules that feed this loop are Gaarth's, in M2.3.
- **Effort:** 4 person-weeks point, Siddhant. Range 3–5.
- **Dependencies:** M2.3, M2.4, M1.6 verifier.
- **Acceptance:** At least 90% of attempted functions compile within 3 repairs (section 12, FR-L2-001). Every accepted L2 edit has passed the enabled verifier layers (FR-L2-007). Clippy pedantic warnings per KLOC fall by at least 80% versus L1 on the demo module (section 12, FR-L2-003). Local mode completes a Tier A function with `--no-network` (FR-LLM-015). The quality drop versus the hosted provider is written in the eval note, not hidden.
- **Metrics:** section 12 L2 compile-within-3-repairs at least 90%, and the clippy −80% row.
- **Demo:** One function, three repairs visible in the log, final differential clean.
- **Risks:** The local model cannot produce schema-valid output. Trigger: under 20% schema-valid on the Tier A eval. Response: ship local mode as "degraded, documented" and do not claim FR-LLM-015's "works fully offline" until the eval passes. The id stays in this milestone until it passes or the v2 exit records the miss.

#### M2.6 Calibrator, mutation, held-out, performance

- **Goal:** The probability is fit to our own outcomes, and the verifier's kill rate is measured. Generated tests that do not kill a mutant are discarded.
- **Deliverables:** Mutation harness for the PRD bug classes, held-out corpus, calibrator with the FR-CNF-004 features, reliability diagram in CI, perf gate, proptest hook, flaky-test quarantine, failure taxonomy.
- **Epics:** Inject the five bug classes. Score kill rate. Hold out fuzz inputs that generators never see. Fit the simple model (OD-07). Enforce the tier cap in the fitted score. Alert when runtime exceeds 1.10× C.
- **PRD IDs:** FR-VER-004, FR-VER-007, FR-VER-009, FR-VER-011, FR-VER-012, FR-VER-014, FR-VER-018, FR-CNF-003, FR-CNF-004, FR-CNF-005, FR-CNF-009, FR-LLM-013, FR-OBS-005, FR-PLN-004, NFR-005.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 5 person-weeks point. Range 4–7.
- **Dependencies:** M2.5, because there must be accepted edits to mutate and to calibrate. Fuzz harness work can start from M1.6's differential harness.
- **Acceptance:** Kill rate at least 95% overall and at least 99% on the security-relevant classes (section 12, FR-VER-011). Silent-bug rate under 0.5% of accepted functions on the held-out set (section 12). ECE under 0.05 (section 12, FR-CNF-003). High-confidence-wrong under 2% (section 12, FR-CNF-009). Fuzz coverage at least 90% line and 80% branch or a written gap (section 12). Perf alert fires on a synthetic 15% slowdown and stays quiet on a 5% one (FR-VER-009, default 10%). A generated test that kills nothing is not kept (FR-LLM-013). Effort estimates on completed modules are within 30% after this fit, or the miss is reported (FR-PLN-004).
- **Metrics:** the section 12 rows named above. If ECE is between 0.05 and 0.10, v2 does not fail the kill signal yet (the kill signal is 0.10) but it does fail this milestone's PRD target. Buffer may be used to close that gap. If ECE stays at or above 0.10, section 5's kill signal fires.
- **Demo:** Reliability diagram and a kill-rate table by bug class.
- **Risks:** R7, calibration does not travel. Mitigation is per-project recalibration, already in the PRD. Trigger: ECE under 0.05 on Tier A and over 0.15 on Tier C. Response: cap displayed confidence by tier and by project, do not publish a single global probability as if it transferred.

#### M2.7 Review TUI, rules, certificates

- **Goal:** A person can clear a queue from the terminal, an override can become a rule, and a module can carry a certificate.
- **Deliverables:** `oxidise review` TUI, rule file, certificate build and verify, API compatibility report, interface freeze, idiomatic API suggestions that are not auto-applied.
- **Epics:** Queue ordered by risk. Side-by-side via IR back-links. Evidence panel. One-click override and re-verify. Bulk apply. Offline. Certificate hashes, contract, and a mandatory limits section. `oxidise verify --certificate` re-runs or explains.
- **PRD IDs:** FR-REV-001, FR-REV-002, FR-REV-003, FR-REV-004, FR-REV-005, FR-REV-009, FR-RUL-001, FR-RUL-002, FR-RUL-003, FR-RPT-004, FR-RPT-005, FR-RPT-008, FR-INT-006, FR-INT-007, FR-L2-006, FR-CNF-008, FR-CNF-012, FR-LLM-014.
- **Owner:** Gaarth (TUI and rules, 6 points). Siddhant (certificates and roll-ups, 2 points).
- **Effort:** 8 person-weeks point. Range 6–10.
- **Dependencies:** M1.7 records, M2.6 numbers for the certificate's kill-rate field. The TUI can be built against fixture records before M2.6.
- **Acceptance:** Median time to disposition a fixture item is at most 60 seconds for the two of us on a 20-item scripted queue (section 12). Re-verify of one function finishes in under 5 minutes (FR-REV-004). A rule in `oxidise-rules.toml` changes a later analysis, and the repeat-flag rate on a scripted override set drops by at least 50% (FR-RUL-003). The TUI makes no network call. The certificate states what was not verified. `verify --certificate` detects a one-byte source change.
- **Metrics:** section 12 decision time at most 60 seconds. Human-touch rate at most 15% on A–B and 30% on C is a v2 exit target, measured here, not guaranteed by the TUI alone.
- **Demo:** Scripted review of 10 items, one override, one rule, one certificate.
- **Risks:** The 60-second target needs a keyboard path that exists. Trigger: the scripted median is over 3 minutes. Response: cut bulk actions before cutting the evidence panel.

#### M2.8 CI, drift, portability, corpus C and D

- **Goal:** A pull request can carry one module, a C edit flags drifted Rust, and the tool runs on the v2 platform list.
- **Deliverables:** GitHub Action and a GitLab CI template, PR body, drift check, symbol-version check, Rust-to-C calling notes, Tier C and D entries, doctor command, docs pass.
- **Epics:** Action runs `verify` and posts the report. One module per generated PR. Drift on changed functions. macOS and Linux aarch64 release jobs. WSL instructions. Scorecard for C and D.
- **PRD IDs:** FR-CI-001, FR-CI-002, FR-CI-003, FR-INP-005, FR-INP-008, FR-INP-009, FR-PLN-005, FR-PLN-007, FR-PLN-008, FR-SEC-005, NFR-009, NFR-013. Tier C compile rate is measured here and stays owned by FR-L0-001 in M1.5. Shell completions stay FR-CLI-004 in M3.7.
- **Owner:** Gaarth (4 points). Reviewer: Siddhant.
- **Effort:** 4 person-weeks point. Range 3–6.
- **Dependencies:** M2.7 report format, M1.6 verifier.
- **Acceptance:** The Action is green on a reference repo (FR-CI-001). A generated PR contains the report and a checklist (FR-CI-002). 100% of changed C functions that have Rust counterparts are flagged (FR-INP-005). User constraints in the plan are honoured (FR-PLN-008). Generated workspaces include a deny and audit config (FR-SEC-005). Linux x86-64, Linux aarch64, macOS, and Windows-via-WSL are demonstrated or the gap is a v2 exit miss (NFR-009).
- **Metrics:** section 12 has no CI number. Milestone numbers are the drift 100% and the platform list above. Corpus counts from section 11: at least 10 Tier C and 5 Tier D, or a named gap.
- **Demo:** A one-line C change opens a drift warning on the matching Rust function.
- **Risks:** macOS Docker differs from Linux. Trigger: shim fails to build on the macOS job for a week. Response: macOS remains a gate only if the failure is ours. An upstream LLVM macOS bug is documented and the gate moves to the next patch, by ADR.

### v3

#### M3.0 Own L0 from the IR

- **Goal:** An in-tree `L0Engine` backend lowers our C IR to Rust, and C2Rust remains selectable. C++ in later milestones uses the in-tree backend only.
- **Deliverables:** Emitter behind the existing trait. Parity report against direct C2Rust v0.22.1 on the C corpus. No fork, and no deletion of the `c2rust` backend.
- **Epics:** Lower IR to Rust for the C subset v1 already accepts. Keep source locations from the IR, not from a recovered attribute. Flag the same constructs FR-L0-004 already flags. Publish the parity numbers.
- **PRD IDs:** none new. FR-L0-001 through FR-L0-006 stay owned by M1.5. This milestone is the second backend. A miss is recorded against the v3 exit row, not by moving those ids.
- **Owner:** Gaarth (4 points, emitter). Siddhant (2 points, parity harness). Each reviews the other.
- **Effort:** 6 person-weeks point. Range 5–8. Basis: `[ASSUMPTION]` the v1 emitter estimate was 3 person-weeks of codegen inside the old M1.5, and C++-ready structure plus a corpus parity run is about twice that, split 4 and 2. C++ language lowering stays in M3.1.
- **Dependencies:** v2 exit. The `L0Engine` trait from M1.5.
- **Acceptance:** On Tiers A and B, the in-tree backend's compile rate and test pass rate are each at least the direct C2Rust numbers on the same corpus. A miss is published. C2Rust still runs if the config selects it.
- **Metrics:** the parity gap, in percentage points, compile and test. Zero or positive (we are ahead) passes. Negative fails the v3 row.
- **Demo:** One C file translated by both backends, same tests, locations still pointing at the C.
- **Risks:** Parity slips and S1 waits. Trigger: compile rate more than 10 points below C2Rust at week 3. Response: S1 does not start. Spend buffer on the emitter. Do not fork C2Rust to close the gap.

#### M3.1 C++ S1 and the start of detect-and-refuse

- **Goal:** C++ that is "better C" (classes without inheritance, namespaces, references, overloads, simple standard containers, RAII) lowers through the existing pipeline, and unknown constructs are reported.
- **Deliverables:** C++ TU ingestion, class to struct plus impl, constructors and destructors, overload resolution made explicit, a detector that already reports what it knows. The 95% S4 figure is not claimed until M3.3.
- **Epics:** Extend the shim to C++ ASTs we need for S1. Map RAII to `Drop` with a test. Lower S1 through the M3.0 backend. C2Rust is not a C++ engine (v0.22.1 README scopes the tool to C99; no C++ mode is documented there). The verifier stays the one from v1 and v2.
- **PRD IDs:** FR-CPP-001, FR-CPP-007. The 95% unsupported-construct bar is FR-CPP-010 in M3.3, not here.
- **Owner:** Gaarth (4 points). Siddhant (1 point) on IR extensions. Each reviews the other.
- **Effort:** 5 person-weeks point. Range 4–7.
- **Dependencies:** M3.0. The C pipeline stays green on both backends.
- **Acceptance:** On the S1 corpus slice, at least 90% of functions compile (PRD section 7.18). An unsupported construct in that slice is reported, not mistranslated (NG3).
- **Metrics:** the 90% S1 figure from section 7.18. Section 12 has no C++ row. This is the PRD's own number.
- **Demo:** A small C++ class with a destructor, tests passing through the C ABI shim.
- **Risks:** R5, C++ scope. Trigger: S1 compile rate under 70% at week 3. Response: shrink the S1 corpus definition in an ADR. Do not start S2 early.

#### M3.2 C++ S2

- **Goal:** `unique_ptr`, `shared_ptr`, `optional`, `variant`, lambdas, `auto`, simple templates, move, and `map` / `unordered_map` have a mapping and a coverage report.
- **Deliverables:** STL mapping table, template strategy, move and copy mapping.
- **Epics:** Generics where instantiations are uniform, otherwise monomorphise what was observed. Flag semantic mismatches on custom copy.
- **PRD IDs:** FR-CPP-002, FR-CPP-005, FR-CPP-006.
- **Owner:** Gaarth. Reviewer: Siddhant.
- **Effort:** 4 person-weeks point. Range 3–5.
- **Dependencies:** M3.1.
- **Acceptance:** At least 80% of functions in the S2 slice compile (section 7.18). The STL table covers at least 90% of the API surface those corpus projects actually use (FR-CPP-006).
- **Metrics:** 80% and 90% as above.
- **Demo:** One `std::vector` function and one `unique_ptr` function, with the mapping row cited in the report.
- **Risks:** Templates explode. Trigger: a single TU's instantiations exceed a configured cap. Response: monomorphise the cap and report the rest. Do not instantiate unbounded.

#### M3.3 C++ S3 and S4 detect-and-refuse

- **Goal:** Inheritance and virtual dispatch have a chosen Rust shape. Heavy templates, SFINAE, CRTP, exceptions-as-control-flow, and coroutines are detected and not translated. Certificates for C++ use the C certificate schema.
- **Deliverables:** Hierarchy graph, trait-or-enum choice, exception policy at the ABI, unsupported-construct detector at the PRD rate, C++ certificate.
- **Epics:** Closed-world versus open-world. `Result` inside the module, abort or `catch_unwind` at the boundary. Detector tests on a labelled S4 set.
- **PRD IDs:** FR-CPP-003, FR-CPP-004, FR-CPP-008, FR-CPP-009, FR-CPP-010.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 5 person-weeks point. Range 4–7.
- **Dependencies:** M3.2.
- **Acceptance:** At least 70% of functions in the S3 slice compile (section 7.18). At least 95% of labelled unsupported constructs are reported with a reason (section 7.18, FR-CPP-010). A C++ certificate validates against the same schema as a C certificate (FR-CPP-009).
- **Metrics:** 70% and 95% as above.
- **Demo:** A virtual call mapped to a trait or an enum, and an SFINAE function refused with a workaround note.
- **Risks:** Multiple inheritance. Trigger: the hierarchy graph is ambiguous. Response: refuse the class. Refusal is a valid output (PRD R5).

#### M3.4 Embedded profile and plugin API

- **Goal:** `no_std` output is selectable, and a third party can add a verifier without editing core crates.
- **Deliverables:** `no_std` mode, MMIO mapping, size and stack gates, QEMU notes, plugin crates and a versioning policy, one example plugin.
- **Epics:** No heap by default. Volatile reads and writes. Document the QEMU path. Sandbox plugin processes with a capability list.
- **PRD IDs:** FR-EMB-001, FR-EMB-002, FR-EMB-003, FR-EMB-004, FR-EMB-005, FR-ING-009, FR-VER-010, FR-VER-016, FR-VER-017, FR-PLG-001, FR-PLG-002, FR-PLG-003, FR-PLG-004. Residual L1 rewrites FR-L1-010 and FR-L1-011 are M3.6.
- **Owner:** Gaarth (embedded, 3 points). Siddhant (plugins, 3 points).
- **Effort:** 6 person-weeks point. Range 5–8.
- **Dependencies:** v2 verifier trait, which already exists internally. C++ work can continue in parallel on the other person only where the point split allows. Gaarth is on the C++ critical path through M3.2, so this milestone starts after M3.2 for Gaarth and can start after v2 for Siddhant.
- **Acceptance:** A fixture firmware module builds with `#![no_std]` and no implicit heap (FR-EMB-001). A size regression over the configured threshold fails the gate (FR-EMB-003, FR-VER-010). The example plugin runs out of process and cannot read the network (FR-PLG-002). A plugin built against the published trait version loads, and a plugin built against a broken future version is rejected (FR-PLG-003). QEMU invocation is documented and runs the fixture where the host supports it (FR-EMB-005, FR-VER-017). Cross-compilation facts from FR-ING-009 are honoured on that fixture.
- **Metrics:** section 12 has no embedded number. The gate is the configured size threshold plus a successful `no_std` fixture build. Binary-size deltas are reported, not invented as a universal percentage.
- **Demo:** `no_std` fixture in QEMU, and a plugin that adds a no-op verifier.
- **Risks:** QEMU system mode is a time sink. Trigger: the fixture does not boot in week 1. Response: user-mode QEMU or a host `no_std` test, and document the gap. Do not buy hardware.

#### M3.5 Web console, dashboards, distributed verification

- **Goal:** The review flow exists in a browser at parity with the TUI for the core actions, and two workers can split independent modules.
- **Deliverables:** Local web UI, WCAG checks on the core flows, trend store, worker protocol, policy gates, cache sharing notes.
- **Epics:** SP-08 picks the UI approach. Comments and assignment. Burn-down. Dual-run mode is specified and implemented at the level FR-INP-004 states (divergence alerts). OpenTelemetry spans on the pipeline (FR-OBS-003). A second worker runs a verify job.
- **PRD IDs:** FR-REV-006, FR-REV-007, FR-REV-008, FR-REV-010, FR-RPT-007, FR-INP-004, FR-CI-004, FR-CI-005, FR-CI-006, FR-OBS-003, FR-RUL-004, NFR-015, FR-VER-015.
- **Owner:** Siddhant (web, dashboards, 5 points). Gaarth (workers, 4 points).
- **Effort:** 9 person-weeks point. Range 7–11.
- **Dependencies:** M2.7 TUI flows, M2.6 metrics. SP-08 before UI dependencies are added.
- **Acceptance:** Core TUI flows (queue, evidence, override) work in the web UI (FR-REV-008). WCAG AA checks we can automate are green on those flows, and the rest are in a written audit (FR-REV-010, NFR-015). A warm CI run is under 20% of the cold time on the reference Action (FR-CI-004). Two workers finish two independent modules faster than one worker finishes them sequentially, and the ratio is published (FR-CI-006, "linear-ish"). A rule conflict is reported, not resolved silently (FR-RUL-004). A threaded fixture produces a race report compared across C and Rust where TSan runs (FR-VER-015).
- **Metrics:** section 12 decision time still at most 60 seconds on the web path for the scripted queue. FR-CI-004's 20% warm-run number.
- **Demo:** Browser review of one item, and a two-worker log.
- **Risks:** WCAG and a from-scratch UI blow the milestone. Trigger: SP-08 says a full UI will not fit. Response: ship the smallest local page that meets the three core flows, and record the rest as a v3 exit miss rather than a new version.

#### M3.6 Scale, proofs, residual L1

- **Goal:** The 1M-LOC store query and the 100k-LOC time bound are measured. Critical functions get a proof or an exhaustive test. Linked structures and callbacks have L1 rules.
- **Deliverables:** Sharded or indexed store, memory-degradation policy, Kani harnesses on the critical class, L1 rules for trees and callbacks, analysis sharding notes.
- **Epics:** Load a constructed or real 1M-LOC IR and run a scripted query. Time a 100k-LOC analysis. Prove or exhaustively test the critical class until the 80% bar, or record the gap. Arena or `Rc`/`Weak` rule with tests. Callback rule with tests.
- **PRD IDs:** FR-IR-009, FR-VER-008, FR-L1-010, FR-L1-011, NFR-003, NFR-004, NFR-006.
- **Owner:** Gaarth (store and L1, 5 points). Siddhant (proofs and analysis sharding, 5 points).
- **Effort:** 10 person-weeks point. Range 8–13.
- **Dependencies:** M3.4 is not required. v2 analysis is. Kani pin from the tech stack.
- **Acceptance:** A 1M-LOC IR loads and answers the scripted query interactively (FR-IR-009). 100k LOC analyses in under 10 minutes on 16 cores, or the runner spec is published if 16 cores were unavailable (NFR-003). A 1% change is under 5% of full time if FR-FE-008's mechanism still holds at this size (NFR-003 second clause). The tool does not crash on a heap-capped run; it degrades precision and says so (NFR-006). At least 80% of the labelled critical-class functions are proved or exhaustively tested (FR-VER-008, section 12's proof flavour). 5M LOC (NFR-004) is attempted with sharding. If the machine cannot hold it, the exit note says so and the id is not marked passed.
- **Metrics:** section 12 analysis speed under 10 minutes for 100k LOC, and incremental under 5%. FR-VER-008's 80%.
- **Demo:** Query latency on the large IR, and one Kani proof.
- **Risks:** NFR-004 is not achievable on hardware we have. Trigger: the 5M run cannot be scheduled. Response: publish the largest N that completed. Do not extrapolate and call it a pass.

#### M3.7 Compliance export and leaderboard

- **Goal:** An auditor can read a memory-safety summary, and the corpus scorecard can be published.
- **Deliverables:** Export templates, licence scan warning for generated artifacts, shell completions and man pages, calibration report in the release notes, public leaderboard data.
- **Epics:** Unsafe trend and SBOM-style crate list. GPL-contamination warning when the ingested licence and the output licence conflict. Publish corpus and scorecard. Completions generated from clap.
- **PRD IDs:** FR-RPT-006, FR-SEC-011, FR-CLI-004, FR-CNF-013.
- **Owner:** Siddhant. Reviewer: Gaarth.
- **Effort:** 3 person-weeks point. Range 2–4.
- **Dependencies:** M2.6 calibrator, M1.8 corpus, v3 certificates.
- **Acceptance:** An export template renders for the demo module (FR-RPT-006). A fixture with a GPL header produces a warning and does not produce a silent clean bill (FR-SEC-011). `oxidise` completions install for one shell, and a man page builds (FR-CLI-004). The release note includes the calibration report (FR-CNF-013). The leaderboard data is the scorecard output, not a hand-edited number.
- **Metrics:** section 12 ECE and kill rate are reprinted from the latest run. No new numeric target.
- **Demo:** The export PDF or Markdown, and a public scorecard file.
- **Risks:** Publishing corpus code we do not have rights to. Trigger: any entry without a recorded licence. Response: publish the harness and the hashes, not the code.

#### M3.8 Enterprise and air-gapped hardening

- **Goal:** A signed, reproducible build, access logs for a team deployment, telemetry off by default, and a cutover tool that does not delete C until the checklist passes.
- **Deliverables:** Signed release path, reproducible-build notes, audit log, telemetry switch, cutover checklist.
- **Epics:** Mode recorded in the certificate was v2 (FR-SEC-001). This milestone hardens the air-gapped image: no telemetry, no phone-home, deletion of retention data (already FR-SEC-010 in v2) re-tested on the image. Cutover refuses to delete a C file that still has a dependent.
- **PRD IDs:** FR-SEC-006, FR-SEC-008, FR-OBS-006, FR-INP-010.
- **Owner:** Gaarth. Reviewer: Siddhant.
- **Effort:** 2 person-weeks point. Range 2–4. This is smaller than the theme sounds because the local provider and the no-egress test already exist. The work here is signing, logs, and the cutover checklist.
- **Dependencies:** M3.5 if the team server is where the audit log lives. The signed build can proceed without the web UI.
- **Acceptance:** A release artifact is signed and the build is reproducible enough that a second build matches the documented set of hashes, or the non-reproducible inputs are listed (FR-SEC-006). A team-mode action writes an audit record (FR-SEC-008). Telemetry is off when the mode is air-gapped, tested by the egress check (FR-OBS-006). Cutover deletes nothing that fails the checklist (FR-INP-010).
- **Metrics:** section 12 has no security number. The egress test is boolean: zero unexpected outbound connections.
- **Demo:** Air-gapped config, egress test clean, cutover refused on a live dependent and accepted on a leaf module.
- **Risks:** Reproducible builds of a Rust plus LLVM stack are brittle. Trigger: hashes differ and the cause is the LLVM tarball timestamp. Response: document the diff, pin the tarball bytes, do not claim bit-reproducibility beyond what the second build shows.

## 5. Version exit gates

A version exits only when every row is true, or a kill signal has fired and the response in that row has been taken. Buffer weeks may be used to close a miss. They may not be used to start the next version's first milestone.

### v1 exit

| Check | Pass | Fail response |
|---|---|---|
| Demo in section 3 runs on a machine that is not the author's laptop, from the README | Pass | Not an exit |
| Tier A compile rate at least 99%, Tier B at least 95% (section 12) | Pass | If the wrapped run is worse than a direct `c2rust transpile` at commit `e9ccd715` on compile rate plus test rate, the adapter is wrong. Fix it before v2. If both are below the section 12 numbers, the PRD kill signal applies: stop and rethink (section 12.3) |
| Source mapping: at least 95% of functions in the Tier A and Tier B demo set resolve to a file and line in the project tree `[ASSUMPTION]` | Pass on a sample of 50 functions, or on every function if the module has fewer | Under 95% spends buffer, at most 2 weeks. Still under 95% fails the exit. Do not ship reviews that show only Rust |
| Tier A–B test pass rate at least 98% | Pass | Stay in v1 buffer. Do not market the run |
| Layout match 100% on FFI-visible types in the corpus | Pass | Shim work is not done |
| Justified-unsafe 100% on the demo module | Pass | Report work is not done |
| Unsafe density after L1 under 15% on A–B, and raw-pointer deref reduction at least 60% versus L0 | Miss is allowed if the release note leads with the miss | Do not describe the miss as "mostly safe" |
| No model call in the v1 binary, egress test clean | Pass | Scope break. Remove the call |
| FR-ING-002 reference projects | CMake and Make pass. Meson, Autotools, Bazel pass or have a dated exception that names the buffer week used | An exception with no date is a fail |
| Hygiene rules in section 12 are enforced in CI | Pass | M1.1 is reopened |

### v2 exit

| Check | Pass | Fail response |
|---|---|---|
| Tier C corpus present and FR-L0-001's 85% compile figure measured | Number published | Gap named. Not a silent skip |
| Mutation kill rate at least 95% overall and at least 99% on security classes | Pass | If under 85%, do not market "verified" (PRD section 12.3). The product narrows to L0+L1 |
| Silent-bug rate under 0.5% of accepted functions | Pass | If over 2%, same narrowing (PRD section 12.3) |
| ECE under 0.05 | Pass | If ECE stays at or above 0.10, drop numeric confidence from anything public and show tiers only |
| High-confidence-wrong under 2% | Pass | Same response as the ECE kill signal |
| Blind review is not claimed unless three Rust engineers outside the team have scored a sample | If not run, the idiomaticity row is "not measured" | If the score is under 3.0/5, narrow to L0+L1 (PRD section 12.3). Hiring that review is A-08 money or a volunteer. `[ASSUMPTION]` we can find three reviewers. If we cannot, we do not invent the score |
| Clippy pedantic warnings per KLOC down at least 80% versus L1 on the demo | Pass | L2 is not done |
| Local mode completes the Tier A eval offline, or the miss is the first line of the note | Pass or explicit miss | Do not claim air-gapped |
| Platforms in NFR-009 demonstrated | Linux x86-64, Linux aarch64, macOS, Windows via WSL | A miss stays open. Native Windows is not the remedy |

### v3 exit

| Check | Pass | Fail response |
|---|---|---|
| Own L0 (M3.0) compile rate and test pass rate at least the direct C2Rust v0.22.1 baseline on the C corpus | Pass, or a published negative gap that blocks the C++ demo from claiming parity | Do not drop the C2Rust backend to hide the gap. S1 still uses the in-tree backend |
| S1 at least 90%, S2 at least 80%, S3 at least 70% function compile on their slices | Pass | Shrink the slice by ADR. Do not lower the number in prose while keeping the same slice |
| S4 detector at least 95% on the labelled set | Pass | Detect-and-refuse is not done. Translation of those constructs stays forbidden |
| `no_std` fixture builds | Pass | Embedded profile is not shipped |
| 100k LOC under 10 minutes, or the machine spec and the miss | Published | Do not extrapolate |
| 1M-LOC query returns | Pass | FR-IR-009 is not passed |
| 5M LOC | Attempted, result published | A crash is a fail of NFR-006 even if NFR-004 is waived for hardware |
| Web core flows at TUI parity, or an explicit exit miss | Pass or miss | Do not claim the console |
| Public leaderboard is generated from the scorecard | Pass | No hand-edited numbers |

## 6. Work split

### 6.1 Rules

- Every subsystem has a primary and a secondary. The secondary can release a fix without the primary, and reviews every PR.
- Interface contracts are written down before the other person builds against them. In v1 those contracts are: shim protocol, IR schema, `L0Engine`, the source-mapping record, Decision Record schema, verifier result schema. Later: prompt schema, plugin trait, worker protocol.
- Every PR is reviewed by the other person. No self-merge.
- A weekly 45-minute sync, same weekday, notes in the repo under `docs/notes/` only if a decision was made. Otherwise the sync is verbal and the decision is an ADR or a milestone check.
- A monthly retrospective. The only required output is the point balance: actual points spent by each person, and the next milestone's split if the gap is over 10%.

### 6.2 Workstreams

| Workstream | Primary | Secondary | Active |
|---|---|---|---|
| Frontend and IR | Gaarth | Siddhant | v1–v3 |
| Analysis | Siddhant | Gaarth | v1–v3 |
| Transpiler ladder (L1, L2) | Gaarth | Siddhant | v1–v3 |
| L0 adapter (`L0Engine`, C2Rust backend) | Gaarth | Siddhant | v1–v3 |
| Source mapping | Gaarth | Siddhant | v1–v3 |
| Own L0 backend | Gaarth | Siddhant | v3 |
| Verification | Siddhant | Gaarth | v1–v3 |
| LLM layer | Siddhant | Gaarth | v2–v3 |
| Interop and CLI | Gaarth | Siddhant | v1–v3 |
| Reports and certificates | Siddhant | Gaarth | v1–v3 |
| Review TUI | Gaarth | Siddhant | v2 |
| Web review | Siddhant | Gaarth | v3 |
| Infra and docs | Gaarth in v1, Siddhant in v3 | the other person | all |
| C++ S1–S2 | Gaarth | Siddhant | v3 |
| C++ S3 and S4 detector | Siddhant | Gaarth | v3 |

The TUI is Gaarth's so Siddhant's v2 points stay on analysis, the model, and the calibrator. Certificates stay with Siddhant. That split is why the point tables match.

### 6.3 Points

1 point = 1 person-week at 18 hours. Points are the plan, not a timesheet category for interruptions. A week of illness is calendar slip, not a point transfer, unless the retro chooses to move a milestone.

| Version | Gaarth | Siddhant | Gap |
|---|---|---|---|
| v1 | 20 | 21 | 4.8% |
| v2 | 20 | 20 | 0% |
| v3 | 26 | 24 | 7.7% |
| Total | 66 | 65 | 1.5% |

Before this decision the totals were 20/20, 20/20, 22/22, and 62/62. The check `|G-S| / max(G,S) <= 0.10` still holds. v1 moved one analysis week onto Siddhant. v3 added M3.0 (Gaarth 4, Siddhant 2).

Where the old M1.5 emitter weeks went:

| Bucket | Before | After |
|---|---|---|
| Write an emitter from the IR | about 3 of M1.5's 4 points | 0 in v1. That work is M3.0 |
| `L0Engine` and the subprocess | the remaining point, then a trait around our emitter | 1 point inside M1.5 |
| Source mapping | not separately estimated | 2 points inside M1.5 |
| L1 | M1.7 Gaarth 3 | M1.7 Gaarth 4 |
| Analysis on mapped IR | M1.4 Siddhant 5 | M1.4 Siddhant 6 |
| Verification | M1.6 Siddhant 5 | M1.6 Siddhant 5. Retargeted at `L0Engine` output. No added point |

The 10% rule is met on the plan. The check is `|G-S| / max(G,S) <= 0.10` per version and overall.

v1 composition, points:

| Milestone | Gaarth | Siddhant |
|---|---|---|
| M1.1 | 4 | 4 |
| M1.2 | 3 | 0 |
| M1.3 | 5 | 2 |
| M1.4 | 0 | 6 |
| M1.5 | 3 | 0 |
| M1.6 | 0 | 5 |
| M1.7 | 4 | 3 |
| M1.8 | 1 | 1 |
| Total | 20 | 21 |

v2 composition:

| Milestone | Gaarth | Siddhant |
|---|---|---|
| M2.1 | 5 | 0 |
| M2.2 | 0 | 5 |
| M2.3 | 5 | 0 |
| M2.4 | 0 | 4 |
| M2.5 | 0 | 4 |
| M2.6 | 0 | 5 |
| M2.7 | 6 | 2 |
| M2.8 | 4 | 0 |
| Total | 20 | 20 |

v3 composition:

| Milestone | Gaarth | Siddhant |
|---|---|---|
| M3.0 | 4 | 2 |
| M3.1 | 4 | 1 |
| M3.2 | 4 | 0 |
| M3.3 | 0 | 5 |
| M3.4 | 3 | 3 |
| M3.5 | 4 | 5 |
| M3.6 | 5 | 5 |
| M3.7 | 0 | 3 |
| M3.8 | 2 | 0 |
| Total | 26 | 24 |

A zero means that person is reviewer only. Review effort is inside their non-zero milestones in the same weeks, not a hidden tax that breaks the total.

## 7. Dependency graph and critical path

```mermaid
flowchart TD
  M11[M1.1 skeleton]
  M12[M1.2 ingest]
  M13[M1.3 frontend and IR]
  M14[M1.4 analysis]
  M15[M1.5 L0Engine]
  M16[M1.6 verify]
  M17[M1.7 L1 reports shims]
  M18[M1.8 corpus]
  B1[v1 buffer]
  M21[M2.1 macros]
  M22[M2.2 analysis]
  M23[M2.3 interfaces and L1]
  M24[M2.4 LLM]
  M25[M2.5 L2]
  M26[M2.6 calibrator]
  M27[M2.7 TUI and certificates]
  M28[M2.8 CI and drift]
  B2[v2 buffer]
  M30[M3.0 own L0]
  M31[M3.1 C++ S1]
  M32[M3.2 C++ S2]
  M33[M3.3 C++ S3 and S4]
  M34[M3.4 embedded and plugins]
  M35[M3.5 web and workers]
  M36[M3.6 scale and proofs]
  M37[M3.7 compliance]
  M38[M3.8 airgap]
  B3[v3 buffer]
  M11 --> M12
  M11 --> M13
  M13 --> M14
  M13 --> M15
  M15 --> M16
  M14 --> M17
  M16 --> M17
  M17 --> M18
  M18 --> B1
  B1 --> M21
  B1 --> M22
  M21 --> M23
  M22 --> M23
  M22 --> M24
  M23 --> M25
  M24 --> M25
  M25 --> M26
  M26 --> M27
  M27 --> M28
  M28 --> B2
  B2 --> M30
  M30 --> M31
  M31 --> M32
  M32 --> M33
  M32 --> M34
  M27 --> M35
  B2 --> M36
  M33 --> M37
  M36 --> M37
  M35 --> M38
  M37 --> B3
  M38 --> B3
```

Critical path, the longest chain of work that is not parallel:

- v1: M1.1, M1.3, M1.5, M1.6, M1.7, M1.8. Gaarth's sequence is M1.1 (4) + M1.2 (3) + M1.3 (5) + M1.5 (3) + M1.7 (4) + M1.8 (1) = 20 weeks. Siddhant's sequence is M1.1 (4) + M1.3 schema (2) + M1.4 (6) + M1.6 (5) + M1.7 (3) + M1.8 (1) = 21 weeks. The clock is 21 weeks. Gaarth has one review week before the shared M1.8. See section 8.
- v2: Gaarth's sequence is M2.1 (5) + M2.3 (5) + M2.7 (6) + M2.8 (4) = 20 weeks. Siddhant's M2.2, M2.4, M2.5, M2.6, and the certificate half of M2.7 fit beside it. The join that cannot move is M2.5, which needs both M2.3 and M2.4. If M2.4 slips, M2.5 and M2.6 slip, and the buffer is the only slack.
- v3: M3.0, M3.1, M3.2, M3.3. Own L0 before S1 before S2 before S3. Gaarth's full sequence is M3.0 (4) + M3.1 (4) + M3.2 (4) + M3.4 (3) + M3.5 (4) + M3.6 (5) + M3.8 (2) = 26 weeks. Siddhant's M3.3 runs after M3.2, in parallel with Gaarth's M3.4 and M3.5. The chain that must not be delayed is M3.0 before S1 before S2 before S3.

What runs in parallel:

- After the IR schema is frozen in M1.3, Siddhant analyses fixtures while Gaarth finishes the shim and then L0.
- M1.6's harness is built on fixtures during M1.5.
- M2.1 and M2.2 run together at the start of v2.
- M2.7's TUI starts from fixture records before M2.6 finishes. The certificate half waits for M2.6.
- In v3, plugins (Siddhant, M3.4) can start once v2's internal traits exist, while Gaarth is still on S2. The web console and the scale work share no code with S3 and run beside it after their own dependencies.

## 8. Timeline

Dates are not calendar dates. Week 1 of each version is the first week that version's work starts, after the previous buffer. A week is one calendar week in which both people do their assumed hours.

Buffer is the last block of each version. Allowed uses: fixing a failed acceptance check, a spike that produced a result but left cleanup, illness, and review debt. Not allowed: a new requirement id, a new crate "while we are here", or starting the next version.

### v1 weeks

| Weeks | Gaarth | Siddhant | Note |
|---|---|---|---|
| 1–4 | M1.1 | M1.1 | Spikes end inside this block |
| 5–7 | M1.2 | M1.3 schema, then M1.4 starts | Schema frozen before week 7 ends |
| 8–12 | M1.3 shim | M1.4 | |
| 13–15 | M1.5 adapter and mapping | M1.6 | Harness already started on fixtures |
| 16–17 | M1.7 ladder and CLI | M1.6 | M1.6 is five weeks, 13–17 |
| 18–19 | M1.7 | M1.7 records and report | Gaarth's fourth L1 week is 19 |
| 20 | review | M1.7 | Gaarth's slack. Not a new milestone |
| 21 | M1.8 | M1.8 | |
| 22–26 | buffer | buffer | 5 weeks, 24% of the 21-week clock. No new ids |

### v2 weeks

| Weeks | Gaarth | Siddhant | Note |
|---|---|---|---|
| 1–5 | M2.1 | M2.2 | Parallel |
| 6–10 | M2.3 | M2.4, then M2.5 starts | Join at M2.5 |
| 11–14 | M2.7 TUI starts | M2.5 then M2.6 | |
| 15–18 | M2.7 | M2.6 | Certificates wait on M2.6 |
| 19–20 | M2.8 | M2.7 certificates | |
| 21–25 | buffer | buffer | 5 weeks, 25% of 20 |

Week 19–20 is tight for M2.8 (4 points) if M2.7 consumed weeks 11–18 (8 weeks for 6 points). The table is the calendar intent: M2.7's 6 points are about 6 of Gaarth's weeks spread across weeks 11–18, and M2.8 occupies 19–22 if it needs 4 weeks. That would push 2 weeks into the buffer. That is what the buffer is for. If M2.8 starts in week 17 because the TUI is usable, the buffer stays intact. The plan does not pretend both are free.

### v3 weeks

| Weeks | Gaarth | Siddhant | Note |
|---|---|---|---|
| 1–4 | M3.0 own L0 | M3.0 parity (2 points) | C2Rust stays installed |
| 5–8 | M3.1 | M3.1 support | S1 uses the in-tree backend |
| 9–12 | M3.2 | M3.4 plugins can start | S2 is still on the critical path |
| 13–17 | M3.4 then M3.5 starts | M3.3 | S3 after S2 |
| 18–21 | M3.5 workers | M3.5 web | |
| 22–26 | M3.6 store and L1 | M3.6 proofs | |
| 27–28 | M3.8 | M3.7 | M3.8 is 2 points |
| 29–33 | buffer | buffer | 7 weeks, 27% of 26 work weeks. No new ids |

Nominal v3 length is 33 weeks. The range is 30–38 if the hour assumption or the C++ chain moves.

```mermaid
gantt
  title v1 work and buffer
  dateFormat YYYY-MM-DD
  axisFormat %U
  section Gaarth
  M1.1           :g11, 2026-01-05, 4w
  M1.2           :g12, after g11, 3w
  M1.3           :g13, after g12, 5w
  M1.5           :g15, after g13, 3w
  M1.7           :g17, after g15, 4w
  M1.8           :g18, after g17, 1w
  Review slack   :g1s, after g18, 1w
  Buffer         :g1b, after g1s, 5w
  section Siddhant
  M1.1           :s11, 2026-01-05, 4w
  M1.3schema     :s13, after s11, 2w
  M1.4           :s14, after s13, 6w
  M1.6           :s16, after s14, 5w
  M1.7           :s17, after s16, 3w
  M1.8           :s18, after s17, 1w
  Buffer         :s1b, after s18, 5w
```

The Gantt dates are a shape, not a start date. 5 January 2026 is only an anchor so the renderer has a calendar. The project start is whenever M1.1 actually starts. `[ASSUMPTION]` the anchor is not a commitment.

v2 and v3 follow the tables above. A second Gantt with another fake anchor would not add information.

Total nominal calendar: 26 + 25 + 33 = 84 weeks, about 19 months, at 18 hours per person per week. At 15 hours, scale by 18/15, about 101 weeks. At 20 hours, scale by 18/20, about 76 weeks. The point totals do not change with the hour assumption. They did change with this decision: 66 and 65, from 62 and 62.


## 9. Traceability matrix

Every PRD requirement id appears once. "deferred" means it is out of v1, v2, and v3. The note column is empty when the milestone name is enough.

| ID | Version | Milestone | Note |
|---|---|---|---|
| DATA-001 | v1 | M1.3 |  |
| DATA-002 | v2 | M2.2 |  |
| DATA-003 | v1 | M1.7 |  |
| DATA-004 | v1 | M1.7 |  |
| FR-ANA-001 | v2 | M2.2 | Points-to is v2. The 1M-LOC clause is a v2 exit check. A miss is recorded here. The id is not moved. |
| FR-ANA-002 | v1 | M1.4 |  |
| FR-ANA-003 | v2 | M2.2 | v1 may emit ownership evidence inside FR-ANA-002 and FR-ANA-005. The 85% and 95% gold-set targets are this v2 id. |
| FR-ANA-004 | v1 | M1.4 |  |
| FR-ANA-005 | v1 | M1.4 |  |
| FR-ANA-006 | v2 | M2.2 |  |
| FR-ANA-007 | v2 | M2.2 |  |
| FR-ANA-008 | v2 | M2.2 |  |
| FR-ANA-009 | v2 | M2.2 |  |
| FR-ANA-010 | v2 | M2.2 |  |
| FR-ANA-011 | v1 | M1.4 |  |
| FR-ANA-012 | v1 | M1.6 |  |
| FR-ANA-013 | v2 | M2.2 |  |
| FR-ANA-014 | v2 | M2.2 |  |
| FR-ANA-015 | v2 | M2.2 |  |
| FR-ANA-016 | v2 | M2.2 |  |
| FR-ANA-017 | v1 | M1.4 |  |
| FR-ANA-018 | v1 | M1.4 |  |
| FR-ANA-019 | v2 | M2.2 |  |
| FR-CI-001 | v2 | M2.8 |  |
| FR-CI-002 | v2 | M2.8 |  |
| FR-CI-003 | v2 | M2.8 |  |
| FR-CI-004 | v3 | M3.5 |  |
| FR-CI-005 | v3 | M3.5 |  |
| FR-CI-006 | v3 | M3.5 |  |
| FR-CLI-001 | v1 | M1.7 |  |
| FR-CLI-002 | v1 | M1.7 |  |
| FR-CLI-003 | v1 | M1.7 |  |
| FR-CLI-004 | v3 | M3.7 |  |
| FR-CLI-005 | v1 | M1.2 |  |
| FR-CNF-001 | v1 | M1.7 |  |
| FR-CNF-002 | v1 | M1.7 |  |
| FR-CNF-003 | v2 | M2.6 |  |
| FR-CNF-004 | v2 | M2.6 |  |
| FR-CNF-005 | v2 | M2.6 |  |
| FR-CNF-006 | v1 | M1.7 |  |
| FR-CNF-007 | v1 | M1.7 |  |
| FR-CNF-008 | v2 | M2.7 |  |
| FR-CNF-009 | v2 | M2.6 |  |
| FR-CNF-010 | v1 | M1.7 |  |
| FR-CNF-011 | v1 | M1.7 |  |
| FR-CNF-012 | v2 | M2.7 |  |
| FR-CNF-013 | v3 | M3.7 |  |
| FR-CPP-001 | v3 | M3.1 |  |
| FR-CPP-002 | v3 | M3.2 |  |
| FR-CPP-003 | v3 | M3.3 |  |
| FR-CPP-004 | v3 | M3.3 |  |
| FR-CPP-005 | v3 | M3.2 |  |
| FR-CPP-006 | v3 | M3.2 |  |
| FR-CPP-007 | v3 | M3.1 |  |
| FR-CPP-008 | v3 | M3.3 |  |
| FR-CPP-009 | v3 | M3.3 |  |
| FR-CPP-010 | v3 | M3.3 |  |
| FR-EMB-001 | v3 | M3.4 |  |
| FR-EMB-002 | v3 | M3.4 |  |
| FR-EMB-003 | v3 | M3.4 |  |
| FR-EMB-004 | v3 | M3.4 |  |
| FR-EMB-005 | v3 | M3.4 |  |
| FR-FE-001 | v1 | M1.3 | 98% TU ingest is required on A-B for v1. Tier C is measured again in v2. The id stays here. |
| FR-FE-002 | v1 | M1.3 |  |
| FR-FE-003 | v1 | M1.3 | Clang provenance map. C2Rust drops macros (v0.22.1 known-limitations). M2.1 consumes this map and does not re-own the id. |
| FR-FE-004 | v2 | M2.1 | Classification and reconstruction sit on top of the C2Rust wrap, using the v1 provenance map. |
| FR-FE-005 | v2 | M2.1 | Config splitting feeds one compile database per configuration into `L0Engine`. |
| FR-FE-006 | v2 | M2.1 | Reconstruction or flagged expansion. C2Rust does not do this at the pin. |
| FR-FE-007 | v1 | M1.3 |  |
| FR-FE-008 | v2 | M2.1 |  |
| FR-FE-009 | deferred | none | Deferred. P3 index only. The PRD forbids using it as a semantic source. No version demo needs it. |
| FR-FE-010 | v2 | M2.1 |  |
| FR-ING-001 | v1 | M1.2 |  |
| FR-ING-002 | v1 | M1.2 |  |
| FR-ING-003 | v1 | M1.2 |  |
| FR-ING-004 | v1 | M1.2 |  |
| FR-ING-005 | v1 | M1.2 |  |
| FR-ING-006 | v1 | M1.2 |  |
| FR-ING-007 | v1 | M1.2 |  |
| FR-ING-008 | v1 | M1.2 |  |
| FR-ING-009 | v3 | M3.4 |  |
| FR-ING-010 | v1 | M1.2 |  |
| FR-INP-001 | v1 | M1.7 |  |
| FR-INP-002 | v1 | M1.7 |  |
| FR-INP-003 | v1 | M1.7 |  |
| FR-INP-004 | v3 | M3.5 |  |
| FR-INP-005 | v2 | M2.8 |  |
| FR-INP-006 | v1 | M1.7 |  |
| FR-INP-007 | v1 | M1.7 |  |
| FR-INP-008 | v2 | M2.8 |  |
| FR-INP-009 | v2 | M2.8 |  |
| FR-INP-010 | v3 | M3.8 |  |
| FR-INT-001 | v1 | M1.5 |  |
| FR-INT-002 | v2 | M2.3 |  |
| FR-INT-003 | v1 | M1.7 |  |
| FR-INT-004 | v1 | M1.7 |  |
| FR-INT-005 | v2 | M2.3 |  |
| FR-INT-006 | v2 | M2.7 |  |
| FR-INT-007 | v2 | M2.7 |  |
| FR-IR-001 | v1 | M1.3 |  |
| FR-IR-002 | v1 | M1.3 |  |
| FR-IR-003 | v1 | M1.3 |  |
| FR-IR-004 | v1 | M1.3 |  |
| FR-IR-005 | v2 | M2.2 |  |
| FR-IR-006 | v2 | M2.2 |  |
| FR-IR-007 | v2 | M2.2 |  |
| FR-IR-008 | v1 | M1.3 |  |
| FR-IR-009 | v3 | M3.6 |  |
| FR-L0-001 | v1 | M1.5 | Met by the C2Rust backend. v1 exit is Tier A at least 99% and Tier B at least 95%. Tier C at least 85% is measured in v2 against this same id. M3.0 re-measures it and does not take the id. |
| FR-L0-002 | v1 | M1.5 | C2Rust output plus our check. The id stays here. |
| FR-L0-003 | v1 | M1.5 |  |
| FR-L0-004 | v1 | M1.5 | The pin likely will not translate setjmp/longjmp. The adapter flags them. |
| FR-L0-005 | v1 | M1.5 |  |
| FR-L0-006 | v1 | M1.5 | Firm in v1: `L0Engine`, v1 backend is C2Rust, not a fork. Own backend is M3.0, same trait, not a second row. Published plugins stay FR-PLG-001 in v3. |
| FR-L1-001 | v1 | M1.7 |  |
| FR-L1-002 | v1 | M1.7 |  |
| FR-L1-003 | v1 | M1.7 |  |
| FR-L1-004 | v2 | M2.3 |  |
| FR-L1-005 | v2 | M2.3 |  |
| FR-L1-006 | v2 | M2.3 |  |
| FR-L1-007 | v2 | M2.3 |  |
| FR-L1-008 | v2 | M2.3 |  |
| FR-L1-009 | v2 | M2.3 |  |
| FR-L1-010 | v3 | M3.6 | P2. Depends on cyclic-structure analysis, which is v2. The rewrite is v3. |
| FR-L1-011 | v3 | M3.6 | P2. Depends on function-pointer analysis, which is v2. The rewrite is v3. |
| FR-L1-012 | v1 | M1.7 |  |
| FR-L1-100 | v1 | M1.7 |  |
| FR-L1-101 | v1 | M1.7 |  |
| FR-L1-102 | v2 | M2.3 |  |
| FR-L1-103 | v1 | M1.7 |  |
| FR-L2-001 | v2 | M2.5 |  |
| FR-L2-002 | v2 | M2.4 |  |
| FR-L2-003 | v2 | M2.5 |  |
| FR-L2-004 | v2 | M2.5 |  |
| FR-L2-005 | v2 | M2.5 |  |
| FR-L2-006 | v2 | M2.7 |  |
| FR-L2-007 | v2 | M2.5 |  |
| FR-LLM-001 | v2 | M2.4 | v1 makes no model calls. A provider interface before the verifier exists would invert the product rule. |
| FR-LLM-002 | v2 | M2.4 |  |
| FR-LLM-003 | v2 | M2.4 |  |
| FR-LLM-004 | v2 | M2.4 |  |
| FR-LLM-005 | v2 | M2.4 |  |
| FR-LLM-006 | v2 | M2.4 |  |
| FR-LLM-007 | v2 | M2.4 |  |
| FR-LLM-008 | v2 | M2.4 |  |
| FR-LLM-009 | v2 | M2.5 |  |
| FR-LLM-010 | v2 | M2.4 |  |
| FR-LLM-011 | v2 | M2.4 |  |
| FR-LLM-012 | v2 | M2.4 |  |
| FR-LLM-013 | v2 | M2.6 |  |
| FR-LLM-014 | v2 | M2.7 |  |
| FR-LLM-015 | v2 | M2.5 |  |
| FR-OBS-001 | v1 | M1.7 |  |
| FR-OBS-002 | v2 | M2.4 |  |
| FR-OBS-003 | v3 | M3.5 |  |
| FR-OBS-004 | v2 | M2.4 |  |
| FR-OBS-005 | v2 | M2.6 |  |
| FR-OBS-006 | v3 | M3.8 |  |
| FR-PLG-001 | v3 | M3.4 |  |
| FR-PLG-002 | v3 | M3.4 |  |
| FR-PLG-003 | v3 | M3.4 |  |
| FR-PLG-004 | v3 | M3.4 |  |
| FR-PLN-001 | v1 | M1.7 |  |
| FR-PLN-002 | v1 | M1.7 |  |
| FR-PLN-003 | v1 | M1.7 |  |
| FR-PLN-004 | v2 | M2.6 |  |
| FR-PLN-005 | v2 | M2.8 |  |
| FR-PLN-006 | v1 | M1.7 |  |
| FR-PLN-007 | v2 | M2.8 |  |
| FR-PLN-008 | v2 | M2.8 |  |
| FR-REV-001 | v2 | M2.7 |  |
| FR-REV-002 | v2 | M2.7 |  |
| FR-REV-003 | v2 | M2.7 |  |
| FR-REV-004 | v2 | M2.7 |  |
| FR-REV-005 | v2 | M2.7 |  |
| FR-REV-006 | v3 | M3.5 |  |
| FR-REV-007 | v3 | M3.5 |  |
| FR-REV-008 | v3 | M3.5 | v2 ships the TUI under FR-REV-001 through FR-REV-005. This id is TUI plus web parity. The P3 VS Code clause is not a v3 exit check. |
| FR-REV-009 | v2 | M2.7 |  |
| FR-REV-010 | v3 | M3.5 |  |
| FR-RPT-001 | v1 | M1.7 |  |
| FR-RPT-002 | v1 | M1.7 |  |
| FR-RPT-003 | v1 | M1.7 |  |
| FR-RPT-004 | v2 | M2.7 |  |
| FR-RPT-005 | v2 | M2.7 |  |
| FR-RPT-006 | v3 | M3.7 |  |
| FR-RPT-007 | v3 | M3.5 |  |
| FR-RPT-008 | v2 | M2.7 |  |
| FR-RPT-009 | v1 | M1.7 |  |
| FR-RUL-001 | v2 | M2.7 |  |
| FR-RUL-002 | v2 | M2.7 |  |
| FR-RUL-003 | v2 | M2.7 |  |
| FR-RUL-004 | v3 | M3.5 |  |
| FR-RUL-005 | deferred | none | Deferred. P3 cross-project rules. Privacy risk. Single-repo rules are FR-RUL-001 through FR-RUL-003. |
| FR-SEC-001 | v2 | M2.4 |  |
| FR-SEC-002 | v1 | M1.1 |  |
| FR-SEC-003 | v2 | M2.4 |  |
| FR-SEC-004 | v2 | M2.4 |  |
| FR-SEC-005 | v2 | M2.8 |  |
| FR-SEC-006 | v3 | M3.8 |  |
| FR-SEC-007 | v2 | M2.4 |  |
| FR-SEC-008 | v3 | M3.8 |  |
| FR-SEC-009 | v1 | M1.6 |  |
| FR-SEC-010 | v2 | M2.4 |  |
| FR-SEC-011 | v3 | M3.7 |  |
| FR-VER-001 | v1 | M1.6 |  |
| FR-VER-002 | v1 | M1.6 |  |
| FR-VER-003 | v1 | M1.6 |  |
| FR-VER-004 | v2 | M2.6 |  |
| FR-VER-005 | v1 | M1.6 |  |
| FR-VER-006 | v1 | M1.6 |  |
| FR-VER-007 | v2 | M2.6 |  |
| FR-VER-008 | v3 | M3.6 |  |
| FR-VER-009 | v2 | M2.6 |  |
| FR-VER-010 | v3 | M3.4 |  |
| FR-VER-011 | v2 | M2.6 |  |
| FR-VER-012 | v2 | M2.6 |  |
| FR-VER-013 | v1 | M1.6 |  |
| FR-VER-014 | v2 | M2.6 |  |
| FR-VER-015 | v3 | M3.5 |  |
| FR-VER-016 | v3 | M3.4 |  |
| FR-VER-017 | v3 | M3.4 |  |
| FR-VER-018 | v2 | M2.6 |  |
| NFR-001 | v1 | M1.6 |  |
| NFR-002 | v2 | M2.4 |  |
| NFR-003 | v3 | M3.6 | The 100k-LOC and incremental numbers are v3 gates. v2 measures FR-FE-008 on Tier C, which is a different id. |
| NFR-004 | v3 | M3.6 |  |
| NFR-005 | v2 | M2.6 |  |
| NFR-006 | v3 | M3.6 |  |
| NFR-007 | v1 | M1.3 |  |
| NFR-008 | v1 | M1.8 |  |
| NFR-009 | v2 | M2.8 | v1 reference is Linux x86-64. This id closes when Linux aarch64, macOS, and Windows via WSL are demonstrated. Native Windows is not scheduled. |
| NFR-010 | v1 | M1.7 |  |
| NFR-011 | v1 | M1.7 |  |
| NFR-012 | v2 | M2.3 |  |
| NFR-013 | v2 | M2.8 |  |
| NFR-014 | v1 | M1.1 |  |
| NFR-015 | v3 | M3.5 | v1 CLI uses a colour-blind-safe palette as a hygiene rule. This id closes when the web console meets WCAG AA. |
| NFR-016 | v1 | M1.3 |  |

Matrix count: 239. Deferred: 2.

## 10. Risk register

PRD risks keep their order as R-01 through R-17. Execution risks start at R-18. Likelihood and impact use the PRD words where the PRD stated them. Trigger is the observable that makes the owner act. Review is monthly, inside the retro.

| ID | Risk | L | I | Mitigation | Trigger | Owner |
|---|---|---|---|---|---|---|
| R-01 | Silent semantic bugs (PRD R1) | High | Critical | Layered checks, held-out set, mutation of the migration, mandatory "not verified" section | Any accepted function later fails a held-out oracle | Siddhant |
| R-02 | Research systems translate better (PRD R2) | High | High | Win on records, coexistence, and certificates. C2Rust is the v1 engine and stays the baseline. We do not claim a better transpile | A direct C2Rust run beats the wrap on compile rate or test rate, or a later system beats both and the release text pretends otherwise | Gaarth |
| R-03 | Source UB makes equivalence undefined (PRD R3) | High | High | UB census, behaviour contract, user-chosen wrap or trap (D-07) | A divergence is argued to be UB with no sanitizer note | Siddhant |
| R-04 | Legacy code has no tests (PRD R4) | High | High | v1 corpus requires a test command. Generated tests arrive in v2 and must kill a mutant | A corpus PR adds a project with no run command | Gaarth |
| R-05 | C++ scope explosion (PRD R5) | High | High | S1 before S2 before S3. Refusal is a valid result | S1 compile rate under 70% at week 3 of M3.1 | Gaarth |
| R-06 | Cost per KLOC too high (PRD R6) | Medium | High | No model in v1. v2 budgets (A-08), cache, routing | Forecast for the next eval exceeds A-08 | Siddhant |
| R-07 | Calibration does not generalise (PRD R7) | Medium | High | Per-project recalibration. Tier cap. Kill signal at ECE 0.10 | ECE under 0.05 on Tier A and at or above 0.15 on Tier C | Siddhant |
| R-08 | Whole-program analysis does not scale (PRD R8) | Medium | Medium | v1 is not whole-program. Degrade precision, do not crash (NFR-006, v3) | A Tier B analysis OOMs | Siddhant |
| R-09 | Customers cannot send code to a hosted model (PRD R9) | Medium | High | v1 is local. v2 local provider. v3 air-gapped image | A design partner requires offline before M2.5 | Siddhant |
| R-10 | Build-system diversity (PRD R10) | High | Medium | `compile_commands.json` first. CMake and Make are the v1 bar. Other systems stay inside FR-ING-002 | No Bazel reference by week 2 of M1.2 | Gaarth |
| R-11 | Model upgrades change outputs (PRD R11) | Medium | Medium | Pin ids in config. Cache key includes the id. Re-run the eval on a pin change | A provider changes a pinned id's behaviour | Siddhant |
| R-12 | Generated tests pass trivially (PRD R12) | Medium | High | FR-LLM-013: a test that kills no mutant is dropped | Mutation score of a generated test is zero and it was kept | Siddhant |
| R-13 | Licence of generated code (PRD R13) | Medium | Medium | Provenance log. FR-SEC-011 in v3. Corpus entries need a recorded licence in M1.8 | A corpus entry has no licence note | Gaarth |
| R-14 | Founder bandwidth (PRD R14) | High | High | Two people, points, buffer, no new ids in buffer. The PRD assumed a solo founder. This plan assumes two. The risk remains if one person stops | One person misses two weekly syncs | Both |
| R-15 | Over-claiming "provably safe" (PRD R15) | Medium | High | D-06. Release text may say "verified" only after the v2 kill-rate gate | The word "verified" appears in a v1 note or README | Gaarth |
| R-16 | Prompt injection via comments (PRD R16) | Low-Med | High | Source is data. Red-team fixture in M2.4 | The fixture fails | Siddhant |
| R-17 | Output slower than C (PRD R17) | Medium | Medium | FR-VER-009 alerts above 10%. Do not block L1 on speed in v1 | Demo module over 1.10× and the report hides it | Siddhant |
| R-18 | Learning curve on Clang and dataflow | High | High | Spikes capped at one week. Ranges already include about 1.5× on that work. `[ASSUMPTION]` | A spike has no written answer on day 5 | Gaarth for Clang, Siddhant for analysis |
| R-19 | Bus factor of one | High | High | Secondary owner on every workstream. Contracts written first. The other person can cut a release | A subsystem has an uncommitted design only one person understands, found at retro | Both |
| R-20 | Scope creep | High | High | An id moves only by ADR that names the id it displaces. Buffer rejects new ids | A PR implements an id from a later version | The reviewer |
| R-21 | Model spend | Medium | High | A-08 cap. Hard stop in FR-LLM-012 | Ledger shows the cap crossed | Siddhant |
| R-22 | Toolchain churn (LLVM, rustc) | High | Medium | Pins. Bump by ADR at a version boundary, or sooner for a miscompile fix | CI breaks because `ubuntu-latest` or a point release moved | Gaarth |
| R-23 | Burnout at 18 hours of focused work plus a job | Medium | High | `[ASSUMPTION]` both people have other work. The weekly sync may cancel a milestone's stretch goal. It may not add one | Either person reports the hours are not sustainable for two weeks | Both |
| R-24 | The guidance band was shorter than this plan | High | Medium | The bands in section 3 are the commitment. The 16–22 week figures are not | Someone schedules a public date off the guidance band | Gaarth |
| R-25 | Bundled SQLite notice is not on the allowlist | Low | High | M1.1 reads the notice before more store code. `[UNVERIFIED]` until then | The notice is copyleft or field-restricted | Siddhant |
| R-26 | AFL++ or another AGPL tool gets linked | Low | High | `cargo deny` bans AGPL. AFL++ is external-only | A PR vendors AFL++ or links it | Gaarth |
| R-27 | C2Rust output cannot be mapped to original C lines | High | High | SP-09 sample. `src_loc` is line:col on items only, verified at v0.22.1. File path and preprocessed-versus-original are `[UNVERIFIED]` until the sample. v1 exit is 95% `[ASSUMPTION]` | Sample under 80%, or v1 exit under 95% after two buffer weeks | Gaarth |
| R-28 | C2Rust upstream stalls or breaks on a newer LLVM | Medium | High | Pin commit `e9ccd715`. Master moved on 11 December 2026; that is activity, not a reason to float. Re-check at SP-09 and at the v2 exit | The pinned commit does not build, or no commit on master for six months at a version exit | Gaarth |
| R-29 | LLVM version conflict between C2Rust and our frontend | Medium | High | OD-09. Shim stays on 23.1.7. A second LLVM is allowed only for the C2Rust image layer | SP-09 cannot link the pin against the 23.1.7 tarball | Gaarth |
| R-30 | Licence or notice compliance error | Medium | High | M1.1 copies the tag's `LICENSE`, writes `NOTICE`, and runs `cargo deny` plus `cargo about` on that checkout. No endorsement sentence | A release note thanks Galois or Immunant for endorsing Oxidise, or the copied licence is not from `e9ccd715` | Gaarth |
| R-31 | C2Rust output shapes leak into the IR | Medium | High | `L0Engine` returns our types. Review blocks a PR that names a C2Rust AST type in `oxidise-ir` | A PR adds a C2Rust type to the IR schema | Siddhant |

## 11. Research spikes

Each spike is at most five working days for one person. The day-5 note is the deliverable: the question, the result, and the decision. A spike that wants a sixth day stops and the recommendation in TECH_STACK.md stands.

SP-07 is unused. SP-09 is the next id after SP-08. Its row sits beside SP-03 because it takes that week.

| ID | Question | Method | Success | Unblocks | When | Owner |
|---|---|---|---|---|---|---|
| SP-01 | Can we build `oxidise-clang-shim` against the LLVM 23.1.7 tarball inside a pinned devcontainer? | Unpack the official tarball, configure CMake, link one LibTooling binary, record checksum, Docker version, CMake version, image digest, and the `-std=` flag | A shim binary prints its protocol version and exits 0 | Toolchain pin, M1.1, sanitizer flag spellings | M1.1, week 1 | Gaarth |
| SP-02 | Can that shim emit a CFG and a macro expansion chain for one fixture function? | One C file with a branch and a function-like macro. Compare the JSON to the source by hand | Every basic block and the macro chain are present, or the gap is a named Clang API we will not get | Shim protocol v1, FR-FE-001, FR-FE-003 | M1.1, week 2 | Gaarth |
| SP-03 | Closed as an engine choice by D-14. Do not run it | The two-file comparison is the start of SP-09, not a second week | A note that points at SP-09 | D-14 | Not scheduled | Gaarth |
| SP-09 | Is C2Rust v0.22.1 good enough as the v1 L0 engine? | Translate about 10 small C projects. Record compile rate, ported-test pass rate, unsafe density, runtime ratio, and source-mapping accuracy. Try the build against LLVM 23.1.7. The 14 December 2026 clone audit below already records the pin, the toolchain file, the CI Clang versions, the licence text, and maintenance. It does not replace this spike. Do not edit the checkout | The go line below. A no-go is a written fallback, not a sixth day | D-14, OD-02, OD-09, OD-10, FR-L0-006 | M1.1, week 3, at most one week | Gaarth |
| SP-04 | Can `ascent` 0.8.1 express the seeded alias suite without dominating compile time? | One relation, the seeded cases, a note of compile time | Either the suite passes in a crate we would keep, or we keep the worklist | OD-03, FR-ANA-001 | First week of M2.2 | Siddhant |
| SP-05 | What compact binary codec, if any, passes the allowlist and a Tier A round trip? | Read crates.io that week. Measure size against JSON. If nothing qualifies, specify a length-prefixed format in an ADR | FR-IR-003's binary form has a name, a licence, and a passing round trip | OD-01 | M1.3, one week | Gaarth |
| SP-06 | Which local transport and which server binary meet FR-LLM-015 without a hard-coded model? | Licence check first. One Tier A prompt through loopback HTTP, network otherwise off | A documented command line and an eval note of the quality drop. No server is chosen if the licence fails | OD-04, FR-LLM-015 | M2.5, one week | Siddhant |
| SP-08 | What web UI can meet the three core review flows without a second language we will not maintain? | One-week prototype or a written rejection. No dependency merged during the spike | A decision recorded as an ADR, including "no web UI" if that is the result | OD-05, FR-REV-008 | Start of M3.5 | Siddhant |

SP-09 go and no-go lines. The set is about 10 small C projects. If M1.8 has not chosen them yet, the spike picks 10 small C files or libraries that week. `[ASSUMPTION]` that set stands in for Tier A. Thresholds are `[ASSUMPTION]` planning gates, not PRD section 12 numbers.

| Measure | Go | No-go | Conditional |
|---|---|---|---|
| Functions passing `cargo check` | at least 90% | under 70% | 70% to 90% |
| Ported tests, only where a C test command exists | at least 80% of tests that already pass as C | under 60% | 60% to 80% |
| Unsafe density | recorded, not a gate | not recorded | n/a |
| Runtime ratio | recorded. No single measured test over 3× C | any measured test over 3× C | no timing test: write "not measured", not a no-go |
| Source mapping, 50 functions by hand | at least 80% resolve to a file and line in the project tree | under 50% | 50% to 80% |

A project that emits no crate counts as 0% of its functions. A line that exists only in a preprocessed temporary is a mapping miss. Conditional results stay with the wrap and may spend at most two v1 buffer weeks. If those weeks do not cross the go line, the fallback fires.

Fallback: D-14 reverses for v1. M1.5 becomes an own emitter again (4 points). The extra L1 point returns to that work, so M1.7 Gaarth goes back from 4 to 3. The analysis point stays. Gaarth's chain grows by one week and that week is the first buffer week. If the emitter then misses the section 12 compile rates, the existing kill signal applies. v3 M3.0 still exists for C++ and starts from the v1 emitter if this fallback ran. The fallback does not fork C2Rust.

Facts read 14 December 2026 from a local clone of `https://github.com/immunant/c2rust` at the pin. The clone is outside this repository. The same table is in TECH_STACK.md section 5.11. Decisions and estimates above are unchanged.

| Fact | Value | Source file and line | Commit | Date verified |
|---|---|---|---|---|
| Pin | Tag `v0.22.1`. Newest release tag that day. | `git rev-parse HEAD` after `git checkout v0.22.1` | `e9ccd715597f7d63e8635629f4450e040a230118` | 14 December 2026 |
| Tag date | Committer date 10 February 2026 | `git log -1 --format=%cI v0.22.1` | same | 14 December 2026 |
| Remote `HEAD` | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c`, committer date 11 December 2026. Not the pin. | `git ls-remote HEAD`, then `git log -1` of that SHA | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c` | 14 December 2026 |
| Toolchain file | `nightly-2022-08-08` plus `rustfmt`, `rustc-dev`, `rust-src`, `miri`, `rust-analyzer`. The file is `rust-toolchain.toml`. | `rust-toolchain.toml` lines 1–3 | `e9ccd715597f7d63e8635629f4450e040a230118` | 14 December 2026 |
| Workspace `rust-version` | `"1.65"`. Licence `BSD-3-Clause`. | Root `Cargo.toml` lines 31 and 35 | same | 14 December 2026 |
| Crate MSRV | `c2rust`, `c2rust-transpile`, and `c2rust-ast-exporter` do not set `rust-version`. | Each crate's `Cargo.toml` lines 1–11 | same | 14 December 2026 |
| CI Clang versions exercised | libclang 18 (`ubuntu-latest`), 15 (`ubuntu-22.04`), 17 (`macos-15`). Internal testsuite repeats 15 and 18. | `.github/workflows/ci.yml` lines 16–24; `.github/workflows/internal-testsuite.yml` lines 22–26 | same | 14 December 2026 |
| README LLVM sentence | "LLVM 7 or later". CI's exercised range is 15, 17, and 18. `build.rs` has no numeric minimum. | `README.md` line 54; `c2rust-ast-exporter/build.rs` lines 32–58 | same | 14 December 2026 |
| Stable `cargo install` | `[UNVERIFIED]`. README claims it (`README.md` lines 94–96 and 150–152). CI builds on the nightly toolchain file. Docker was not installed, so no container build ran. | `.github/workflows/ci.yml` lines 63–67 and 111–115 | same | 14 December 2026 |
| Refactor nightly | Required. `#![feature(rustc_private)]` and `extern crate rustc_driver`. | `c2rust-refactor/src/lib.rs` lines 6–25 | same | 14 December 2026 |
| Preprocessor | The README states the C preprocessor runs before translation. The exporter calls Clang `CommonOptionsParser`. | `README.md` lines 352–353; `c2rust-ast-exporter/src/AstExporter.cpp` lines 2970–2986 | same | 14 December 2026 |
| `LICENSE` at the pin | Three-clause BSD. Copyright 2017–2019 Galois, Inc. and Immunant, Inc. Third-party notice: `c2rust-ast-printer` only (Apache-2.0 and MIT). No walker line. No `NOTICE` file. | `LICENSE` lines 1–16 | same | 14 December 2026 |
| `LICENSE` at remote `HEAD` | Adds a MIT notice for copied AST walkers under `c2rust-refactor/src/ast_manip/fold/COPYRIGHT`. That file is not in the pin. | `git diff v0.22.1 2002a713 -- LICENSE` | both SHAs | 14 December 2026 |
| Maintenance | Last `HEAD` commit 11 December 2026. Last tag 10 February 2026. 428 commits on that `HEAD` in the six months before 14 December 2026. | `git log -1`, `git for-each-ref`, `git rev-list --count --since="6 months ago"` | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c` | 14 December 2026 |
| Build and sample transpile | `[UNVERIFIED]`. `docker` is not a command on this machine. | Shell error: `The term 'docker' is not recognized` | n/a | 14 December 2026 |
| Still on SP-09 | A successful `cargo build --release`, a transpile of one C file, `cargo install` on stable, a build against LLVM 23.1.7, `cargo deny`, `cargo about`, the source-mapping sample, and a `.cpp` rejection diagnostic. | Not in the clone audit | pin above | 14 December 2026 |

## 12. Repository hygiene and engineering standards

These are rules. A rule without an enforcement column is not done. Most land in M1.1. Guides land in the milestone named in the table.

### 12.1 Repository files

| Artifact | Rule | Enforced by | Milestone |
|---|---|---|---|
| README | States what Oxidise is, how to run the fixture, and the licence. Names C2Rust as a pinned subprocess with the tag and the copyright holders. Does not say Galois or Immunant endorse Oxidise. Includes the demo command once M1.1 has one | Reviewer rejects a README that lacks the fixture command after M1.1, or that implies endorsement. CI link-checks it from M1.8 | M1.1, demo updated at M1.8 |
| LICENSE | MIT and Apache-2.0, dual, user picks either. Apache-2.0 is included for the patent grant. MIT matches the Rust norm. BSD-3-Clause dependencies stay compatible. A single GPL licence is rejected because it conflicts with typical Rust crate use and with how we want LLVM's exception to sit beside our licence | Files exist. The reviewer checks the PR that adds them | M1.1, decision D-01 |
| CONTRIBUTING | How to open the devcontainer, how to run tests, PR size, review rule, and the AI protocol. States that C2Rust is a pinned subprocess, not a fork, and that its tree is not edited | Linked from README | M1.1 |
| CODE_OF_CONDUCT | Contributor Covenant. The exact revision is copied at M1.1 from the upstream text that week. `[UNVERIFIED]` revision number until that copy | File exists | M1.1 |
| GOVERNANCE | Two committers. Either may merge after the other's review. A tie means do not merge. Revisit at each version exit | File exists. Updated at v1, v2, and v3 exit | M1.1 |
| SECURITY | Where to report a vulnerability. No silent public issue for a security bug. Sandbox warning about the Docker socket | File exists | M1.1 |
| ARCHITECTURE | One page pointing at the tech stack and the v1 contracts, including `L0Engine`. States that C2Rust is a pinned subprocess and not a fork | Reviewer. Expanded at M1.3 when the schema exists | M1.1 skeleton, M1.3 |
| ROADMAP | Points at this plan's version table. Does not invent dates | Reviewer | M1.1 |
| CHANGELOG | Keep a Changelog. Every user-visible release has an entry | Release check in section 15. No generator is pinned. `[UNVERIFIED]` any changelog tool | M1.1 |
| NOTICE | Names C2Rust, the pinned commit, the BSD-3-Clause obligations, and the holders. No endorsement | Reviewer, against the copied licence | M1.1 |
| `third_party/licenses/` | A copy of the `LICENSE` file from commit `e9ccd715`, not from master | Reviewer diffs it against that commit | M1.1 |
| CODEOWNERS | Gaarth on `cpp/`, `crates/oxidise-l0`, and `crates/oxidise-ladder`. Siddhant on `crates/oxidise-analysis` and `crates/oxidise-verify`. Both on `docs/` | GitHub CODEOWNERS, plus the required review | M1.1 |
| Issue template | Asks for a corpus tier or a requirement id | File under `.github/ISSUE_TEMPLATE` | M1.1 |
| PR template | What, why, how verified, risks. Model-assisted: yes or no, and which parts | File under `.github` | M1.1 |
| Labels | `bug`, `corpus`, `good-first-issue`, `rule`, `spike`, `v1`, `v2`, `v3`, `blocked` | Written in CONTRIBUTING. Created on the host when the repo exists | M1.1 |
| ADRs | `docs/adr/NNNN-title.md` using PRD Appendix C | A contract change without an ADR fails review | M1.1 starts at ADR-001 |

### 12.2 Git

| Rule | Enforcement | Milestone |
|---|---|---|
| Trunk-based. Branches live days, not weeks | Reviewer asks for a split if a branch is open more than five working days without a reason in the PR | M1.1 |
| Conventional Commits (`feat`, `fix`, `docs`, `test`, `chore`, `refactor`) | Reviewer checks the squash title. No commit-message bot in v1 | M1.1 |
| Squash merge to `main` | GitHub setting, once the repo exists | M1.1 |
| `main` protected. Required review from the other person. Required status checks from TECH_STACK.md section 10 | GitHub ruleset | M1.1 |
| Signed commits recommended, not required | CONTRIBUTING. Release signing is FR-SEC-006 in v3 | M1.1 |
| PR size: prefer under 400 lines of production change, excluding fixtures and generated gold data. Over that, the author says why it cannot be split | Reviewer | M1.1 |

### 12.3 CI gates

| Gate | Enforcement | Milestone |
|---|---|---|
| rustfmt | Required check | M1.1 |
| clippy, warnings denied, on stable 1.100.1 | Required check | M1.1 |
| tests on MSRV 1.89 and on 1.100.1 | Required check | M1.1 |
| doc tests | Part of `cargo test` | M1.1 |
| `cargo deny` 0.22.3 | Required check on the workspace | M1.1 |
| C2Rust licence report | Required check: `cargo deny` and `cargo about` in a checkout of `e9ccd715`. `cargo-about` version `[UNVERIFIED]` until M1.1 pins it from crates.io. Report uploaded as an artifact. C2Rust is not a workspace dependency | M1.1 |
| `cargo audit` 0.23.0 | Required check | M1.1 |
| MSRV build | Required check | M1.1 |
| `cargo doc -D warnings` | Required check | M1.1 |
| mdBook 0.5.4 | Required once `docs/book` exists | M1.8 |
| lychee 0.24.2 on in-repo links | Required check | M1.1 |
| Spell check | Reviewer until `typos` is pinned from crates.io. Version `[UNVERIFIED]` until that pin. Then a required check | M1.1 |
| Coverage upload via cargo-llvm-cov 0.9.4 | Reported. A failing floor is set at M1.8 from the measured baseline, not invented now | M1.8 |
| Scorecard | Scheduled, and on release. Not on every PR | M1.8 |
| Release | Tag from `main` after required checks, with a changelog entry | First tag at v1 exit |

### 12.4 Code

| Rule | Enforcement | Milestone |
|---|---|---|
| Public Rust follows the Rust API guidelines | Reviewer, plus `cargo doc -D warnings` | M1.1 |
| Names match the crate. New abbreviations are not introduced | Reviewer | M1.1 |
| A function that needs two tests to explain it is two functions | Reviewer | M1.1 |
| No dead code, no trait with one caller, no empty crate for a later version | Clippy warnings denied, plus reviewer | M1.1 |
| No commented-out code | Reviewer | M1.1 |
| Comments say why | Reviewer | M1.1 |
| Libraries use `thiserror` 2.0.21. The binary and xtask may use `anyhow` 1.0.105. Libraries do not return `anyhow::Error` | Reviewer | M1.1 |
| No `unwrap` or `expect` outside tests unless the message states the invariant | Reviewer | M1.1 |
| No `TODO` without an issue link | Reviewer | M1.1 |
| Public items have rustdoc | `cargo doc -D warnings` | M1.1 |
| `unsafe` is isolated, states the invariant, and has a test | Reviewer | M1.1 |
| A stub returns an error that names the missing requirement id. It does not return success | Reviewer and a test | M1.1 |
| A test asserts an observable result | Reviewer | M1.1 |
| Property tests for codecs. Golden files for reports, stable order | Reviewer | M1.3 codecs, M1.7 reports |

### 12.5 Reviewability

Every change is readable by the person who did not write it. The PR template requires what, why, how verified, and risks. The reviewer blocks the merge if they cannot explain the change. Milestone: M1.1.

### 12.6 Guides

| Guide | Milestone | Owner |
|---|---|---|
| rustdoc on public items | M1.1 onward | Both, per crate |
| mdBook user and contributor guide, first chapter | M1.8 | Siddhant writes, Gaarth reviews |
| Architecture guide past the one-pager | M1.3 | Gaarth writes, Siddhant reviews |
| How to add an L1 rewrite rule | M1.7, updated in M2.3 | Gaarth |
| How to add a corpus project | M1.8 | Siddhant |

## 13. AI-assisted development protocol

Frontier models may write drafts. They do not own the change. This protocol is copied into CONTRIBUTING in M1.1. Both people enforce it.

1. The author writes the requirement id, the acceptance check, and at least one failing test or fixture before asking a model for an implementation. A docs-only change does not need a failing test.
2. Pull requests stay inside the size rule in section 12.2. A large generated drop is split or rejected.
3. The human who opens the PR can explain every line that merges. If they cannot, it does not merge.
4. No API, crate version, or compiler flag is copied from a model into the repo until the author has opened the upstream page. Until then it is `[UNVERIFIED]`.
5. Model output is untrusted until it compiles and the tests pass on the author's machine. CI is the second run.
6. The PR body says whether a model was used and which parts. A blank answer blocks the review.
7. A model does not get to weaken a test so that a change passes. That is a defect.
8. Secrets, unpublished corpus, and design-partner code do not go into a hosted prompt.
9. An ADR cites an experiment or an upstream page. It does not cite a model as the authority.
10. C2Rust is never edited. A model does not propose a patch inside a C2Rust checkout, a vendor directory, or a fork. A wrapper workaround or an upstream issue is the only response to a C2Rust bug.

## 14. Open-source launch and community

`[ASSUMPTION]` the public host is GitHub (A-05). Nothing is public until the M1.1 licence files and SECURITY.md exist. D-10, the name check, happens before the first public tag.

| When | What is public | What stays private |
|---|---|---|
| After M1.1, optional | The repo with the fixture, if D-01 and D-10 are done | Corpus that has no licence note |
| v1 exit | CLI, IR schema 1.0.0, Tiers A and B, scorecard, instructions for the pinned C2Rust subprocess and for a direct baseline run, a release note that does not say "verified" | Any model client. It does not exist yet |
| v2 exit | TUI, certificate format, prompt registry, mutation-harness description, Tiers C and D | A hosted multi-tenant service. We are not running one |
| v3 exit | Plugin example, redistributable C++ slices, leaderboard generated from the scorecard, compliance export template | Design-partner trees |

On-ramps, labelled in GitHub and linked from CONTRIBUTING:

- `good-first-issue` for fixture bugs and docs, from M1.1.
- `corpus` for an entry with a licence note and a test command, from M1.8.
- `rule` for an L1 rule with tests, from M1.7.

Release cadence: a tag at each version exit, and a patch tag when a scorecard regression is fixed. There is no weekly release promise.

Oxidise builds on C2Rust for v1 L0. Public text says that, names the tag, and names the copyright holders. It does not say Galois or Immunant endorse, sponsor, or certify Oxidise. The differentiator in release text is the verifier, the calibrated record, and incremental adoption beside the original C build. Oxidise is not described as a transpiler. C2Rust remains credited as the v1 translation engine and as the standing baseline. From v3, the note also says an in-tree engine exists and C2Rust is optional.

Governance starts as two-committer consensus in M1.1. At the v2 exit, write how a third committer would be added. Do not add one in advance. At the v3 exit, if more than five external PRs have merged, revisit whether the secondary-owner rule still fits. `[ASSUMPTION]` five is the prompt for that retro, not a legal threshold.

Calibrator weights and provider secrets stay out of the repo. Prompt text and eval fixtures are public with the v2 code (FR-LLM-002). A red-team prompt that is itself an attack string may stay private if its hash is in the repo.

## 15. Definition of done

### Per task

- The PR names the milestone and the requirement ids, or the hygiene rule.
- A test or a doc diff shows the acceptance line it claims.
- Required CI checks are green.
- The other person has approved.
- The changelog is updated when a user-visible command or report field changes.
- A new dependency has the vetting note from TECH_STACK.md section 11.

### Per milestone

- Every acceptance bullet in section 4 holds, or the review records a miss and either spends buffer on it or fails the milestone.
- The person who did not own the milestone has run the demo.
- If the milestone crossed a month boundary, the retro note records points spent.
- The guides named for that milestone exist.

### Per version

- Section 5 is satisfied, or a kill signal's response is written in an ADR.
- The scorecard for that version's tiers is attached to the release.
- Traceability rows for the version are done, or the release note lists the misses. A miss is not deleted from the matrix.
- Buffer was not used to start the next version.
- ROADMAP matches the exit.

## 16. Decisions needed

If nobody writes a different ADR before the deadline, the default stands.

| ID | Decision | Default | Deadline | Owner |
|---|---|---|---|---|
| D-01 | Project licence | MIT OR Apache-2.0, dual | M1.1, before the first non-docs commit | Gaarth |
| D-02 | Language scope until v3 | C only. C++ starts at M3.1 | M1.1 | Gaarth |
| D-03 | L0 engine | Superseded by D-14. The old default (own emitter unless SP-03 said otherwise) is not applied | End of M1.1 | Gaarth |
| D-04 | First persona | Tested C libraries in a security-sensitive domain | Before M1.2 picks corpus projects | Gaarth |
| D-05 | Models in v1 | None. No model name is compiled into the binary | M1.1 | Siddhant |
| D-06 | The word "verified" | Absent from v1 text. After v2, only if the kill-rate gate passed | M1.8, and again at v2 exit | Gaarth |
| D-07 | Signed overflow default | Wrap, recorded on a Decision Record. Trap is selectable | M1.6 | Siddhant |
| D-08 | Review UI | Local TUI in v2. Local-first web in v3. No team server before M3.5 | M2.7 | Gaarth |
| D-09 | Academic paper | Not scheduled. A paper does not move a milestone | M1.1 | Both |
| D-10 | Name "Oxidise" and the `oxidise` binary | `[ASSUMPTION]` usable until a clearance check. No public tag before that check | M1.8 | Gaarth |
| D-11 | Numeric targets | PRD section 12 numbers where section 5 cites them. A tighter milestone budget is labelled as a budget | M1.1 | Siddhant |
| D-12 | Bundled SQLite notice | If it fails the allowlist, change stores before M1.2 | End of the SP-01 week | Siddhant |
| D-13 | Web framework | None until SP-08. "No web UI" is an allowed result | Start of M3.5 | Siddhant |
| D-14 | L0 engine, replacing D-03 | Wrap C2Rust v0.22.1 commit `e9ccd715` as a pinned subprocess behind `L0Engine`. Do not fork or vendor. Own L0 is M3.0. C2Rust stays optional and is the baseline after that | SP-09, inside M1.1. Revisit at the v2 exit | Gaarth |

D-14 rationale: v1 needs faithful unsafe Rust, and the pinned README already states that as C2Rust's job. L1, L2, the verifier, and the IR stay ours. Revisit if SP-09 hits a no-go (section 11), if the v1 source-mapping exit is still missed after its buffer, or if the v2 exit shows the preprocessor layer cannot be fed through the wrap. A revisit may start the own emitter before M3.0. It does not authorise a fork.

