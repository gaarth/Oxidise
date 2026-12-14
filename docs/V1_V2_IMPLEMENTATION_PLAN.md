# Oxidise v1 + v2 implementation plan

Sub-plan of [docs/IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md). That file is the master. This file is the working schedule for v1 and v2 only. If a point, an owner, an acceptance number, or a decision disagrees, the master wins and this file is wrong. This file does not change D-14, the point totals, the bands, or the exit gates.

Requirements live in [docs/OXIDISE_PRD.md](OXIDISE_PRD.md). There is no `docs/PRD.md`. Stack choices live in [docs/TECH_STACK.md](TECH_STACK.md). Agents follow [docs/RULES.md](RULES.md).

## 1. What these two versions ship

v1 (master section 3) is a C-only pipeline: ingest a real build, wrap C2Rust commit `e9ccd715` behind `L0Engine`, map locations back to the project tree, run L1, check the result, and write an honest report. No model calls.

v2 adds the preprocessor layer on top of that wrap, full analysis, interface-first L1, the L2 loop, a calibrated score, the review TUI, and CI drift checks.

v3 is out of this sub-plan. Do not start M3.0, C++, `oxidise-plugin`, or the web console during v1 or v2. Do not create empty crates for them.

| | v1 | v2 | v1+v2 reading |
|---|---|---|---|
| Nominal calendar | 26 weeks (21 on the clock + 5 buffer) | 25 weeks (20 + 5 buffer) | 51 weeks, v2 week 1 after the v1 buffer |
| Band | 23–29 | 22–28 | 45–57 is the sum of the endpoints, not a new commitment |
| Gaarth / Siddhant | 20 / 21 | 20 / 20 | 40 / 41 |

One point is one person-week at 18 focused hours (master section 6.3). A zero in a milestone means reviewer only. Review time stays inside the reviewer's own points.

## 2. How the two people stay apart

Zones and the ten hard rules are in [docs/RULES.md](RULES.md) section 4 and section 1. The split below is the master's section 6.2, restricted to who is writing during v1 and v2.

| Workstream | Writes in v1–v2 | Reviews | Crates |
|---|---|---|---|
| Frontend and IR | Gaarth | Siddhant | `oxidise-frontend`, `oxidise-ir`, `oxidise-store`, `cpp/oxidise-clang-shim` |
| Ingest and CLI | Gaarth | Siddhant | `oxidise-ingest`, `oxidise` binary, `oxidise-plan` |
| L0 adapter and source mapping | Gaarth | Siddhant | `oxidise-l0` |
| Ladder (L1, and L2 apply only through the trait) | Gaarth | Siddhant | `oxidise-ladder` |
| Analysis | Siddhant | Gaarth | `oxidise-analysis` |
| Verification | Siddhant | Gaarth | `oxidise-verify` |
| Reports, records, certificates | Siddhant | Gaarth | `oxidise-report` |
| LLM and L2 loop | Siddhant, v2 only | Gaarth | `oxidise-llm` (do not create in v1) |
| Review TUI | Gaarth, v2 only | Siddhant | `oxidise-review` (do not create in v1) |

`oxidise-plan` is not its own workstream in the master. `[ASSUMPTION]` it stays in Gaarth's ingest/CLI zone because M1.7 puts the plan commands with the CLI.

Siddhant's two M1.3 points are the schema review and the store, inside Gaarth's frontend zone. The issue for that store work names `crates/oxidise-store/**` so the edit is an assigned exception, not a drive-by. The schema file itself is an interface PR (master section 6.1).

## 3. Interface freezes

Write the contract, merge it, then let the other person build on it. Each row is one interface PR with an ADR or an ADR update.

| When | Contract | Author | Blocked until it merges |
|---|---|---|---|
| v1 week 2 | Shim protocol v1, one function and one struct | Gaarth | Siddhant's fixture IR consumer |
| v1 week 7, before the week ends | IR schema 1.0.0 | Gaarth, Siddhant reviews | M1.4 on real fixtures, M1.5, later ladder |
| v1 week 13, first days | `L0Engine` and the source-mapping record | Gaarth | M1.6 on real modules, M1.7 |
| v1 week 18, first days | Decision Record schema and verifier result schema | Siddhant | Gaarth's L1 consumer, the report |
| v2 week 5 | Evidence object additions from M2.2 | Siddhant | M2.3 signature solver |
| v2 week 10 | L2 patch schema | Siddhant | M2.5 apply path in `oxidise-ladder` is still Gaarth's review, not a second writer in that crate |
| v2 week 18 | Certificate schema | Siddhant | The TUI displays it; Gaarth does not invent fields |

## 4. v1 week by week

Week numbers are the master's section 8. Outcomes inside a week are packing so two people can start on Monday. They are not new estimates. `[ASSUMPTION]` a milestone's internal cut can slide inside its own week block. It cannot steal the next person's milestone or the buffer.

| Week | Gaarth | Siddhant | Handoff |
|---|---|---|---|
| 1 | Workspace, `rust-toolchain.toml` at 1.100.1, devcontainer, SP-01 starts (LLVM 23.1.7 shim links) | CI skeleton: fmt, clippy, test on 1.89 and 1.100.1, `cargo deny` 0.22.3 | Both stay out of each other's crates. Shared files go through section 5 of the rules |
| 2 | SP-01 binary prints the protocol version. Shim protocol PR | Fixture IR types, `cargo audit` job, egress test harness for FR-SEC-002 | Protocol PR merges before Siddhant parses shim stdout |
| 3 | SP-09 on C2Rust `e9ccd715`: build, one transpile, mapping sample, LLVM 23.1.7 note. Do not edit the checkout | Fixture store and the CI licence job (`cargo deny` and `cargo about` on that commit). `cargo-about` version stays `[UNVERIFIED]` until pinned | SP-09 go/no-go is written in the spike note. A no-go follows the master fallback. It does not fork C2Rust |
| 4 | Fixture path: spawn C2Rust, `cargo check`, one layout assertion. Hygiene files from master section 12 | Same fixture green from a clean container. ADR-001 through ADR-009 seeds | Demo: both run it and explain every stage |
| 5 | M1.2 `oxidise init`, `oxidise.toml`, parse `compile_commands.json` | M1.3 schema draft from the week-2 protocol. No analysis yet | Schema draft is a PR, not a side file |
| 6 | CMake and Make adapters, toolchain facts, test-command discovery | Schema review comments. Start hand-written IR fixtures for M1.4 only after the schema PR is up | |
| 7 | Vendor exclusion, manifest validation. Meson, Autotools, and Bazel each get a reference or a dated exception | Schema 1.0.0 merges. M1.4 starts on those fixtures | Schema is frozen before this week ends |
| 8–10 | M1.3 shim: functions, types, CFG, includes, FR-FE-003 expansion chains, flag GNU C instead of guessing | M1.4 alloc/free, nullability, buffer/length on fixtures | Gaarth does not edit `oxidise-analysis`. Siddhant does not edit the shim |
| 11–12 | Stable ids, JSON round trip, partial TU failure, UTF-8 paths. SP-05 binary codec choice | Same analyses against IR that will later come through mapping. Seed the gold set | Crash one TU on purpose. The project run continues |
| 13 | `L0Engine` trait, `c2rust` backend, test double. Trait PR merges first | M1.6 layer runners on fixtures, not on real C2Rust output yet | |
| 14–15 | Source mapping to a file and line in the project tree. A preprocessed-only line is a miss. Flag `setjmp`/`longjmp` | Differential harness and sanitizer runner on fixtures | Mapping record shape is the week-13 contract |
| 16–17 | M1.7 L1: Box/Vec, slices, Option, unsafe isolation, rollback | M1.6 finishes on adapter output: ported tests, layout, sandbox, no partial accept | Verifier result schema is drafted here if not already merged |
| 18 | L1 continued. `extern "C"` shims, CLI dry-run | Decision Records, heuristic bands, report HTML/Markdown/JSON | Record schema PR merges before Gaarth's ladder writes records |
| 19 | Fourth L1 week. CMake/Make `--use-rust`, bindings, panic boundary | Report provenance and append-only records | |
| 20 | Review only. No new milestone | Report and CLI-facing record bugs | Gaarth's slack week. Do not start v2 |
| 21 | Corpus licences and the direct `c2rust transpile` baseline at `e9ccd715` | `oxidise bench` harness, first user-guide chapter | Scorecard prints compile rate, test rate, unsafe density, layout mismatches |
| 22–26 | Buffer | Buffer | Failed acceptance, spike cleanup, illness, review debt. No new requirement id. No v2 crate |

### v1 exit, before week 27

Master section 5. The run that matters: the wrap is not worse than a direct transpile at `e9ccd715` on compile rate plus test rate. Source mapping is at least 95% on the demo set `[ASSUMPTION]` in the master. Tier A compile at least 99%, Tier B at least 95%, tests at least 98%, layout match 100% on FFI-visible types. Density misses ship only if the release note leads with them. No model call in the binary. Release text does not say "verified".

## 5. v2 week by week

v2 week 1 is absolute week 27. The table uses v2-local weeks, matching master section 8.

| Week | Gaarth | Siddhant | Handoff |
|---|---|---|---|
| 1 | M2.1 starts. Config coverage: one `compile_commands.json` per configuration into `L0Engine` | M2.2 starts. SP-04, one week maximum, `ascent` 0.8.1 or keep the worklist. Day 5 stops the spike | Parallel. Neither waits |
| 2–3 | Macro classifier, eight classes plus other. Reconstruction tests and fallback tests | Alias suite, pointer-kind gold set, schema migration FR-IR-005 | If macro accuracy is under 70% at week 3, ship the fallback and keep the 90% target as the milestone fail |
| 4–5 | Incremental re-parse. Dead-config report. 500-macro sample | Lifetimes, out-params, tagged unions, concurrency, strings, effects. CI accuracy job | Evidence additions merge as the interface PR before M2.3 |
| 6–8 | M2.3 signatures: references, slices, Option where facts prove them. Transactional call-site updates | M2.4 `oxidise-llm`: provider trait, fake adapter, schema gate, cache, secret strip, injection fixture | Gaarth consumes evidence. He does not edit `oxidise-llm`. Siddhant does not edit `oxidise-ladder` |
| 9–10 | Fixed-point rewrites. Document internal crate boundaries (NFR-012). New L1 rules each have a unit test, a precondition failure, and a rollback test | M2.4 finishes. Budget of zero model calls leaves L1 untouched. M2.5 may start against fixtures only | L2 must not call unmerged M2.3 signatures |
| 11–12 | M2.7 TUI against fixture records. Queue, evidence panel, keyboard path. No network | M2.5 L2 loop: propose, compile, test, differential, at most three repairs | TUI does not wait for kill-rate numbers. It waits for the record schema from v1 |
| 13–14 | Rules file `oxidise-rules.toml`. Override becomes a rule | Local provider, network off. SP-06, one week, licence first | If local schema-valid rate is under 20% on Tier A, document degraded mode. Do not claim full offline |
| 15–16 | TUI continued. Side-by-side from IR back-links. Bulk apply only if the 60-second path already exists | M2.6 mutation harness, five bug classes, held-out set | |
| 17–18 | TUI scripted 20-item run. Cut bulk actions before cutting the evidence panel if the median exceeds 3 minutes | Calibrator, ECE, reliability diagram, perf gate at 1.10× | Certificate schema PR. Kill-rate field comes from this milestone, not from the TUI |
| 19–20 | M2.8 GitHub Action and GitLab template, drift check, platform jobs | Certificate build and `oxidise verify --certificate`. Two points, not the whole TUI | Master section 8: if M2.8 needs four full weeks, two of them are buffer. That is allowed. Do not pretend both are free |
| 21–25 | Buffer | Buffer | Same rules as v1. Do not open M3.0 |

M2.5 is the join that cannot move. It needs M2.3 and M2.4. If M2.4 slips, M2.5 and M2.6 slip, and the only slack is the buffer.

### v2 exit

Master section 5. Publish the Tier C compile figure (the id stays FR-L0-001). Kill rate at least 95% overall and 99% on security classes, or do not market "verified". Silent-bug rate under 0.5%. ECE under 0.05, or drop numeric confidence from public text if it stays at or above 0.10. Clippy pedantic warnings per KLOC down at least 80% versus L1 on the demo. Local mode works offline or the miss is the first line of the note. Platforms: Linux x86-64, Linux aarch64, macOS, Windows via WSL. Native Windows is not the remedy.

## 6. Points, unchanged

| Milestone | Gaarth | Siddhant | Calendar weeks in this sub-plan |
|---|---|---|---|
| M1.1 | 4 | 4 | v1 1–4 |
| M1.2 | 3 | 0 | v1 5–7 |
| M1.3 | 5 | 2 | v1 5–7 schema, then 8–12 shim |
| M1.4 | 0 | 6 | v1 7–12 |
| M1.5 | 3 | 0 | v1 13–15 |
| M1.6 | 0 | 5 | v1 13–17 |
| M1.7 | 4 | 3 | v1 16–20 |
| M1.8 | 1 | 1 | v1 21 |
| M2.1 | 5 | 0 | v2 1–5 |
| M2.2 | 0 | 5 | v2 1–5 |
| M2.3 | 5 | 0 | v2 6–10 |
| M2.4 | 0 | 4 | v2 6–10 |
| M2.5 | 0 | 4 | v2 10–14 |
| M2.6 | 0 | 5 | v2 14–18 |
| M2.7 | 6 | 2 | v2 11–20 |
| M2.8 | 4 | 0 | v2 19–20, spill into buffer if needed |
| v1+v2 | 40 | 41 | |

Gap in v1 is 4.8%. Gap in v2 is 0%. Combined gap is 1/41, about 2.4%, still inside 10%. The check stays per version as well as combined, which is the master's rule.

## 7. What not to do during this window

- Do not fork, vendor, or patch C2Rust. Pin `e9ccd715`.
- Do not put C2Rust types in `oxidise-ir`.
- Do not create `oxidise-llm` or `oxidise-review` in v1, or `oxidise-plugin` in v1 or v2.
- Do not call a model from the v1 binary.
- Do not start the next version's first milestone inside the buffer.
- Do not move a requirement id to the other version to make a milestone exit. The master matrix owns each id once.

PRD ids for each milestone are in master section 4. This sub-plan does not restate them.
