# Oxidise: Product Requirements Document

**Product:** Oxidise, a verified, confidence-scored, incremental C/C++ to Rust migration platform
**Owner:** Gaarth
**Status:** Draft v1.0 (whole-project scope; phasing is intentionally left to the owner)
**Last updated:** 14 December 2026
**Audience:** founder, future engineers, design partners, and the frontier models used to build it

> How to read this document: every requirement has an ID (e.g. `FR-ANA-012`) and a priority. **P0** = the product is not Oxidise without it. **P1** = needed for a credible v1. **P2** = needed for a mature product. **P3** = optional / stretch. Acceptance criteria and metrics are stated so any requirement can be turned into a ticket and a test. Nothing here assigns a phase or a date; you do that.

---

## Table of contents

1. Vision, problem, thesis
2. Landscape and positioning
3. Users and jobs-to-be-done
4. Goals, non-goals, principles
5. Product surface overview
6. Core concepts and glossary
7. Functional requirements (by subsystem)
   - 7.1 Project ingestion and build capture
   - 7.2 Frontend and preprocessor handling
   - 7.3 Intermediate Representation (IR)
   - 7.4 Semantic analysis
   - 7.5 Migration planner
   - 7.6 Interface-first translation
   - 7.7 Transpilation ladder (L0, L1, L2)
   - 7.8 LLM orchestration layer
   - 7.9 Verification engine
   - 7.10 Confidence and Decision Records
   - 7.11 Interop and incremental coexistence
   - 7.12 Human review workflow
   - 7.13 Reporting and equivalence certificates
   - 7.14 CLI
   - 7.15 CI/CD and PR integration
   - 7.16 Plugin and extension API
   - 7.17 Learning from overrides (project rules)
   - 7.18 C++ support
   - 7.19 Embedded / `no_std` profile
   - 7.20 Security, privacy and deployment modes
   - 7.21 Observability, cost and budget controls
8. Non-functional requirements
9. System architecture
10. Data model and schemas
11. Benchmark corpus and evaluation framework
12. Success metrics and targets
13. Risks and mitigations
14. Dependencies and build-vs-reuse decisions
15. Go-to-market, packaging and licensing
16. Open questions
17. Appendices (CLI reference, report mock, ADR template, unsafe taxonomy, prompt contract)

---

## 1. Vision, problem, thesis

### 1.1 Vision
Make migrating a legacy C/C++ codebase to Rust a **routine, auditable engineering operation** rather than a multi-year heroic rewrite. A team points Oxidise at a codebase and gets, module by module, Rust that is **behaviourally verified, mostly safe, readable**, together with an honest statement of **how much to trust every decision**.

### 1.2 The problem
- Decades of critical software are written in C/C++. Memory-safety defects remain a leading cause of severe vulnerabilities, and governments and large customers increasingly ask vendors for memory-safe roadmaps.
- Manual rewrites are slow, expensive and risky. Teams cannot stop shipping to rewrite.
- Existing automation falls into three camps, each with a real weakness:
  1. **Rule-based transpilers** (e.g. C2Rust, Corrode): faithful and compilable, but output is dominated by `unsafe` and raw pointers and is unreadable.
  2. **Pure LLM translation:** readable, but silently wrong at rates that make it unusable without heavy review.
  3. **Research systems** (agentic and analysis-heavy): promising, but mostly evaluated on small programs, rarely productised, and rarely tell the user *how much to trust* each result.

### 1.3 Core thesis
> Translation is the commodity. **Verification, calibrated trust, and incremental adoption are the product.**

The architecture follows one rule: **the LLM proposes, the verifier disposes.** No model output is accepted until deterministic machinery (compiler, tests, fuzzers, sanitizers, bounded provers) accepts it. Every accepted change carries a **Decision Record** with evidence and a **calibrated confidence score**.

### 1.4 Three product promises
1. **Correctness:** migrated code is behaviourally equivalent to the original, with evidence.
2. **Safety:** `unsafe` is minimised, isolated, and justified in writing.
3. **Maintainability:** the output reads like a Rust engineer wrote it.

If trade-offs are forced: 1 > 2 > 3.

---

## 2. Landscape and positioning

> Competitive facts below were researched in December 2026 and are as reported by the authors of each work. Re-verify before using externally.

| System | Approach | What to learn / what gap remains |
|---|---|---|
| **C2Rust** | Clang-based rule transpiler | Strong faithful baseline; output is largely `unsafe`. Chosen v1 L0 engine, wrapped as a pinned subprocess, not forked. Preprocessing and C++ gaps are addressed by Oxidise's layers on top. |
| **Corrode** | Early C to Rust translator | Historical reference; limited maintenance. |
| **Cpp2Rust** (PLDI 2026) | Syntax-driven C++ to *safe* Rust via runtime ownership/mutability checks (reference-counted model) | Proves safe C++ translation is possible but trades performance (reported ~2% penalty on WOFF2, ~6x slower on Brunsli); evaluated on two programs (~13k LOC). |
| **Hayroll** (PLDI 2026) | Preprocessor-aware wrapper: symbolic execution splits conditional compilation; reconstructs macros | Macros and `#ifdef` are a first-class problem. Oxidise must handle them natively. |
| **&inator** (PLDI 2026) | Constraint-based, correct and precise C to Rust *interface* translation | Interface-first is sound, but scaling to large programs is future work. Opportunity. |
| **ACTOR** | Agentic C to Rust with guardrails | Agentic loops work; prompt/harness engineering matters. |
| **ORBIT** | Dependency-graph-guided multi-agent translation, evaluated incl. DARPA TRACTOR cases | Dependency ordering plus iterative verification is the winning pattern. |
| **Req2Rust** | Requirements-guided agent harness for project-level C++ migration | Reported test-pass improvement over a general coding agent (69.5% to 91.9% on general projects). Requirements-as-IR is notable. |
| **Ship-of-Theseus agentic translation** | Semantics-preserving non-idiomatic Rust first, then validated idiomatic steps | Validates the L0 to L1 to L2 ladder used here. |
| **ENCRUST, RustPrint, Cp2SRust** | Agentic / documentation-guided / safer transpilation | Field is active and crowded. |
| **DARPA TRACTOR** | Government programme on automated C to Rust | Signals funding and demand; also signals serious competitors. |

### 2.1 Where Oxidise wins (differentiators)
1. **Calibrated confidence + evidence tiers** per decision (almost nobody ships this).
2. **Incremental coexistence:** module-by-module migration behind the original C ABI, with drift detection.
3. **Equivalence certificates:** auditable evidence packages for compliance and security buyers.
4. **Preprocessor-aware from day one.**
5. **Interface-first translation** that makes function bodies parallelisable and independently verifiable.
6. **Verifier strength measured** (mutation testing of the migration itself), so "verified" is a quantified claim.
7. **Human review UX** that makes the hard 10-20% fast, and learns from every override.
8. **Deployment flexibility:** cloud, self-hosted, air-gapped with local models.

### 2.2 Positioning statement
*For security-conscious and embedded teams with large C codebases, Oxidise is the migration platform that proves each Rust change is equivalent to the C it replaces and tells you exactly how far to trust it. Unlike transpilers that dump unsafe code, or LLM tools that guess, Oxidise gates every change behind a verifier and ships an audit trail.*

---

## 3. Users and jobs-to-be-done

### 3.1 Personas

| ID | Persona | Context | Primary job | Key fear |
|---|---|---|---|---|
| U1 | **Embedded/firmware engineer** | RTOS, drivers, protocol stacks, limited tooling | Migrate modules without breaking hardware behaviour or binary size | Hidden behaviour change, code bloat, no `std` |
| U2 | **Security/AppSec lead** | Compliance pressure, memory-safety roadmap | Show regulators/customers measurable memory-safety progress | Unverifiable claims |
| U3 | **Staff engineer on legacy monolith** | 500k-5M LOC, cannot freeze development | Migrate incrementally while the product ships | Half-migrated chaos, merge conflicts |
| U4 | **OSS maintainer** | Popular C library, volunteer time | Offer a safe Rust successor or sub-module | Review burden of giant machine-generated PRs |
| U5 | **Engineering manager / CTO** | Budget owner | Predictable cost, timeline and risk | Cost overruns, regressions |
| U6 | **Compliance/auditor** | Reads evidence, not code | Verify claims via certificates | Evidence they cannot trust |

### 3.2 Jobs-to-be-done
- *When* I have a C module with tests, *I want* a Rust replacement that provably behaves the same, *so that* I can delete the C.
- *When* I do not have tests, *I want* the tool to create characterisation tests and fuzz harnesses, *so that* I have a safety net.
- *When* the tool is unsure, *I want* it to say so and show evidence, *so that* I only spend time where it matters.
- *When* I migrate part of a codebase, *I want* the rest to keep building and linking, *so that* shipping never stops.
- *When* a regulator asks, *I want* a certificate and unsafe inventory, *so that* I can answer with evidence.

---

## 4. Goals, non-goals, principles

### 4.1 Product goals (measurable targets in section 12)
- G1: High behaviour-preservation with quantified residual risk.
- G2: Significant, justified `unsafe` reduction versus mechanical translation.
- G3: Output that experienced Rust engineers would merge with minor edits.
- G4: Incremental adoption with zero build breakage in unmigrated code.
- G5: Calibrated, trustworthy confidence scores.
- G6: Cost and time far below manual migration.
- G7: Reproducible, auditable runs.

### 4.2 Non-goals
- NG1: Guaranteeing zero `unsafe`. Goal is minimal, isolated, justified.
- NG2: Fully automatic migration with no human involvement for arbitrary codebases.
- NG3: Perfect support for all of C++ (heavy template metaprogramming, SFINAE-driven designs, exception-heavy ABIs) at first release; unsupported constructs must be **detected and reported, never silently mistranslated**.
- NG4: Translating inline assembly, GPU kernels or hardware-specific intrinsics automatically (pass through and flag).
- NG5: Whole-OS-kernel migration.
- NG6: Being a general code-translation tool for other language pairs.
- NG7: Replacing the user's CI, build system or test framework.

### 4.3 Design principles
1. **LLM proposes, verifier disposes.** Never let a model decide correctness.
2. **Decline loudly.** If a rule's preconditions fail or confidence is low, say so; never guess silently.
3. **Evidence over assertion.** Every claim in a report links to artifacts.
4. **Determinism first.** Use analysis and rules wherever they suffice; use models for judgement.
5. **Reversible by default.** Every change is transactional and can be rolled back.
6. **Reproducible.** Same inputs, pinned models and seeds produce equivalent outputs.
7. **Incremental by construction.** Migrated modules must link into the unmigrated world.
8. **Honest about UB.** Source undefined behaviour is surfaced, not papered over.
9. **Humans decide the hard calls**, and the tool learns from them.
10. **Never grade your own homework.** Evaluation data and verifiers are independent of generators.

---

## 5. Product surface overview

| Surface | Description | Priority |
|---|---|---|
| **CLI (`oxidise`)** | Primary interface for every operation | P0 |
| **Migration plan** | Risk-scored module graph and ordering | P0 |
| **Decision Records** | Structured per-decision evidence and confidence | P0 |
| **Migration report** | HTML + JSON + Markdown | P0 |
| **Equivalence certificate** | Signed evidence bundle per module | P1 |
| **Review console (TUI/web)** | Queue, side-by-side diff, evidence panel | P1 |
| **ABI shims and build adapters** | Coexistence with unmigrated code | P0 |
| **CI integration / PR bot** | One verified module per PR | P1 |
| **Plugin API** | Swappable analysers, verifiers, models | P2 |
| **Dashboard** | Cross-project progress, `unsafe` trend, cost | P2 |
| **Local/air-gapped mode** | No external network | P1 |

---

## 6. Core concepts and glossary

- **Module:** the unit of migration (a library, a directory, or a connected set of translation units), chosen by the planner.
- **Translation unit (TU):** a source file after preprocessing under a specific configuration.
- **Configuration:** a concrete set of macro definitions, flags and target triple under which code is compiled.
- **IR:** Oxidise's typed, serialisable program model with ownership annotations.
- **L0 / L1 / L2:** transpilation levels. L0 faithful unsafe. L1 deterministic safety lifts. L2 LLM-assisted idiomatic refactor.
- **Decision Record (DR):** structured record of one migration decision, with alternatives, evidence, verifier results, confidence and action.
- **Evidence tier:** `PROVEN`, `VERIFIED`, `HEURISTIC`, `NEEDS_HUMAN`.
- **Behaviour contract:** the definition of observable behaviour to preserve (outputs, return values, side effects, FFI-visible layout, error paths).
- **Differential testing:** running the C and Rust implementations on identical inputs and comparing observable behaviour.
- **Equivalence certificate:** a machine-readable and human-readable evidence bundle for a migrated module.
- **Co-existence:** state where migrated Rust and unmigrated C are linked in one product.
- **Source UB:** undefined behaviour in the original program.
- **Verifier strength:** measured ability of the verification stack to catch injected migration bugs.

---

## 7. Functional requirements

### 7.1 Project ingestion and build capture

**Purpose:** analyse code exactly as it is compiled in real life.

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-ING-001 | Ingest projects via `compile_commands.json` | P0 | Parses all entries; reports missing/invalid commands |
| FR-ING-002 | Generate `compile_commands.json` for Make, CMake, Meson, Autotools, Bazel via interception or native export | P0/P1 | Works on reference projects for each system |
| FR-ING-003 | Record toolchain facts: compiler/version, target triple, data model (LP64/ILP32), endianness, `sizeof`/alignment of all used types | P0 | Facts stored in project manifest; layout checks use them |
| FR-ING-004 | Support multiple configurations per project (e.g. debug/release, feature flags, per-platform) | P0 | Each TU can be analysed under N configs; results merged by line |
| FR-ING-005 | Detect vendored/third-party code and mark it out-of-scope by default | P1 | User can override; default excludes `third_party/`, `vendor/` |
| FR-ING-006 | Dependency graph of libraries, headers and link relationships | P0 | Graph exported as JSON and rendered |
| FR-ING-007 | Detect existing tests (CTest, `make check`, GoogleTest, custom runners) and record how to run them | P0 | Test inventory with run commands |
| FR-ING-008 | Reproducible containerised environment per project (pinned toolchain) | P1 | `oxidise init --container` yields identical results across machines |
| FR-ING-009 | Cross-compilation awareness (e.g. ARM Cortex-M) | P2 | Target facts honoured; verification uses emulator/QEMU where possible |
| FR-ING-010 | Project manifest `oxidise.toml` capturing scope, exclusions, build and test commands, model policy | P0 | Schema validated; documented |

### 7.2 Frontend and preprocessor handling

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-FE-001 | Use Clang/LibTooling for AST, type and CFG extraction | P0 | Ingests >=98% of TUs on benchmark Tiers A-C |
| FR-FE-002 | Support C89/C99/C11/C17 and common GNU extensions (`__attribute__`, statement expressions, computed goto flagged) | P0 | Extension census reported; unsupported extensions flagged |
| FR-FE-003 | Preserve a **macro provenance map** from expanded code back to macro call sites | P0 | Every expanded node maps to its macro invocation chain |
| FR-FE-004 | **Classify every macro**: constant, function-like, type-generic, control-flow, X-macro, token-paste, conditional, include-guard, other | P0 | >=90% accuracy on 500 hand-labelled macros |
| FR-FE-005 | **Configuration splitting**: derive which source lines are active under which configurations (symbolic reasoning over `#if`) and ensure coverage of every line by at least one translation task | P1 | Every non-dead line covered by >=1 config task; report shows uncovered lines |
| FR-FE-006 | Reconstruct macros as Rust `const`, `#[inline] fn`, generics, or `macro_rules!` where safe; otherwise fall back to expanded form and flag | P1 | Per-class reconstruction rules; fallback path tested |
| FR-FE-007 | Include-graph analysis and header-ownership (which header declares what, which TU defines it) | P0 | No unresolved declarations on benchmark |
| FR-FE-008 | Fast incremental re-parse when files change | P1 | Re-analysis of 1% changed files takes <5% of full time |
| FR-FE-009 | Optional Tree-sitter indexing for fast search/outline only; never as a semantic source of truth | P3 | Documented boundary |
| FR-FE-010 | Dead-code and unreachable-config detection | P2 | Reports unreachable functions under all configs |

### 7.3 Intermediate Representation (IR)

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-IR-001 | Typed IR covering functions, types with layout, globals, memory operations with provenance, control flow, and effects | P0 | Schema v1 published; versioned |
| FR-IR-002 | Ownership/nullability/lifetime annotations on every pointer-like value, each with `{kind, confidence, evidence[]}` | P0 | 100% of pointers annotated, even if "unknown" |
| FR-IR-003 | Lossless serialisation (JSON and a compact binary form) and deserialisation | P0 | Property-tested round trip |
| FR-IR-004 | Stable IDs for every entity so decisions survive re-runs and source edits | P0 | IDs stable across runs with unchanged content |
| FR-IR-005 | Schema versioning with automatic migration of stored IR | P1 | Old IR loads in new versions |
| FR-IR-006 | IR to pseudo-C pretty printer that is semantically faithful (used for debugging and round-trip tests) | P1 | Round-trip passes tests on Tier A-B |
| FR-IR-007 | Effects model: IO, global state, nondeterminism, time, randomness, threads | P1 | Effects computed per function and propagated over call graph |
| FR-IR-008 | Source-location back-links from every IR node to original lines and macro chains | P0 | Report can always show the original code |
| FR-IR-009 | Queryable store (e.g. embedded DB) for large projects | P1 | 1M-LOC IR loads and queries interactively |

### 7.4 Semantic analysis

**Purpose:** recover what C types do not say: who owns what, who aliases what, how long things live.

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-ANA-001 | Points-to / alias analysis (scalable, context-sensitive where affordable) | P0 | Soundness tested on seeded alias cases; scales to 1M LOC |
| FR-ANA-002 | Allocation/free pairing across the call graph (malloc/calloc/realloc/free, custom allocators, pools) | P0 | >=95% of true leaks and double-frees found in seeded-bug suite; <5% false positives |
| FR-ANA-003 | Pointer-kind inference: owned, shared-borrow, mutable-borrow, array+length, nullable, raw-required | P0 | Accuracy >=85% overall on gold set; >=95% at high-confidence tier |
| FR-ANA-004 | Nullability dataflow (to `Option<&T>`/`Option<Box<T>>`) | P0 | Precision >=97% |
| FR-ANA-005 | Buffer-and-length pairing (to slices/`Vec`) via loop-bound and parameter-pair heuristics | P0 | Recall >=80%, precision >=95% |
| FR-ANA-006 | Lifetime/region inference between parameters, returns and struct fields | P1 | Constraint system produces borrow-checkable signatures on benchmark |
| FR-ANA-007 | Error-convention mining (`-1`, `NULL`, `errno`, out-param status) to `Result<T,E>` | P1 | Convention classes detected per function with evidence |
| FR-ANA-008 | Out-parameter detection and rewrite candidates | P1 | Precision >=95% |
| FR-ANA-009 | Tagged-union detection (`struct { tag; union }`) to Rust enums | P1 | Detects canonical patterns; flags variants |
| FR-ANA-010 | Concurrency analysis: shared mutable state, lock sets, atomics, thread entry points | P1 | Reports data-race candidates; maps to `Mutex`/`RwLock`/atomics |
| FR-ANA-011 | Integer-semantics analysis: signedness, implicit promotions, overflow sites | P0 | Every arithmetic site classified (wrap/check/UB-risk) |
| FR-ANA-012 | UB census: detect source UB via static analysis plus sanitizer-instrumented runs (ASan/UBSan/MSan/TSan) | P0 | UB inventory attached to every module |
| FR-ANA-013 | Self-referential/cyclic structure detection; recommend arena+index, `Rc/Weak`, or retained raw pointer | P1 | Each cyclic structure gets a strategy with reason |
| FR-ANA-014 | Function-pointer and callback resolution; vtable-like struct patterns | P1 | Indirect call targets resolved or conservatively over-approximated |
| FR-ANA-015 | Global-state graph and initialisation-order analysis | P1 | Statics converted with correct init semantics (`OnceLock`, `LazyLock`, `const`) |
| FR-ANA-016 | String-semantics analysis: NUL-terminated, length-prefixed, encoding assumptions | P1 | Chooses `&CStr`/`CString`/`&[u8]`/`&str` with justification |
| FR-ANA-017 | Every inference emits **evidence objects** (e.g. "freed at X on all paths", "never null-checked", "two writers in threads A and B") | P0 | Evidence linkable from reports |
| FR-ANA-018 | Conservative fallback: when analysis cannot prove a property, choose the safe-to-compile option (raw pointer / `unsafe` wrapper) and mark `HEURISTIC` or `NEEDS_HUMAN` | P0 | No silent optimism |
| FR-ANA-019 | Gold-set tooling: label, store, and score inference against hand-written ground truth | P0 | CI reports accuracy and calibration per release |

### 7.5 Migration planner

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-PLN-001 | Build a module graph by strongly-connected components of the dependency graph | P0 | Cycles collapsed and reported |
| FR-PLN-002 | Order migration leaves-first, minimising cross-module churn | P0 | Plan lists order and rationale |
| FR-PLN-003 | Risk-score each module: LOC, `unsafe` density, global state, macro density, UB sites, test coverage, concurrency, pointer-arithmetic density | P0 | Score explained with contributing factors |
| FR-PLN-004 | Estimate effort, token cost and human-review load per module | P1 | Estimates within 30% of actuals after calibration |
| FR-PLN-005 | Recommend "good first modules" (high value, low risk) | P1 | Ranked list |
| FR-PLN-006 | Detect modules blocked by unsupported constructs, with a reason | P0 | No silent skips |
| FR-PLN-007 | Plan persistence and re-planning after changes | P1 | Plan diff shown |
| FR-PLN-008 | Support user-defined constraints (freeze these files, migrate this first) | P1 | Honoured and validated |

### 7.6 Interface-first translation

**Purpose:** translate declarations (structs, function signatures, globals) before bodies, so function bodies can be translated and verified in parallel against stable interfaces.

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-INT-001 | Produce Rust declarations for all in-scope structs/enums/typedefs/functions/globals | P0 | Compiles as a skeleton crate (bodies stubbed) |
| FR-INT-002 | Choose the **simplest correct types** using constraint solving over ownership, nullability, aliasing and borrow rules; prefer `&T`/`&mut T`/slices/`Option` over raw pointers when provable | P1 | Interfaces admit a semantics-preserving safe implementation, or are marked otherwise |
| FR-INT-003 | Preserve original ABI via `#[repr(C)]` and `extern "C"` shims alongside the idiomatic interface | P0 | Layout assertions pass; C callers link unchanged |
| FR-INT-004 | Interface decisions recorded as Decision Records with confidence | P0 | DR per signature |
| FR-INT-005 | Interface changes propagate transactionally across all call sites (callers in migrated and shimmed code) | P1 | No dangling uses after propagation |
| FR-INT-006 | "Interface freeze": once approved by a human, an interface is locked and later passes must honour it | P1 | Violations rejected |
| FR-INT-007 | Public API compatibility report (what changed for downstream Rust and C users) | P1 | Generated per module |

### 7.7 Transpilation ladder (L0, L1, L2)

#### L0: faithful mechanical translation (P0)
| ID | Requirement | Acceptance criteria |
|---|---|---|
| FR-L0-001 | Emit compilable Rust preserving C semantics exactly (may use `unsafe`) | >=99% functions compile (Tier A), >=95% (B), >=85% (C) |
| FR-L0-002 | Preserve integer semantics explicitly (`wrapping_*`, casts) | No implicit behaviour change |
| FR-L0-003 | Preserve struct layout (`repr(C)`, packed, bitfields via accessors, alignment) | 100% layout equality on FFI-visible types |
| FR-L0-004 | Handle varargs, `setjmp/longjmp`, inline asm by pass-through or flagged stubs, never by fabrication | Flagged items listed |
| FR-L0-005 | Cargo workspace output mirroring module structure | `cargo check` passes |
| FR-L0-006 | L0 is implemented behind a swappable engine interface (`L0Engine`). The v1 engine is C2Rust, wrapped as a pinned subprocess and not forked. A later engine, including our own, replaces it without changing the IR, analysis, L1, verification, or reporting layers | Engine swappable. v1 backend is C2Rust. Own L0 is a later backend, not a second product |

#### L1: deterministic safety lifts (P0)
Rules must be **sound, precondition-checked, individually tested, and transactional**.

| ID | Rewrite | Pri |
|---|---|---|
| FR-L1-001 | `malloc/free` pairs to `Box`/`Vec` | P0 |
| FR-L1-002 | `(ptr, len)` to slices | P0 |
| FR-L1-003 | Nullable pointers to `Option<&T>` / `Option<Box<T>>` | P0 |
| FR-L1-004 | Out-parameters to return values/tuples | P1 |
| FR-L1-005 | Error codes to `Result` with typed errors | P1 |
| FR-L1-006 | `char*` strings to `&str`/`String`/`CStr` with explicit encoding handling | P1 |
| FR-L1-007 | Tagged unions to enums | P1 |
| FR-L1-008 | Globals to `static` with `Mutex`/`OnceLock`/atomics | P1 |
| FR-L1-009 | Pointer arithmetic loops to iterators/index loops with bounds checks | P1 |
| FR-L1-010 | Linked/tree structures to `Box`/`Rc`/`Weak` or arena+index | P2 |
| FR-L1-011 | Callbacks/function pointers to closures/trait objects where call sites allow | P2 |
| FR-L1-012 | Unsafe isolation: wrap residual unsafe in small, documented safe abstractions with stated invariants | P0 |

Cross-cutting L1 requirements:
- FR-L1-100: each rewrite = *apply, compile, test, keep or rollback*; no rewrite may reduce the test pass rate. (P0)
- FR-L1-101: every rewrite is a versioned rule with ID, preconditions, postconditions and unit tests. (P0)
- FR-L1-102: rewrites ordered to a fixed point; progress reported. (P1)
- FR-L1-103: every remaining `unsafe` block is tagged with a taxonomy reason (Appendix D) and a one-line invariant. (P0)

#### L2: LLM-assisted idiomatic refactor (P1)
| ID | Requirement | Acceptance criteria |
|---|---|---|
| FR-L2-001 | Per-function `propose, compile, test, differential-fuzz, repair` loop with bounded retries | >=90% compile within 3 repairs |
| FR-L2-002 | Patch-only, schema-validated outputs (AST edits or unified diffs) | No free-form file rewrites accepted |
| FR-L2-003 | Passes: iterator conversion, state machines to enums, `?` error handling, naming, module structure, doc comments, `clippy::pedantic` cleanup | Clippy warnings/KLOC down >=80% vs L1 |
| FR-L2-004 | Second-model critic on high-risk diffs; disagreement escalates | Escalation rate tracked |
| FR-L2-005 | Style-guide conformance (project-provided rustfmt/clippy config and naming conventions) | Enforced automatically |
| FR-L2-006 | Idiomatic API design suggestions at interface level (builders, newtypes, traits), always human-approved | Proposed as DRs, never auto-applied |
| FR-L2-007 | Every accepted L2 change passes the **full** verification stack | By construction |

### 7.8 LLM orchestration layer

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-LLM-001 | Provider-agnostic interface (hosted frontier models, self-hosted open models) | P0 | Switch models via config |
| FR-LLM-002 | Prompt registry: versioned prompts, each with an eval suite | P0 | No prompt ships without eval results |
| FR-LLM-003 | Structured context assembly from the IR: the function, callers/callees, type definitions, analysis evidence, project rules, relevant prior decisions | P0 | Context size budgeted; contents logged |
| FR-LLM-004 | Constrained structured outputs (JSON schema / diff format); reject and retry on violations | P0 | Malformed-output rate tracked |
| FR-LLM-005 | Self-consistency sampling (k candidates) with agreement as a confidence feature | P1 | Agreement feeds calibrator |
| FR-LLM-006 | Model routing: strong model for ownership/semantic ambiguity; cheap model for naming/docs; configurable | P1 | Cost per KLOC reduced vs single-model baseline |
| FR-LLM-007 | Caching by content hash of (prompt, context, model version); replay from cache | P0 | Re-runs are free and identical |
| FR-LLM-008 | Pinned model versions and logged parameters; temperature policy | P0 | Reproducibility >=95% of functions |
| FR-LLM-009 | Repair loop feeding compiler errors, failing test diffs, sanitizer reports and fuzz counterexamples back to the model | P0 | Convergence rate tracked |
| FR-LLM-010 | Hallucination guards: API existence check against the actual crate graph, forbid invented crates/functions, verify imports resolve | P0 | Zero accepted patches with unresolved symbols |
| FR-LLM-011 | Prompt-injection hygiene: source comments and strings are data, never instructions | P0 | Red-team suite passes |
| FR-LLM-012 | Budget controls: per-run, per-module and per-function token/cost ceilings with graceful degradation to lower tier | P1 | Hard stop respected |
| FR-LLM-013 | Test and fuzz-harness generation (characterisation tests, property tests, invariants) validated by coverage and mutation score | P1 | Generated tests must kill injected mutants to be kept |
| FR-LLM-014 | Natural-language explanations of uncertain decisions for the review console | P1 | Explanations grounded in evidence objects only |
| FR-LLM-015 | Local-model mode with documented minimum capability and expected quality drop | P1 | Works fully offline |

### 7.9 Verification engine (the moat)

Verification runs in layers, cheapest first. Each layer returns a structured result attached to Decision Records.

| ID | Layer / requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-VER-001 | `cargo check`, `cargo build`, clippy, rustfmt | P0 | Gate for all changes |
| FR-VER-002 | **Original-test port/run:** run the project's own tests against the migrated module through the shim ABI, side by side with the original | P0 | >=98% pass on Tier A-B |
| FR-VER-003 | **Differential testing:** identical inputs to C and Rust, compare return values, outputs, errors, memory side effects visible through the API | P0 | Divergence rate 0 per 10M execs (or triaged as source UB) |
| FR-VER-004 | **Fuzz-based equivalence:** shared-corpus, coverage-guided fuzzing (libFuzzer/AFL++/`cargo-fuzz`) of both sides | P0 | Coverage >=90% line, >=80% branch of migrated code or documented gaps |
| FR-VER-005 | **Sanitizer cross-check:** run the C side under ASan/UBSan/MSan/TSan to separate "bug in migration" from "bug in source" | P0 | Source-UB inventory attached |
| FR-VER-006 | **Layout verification:** `size_of`, `align_of`, field offsets match C for all FFI-visible types | P0 | 100% match |
| FR-VER-007 | **Property-based tests** (`proptest`) from LLM-proposed and mined invariants | P1 | Invariants validated against C first |
| FR-VER-008 | **Bounded/formal checks** (Kani, CBMC, Miri) on critical function classes: parsers, bounds logic, arithmetic, crypto primitives | P1 | >=80% of critical-class functions proven or exhaustively tested |
| FR-VER-009 | **Performance regression gate:** benchmark and flag slowdowns above a threshold | P1 | Default alert >10% |
| FR-VER-010 | **Binary-size and resource gate** (embedded) | P2 | Thresholds configurable |
| FR-VER-011 | **Verifier strength measurement (mutation testing of migrations):** inject known bug classes (off-by-one, flipped condition, dropped error path, wrong cast, missing bounds check) into migrated Rust; measure the fraction the verifier catches | P0 | Kill rate >=95% overall, >=99% for security-relevant classes |
| FR-VER-012 | **Held-out verification suite:** independent fuzz corpora and tests never shown to generators; used to estimate silent-bug rate | P0 | Silent-bug rate <0.5% of accepted functions |
| FR-VER-013 | **Behaviour-contract definition:** per module, an explicit statement of what is observable and what is out of contract (e.g. timing, uninitialised memory contents, source UB) | P0 | Contract stored with module and printed in certificate |
| FR-VER-014 | **Flakiness handling:** detect nondeterministic tests, quarantine, report | P1 | Flaky tests never silently pass or fail a change |
| FR-VER-015 | **Concurrency verification:** race detection (TSan/loom for Rust) and stress runs for threaded modules | P2 | Race reports compared across C and Rust |
| FR-VER-016 | Verifier plugins (new oracles can be added without core changes) | P2 | Documented interface |
| FR-VER-017 | Emulator/hardware-in-the-loop hooks for embedded targets | P3 | QEMU path documented |
| FR-VER-018 | Test-suite quality assessment: coverage and mutation score of the *original* tests; warn when evidence is weak | P1 | Weak suites trigger generated characterisation tests |

### 7.10 Confidence and Decision Records

**This is the signature feature.** Every migration decision produces a Decision Record (DR).

#### 7.10.1 Decision kinds
`POINTER_KIND`, `NULLABILITY`, `LIFETIME`, `BUFFER_LEN_PAIR`, `ERROR_CONVENTION`, `OUT_PARAM`, `TAGGED_UNION`, `GLOBAL_STATE`, `STRING_REPR`, `MACRO_RECONSTRUCTION`, `INTEGER_SEMANTICS`, `CONCURRENCY_WRAP`, `UNSAFE_RETAINED`, `API_SHAPE`, `L1_REWRITE`, `L2_REFACTOR`, `CONFIG_SPLIT`, `UB_RESOLUTION`.

#### 7.10.2 Requirements
| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-CNF-001 | Every decision emits a DR with: id, kind, location (C and Rust), chosen option, alternatives considered, evidence objects, verifier results, evidence tier, confidence, required action | P0 | Schema validated; 100% coverage of decisions |
| FR-CNF-002 | **Evidence tiers:** `PROVEN` (bounded/formal proof or exhaustive test), `VERIFIED` (tests plus differential fuzzing with stated executions and coverage), `HEURISTIC` (analysis agreement only, not yet verified), `NEEDS_HUMAN` (unresolved or contradictory) | P0 | Tier assigned by rule, not by model |
| FR-CNF-003 | **Calibrated confidence:** a probability that the change is behaviour-equivalent under the module's behaviour contract | P0 | Expected calibration error (ECE) <0.05; reliability diagrams in CI |
| FR-CNF-004 | Calibrator features include: analysis agreement, evidence strength, fuzz executions/coverage, repair iterations, self-consistency agreement, critic agreement, rule precondition strength, historical accuracy of that decision kind, source complexity, UB proximity | P0 | Feature importances logged |
| FR-CNF-005 | Calibrator trained on Oxidise's own verification outcomes (including injected-bug trials and held-out suites) and re-trained as data grows | P1 | Versioned calibrators; regression tested |
| FR-CNF-006 | Confidence bands with defined actions: `HIGH` (auto-apply, spot-check sample), `MEDIUM` (apply, flag for review), `LOW` (do not apply; ask human) | P0 | Thresholds configurable per project and per decision kind |
| FR-CNF-007 | **Hard rule:** a confidence value can never exceed what its evidence tier permits (e.g. `HEURISTIC` capped) | P0 | Enforced in code; tested |
| FR-CNF-008 | Aggregation: per function, per module and per project roll-ups with distribution plots; surface the **minimum** and the **tail**, not just the mean | P1 | Reports show worst-N decisions |
| FR-CNF-009 | Worst-case metric: share of decisions that are both high-confidence and wrong <2% | P0 | Measured on gold set and held-out suite |
| FR-CNF-010 | Decision Records immutable and append-only; later changes create new DRs linked to old | P0 | Audit trail intact |
| FR-CNF-011 | Each DR links to reproducible artifacts (prompts, model version, test logs, fuzz corpora, coverage reports) | P0 | Click-through in report |
| FR-CNF-012 | Human override recorded with who/when/why; override outcomes feed calibrator and project rules | P1 | Feedback loop live |
| FR-CNF-013 | Publishable calibration report per release | P2 | Included in release notes |

### 7.11 Interop and incremental coexistence

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-INP-001 | Migrated modules expose the **original C ABI** via `extern "C"`; unmigrated code links without modification | P0 | Existing test suite passes in mixed build |
| FR-INP-002 | Build-system adapters replace a C module with its Rust equivalent in Make/CMake/Meson/Bazel, with an easy revert switch | P0 | `--use-rust=module` toggles per module |
| FR-INP-003 | Bidirectional bindings (`bindgen`/`cbindgen`-style) generated and kept in sync | P0 | Regenerated on change |
| FR-INP-004 | **Dual-run mode:** run C and Rust implementations side by side in staging, compare outputs on live or recorded traffic | P2 | Divergence alerts |
| FR-INP-005 | **Drift detection:** when the original C changes after migration, flag affected Rust, show a re-migration diff, and propose a verified update | P1 | Detects 100% of changed functions with migrated counterparts |
| FR-INP-006 | Allocator and ownership-boundary rules across FFI (who frees what) enforced and documented | P0 | Violations detected by tests and sanitizers |
| FR-INP-007 | Panic-safety at the boundary: panics never unwind into C (`catch_unwind` or abort policy) | P0 | Enforced by default |
| FR-INP-008 | Symbol-visibility and versioning compatibility (shared libs, static libs) | P1 | Verified on reference libs |
| FR-INP-009 | Support Rust-to-C direction for new Rust modules calling legacy C | P1 | Documented pattern |
| FR-INP-010 | Final "cutover" tool: remove shims and C source once all dependents are migrated | P2 | Safe-delete checklist |

### 7.12 Human review workflow

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-REV-001 | Review queue ordered by risk and confidence; filter by module, kind, tier | P1 | Median decision time <=60 s per item |
| FR-REV-002 | Side-by-side C and Rust with highlighted correspondences (via IR back-links) | P1 | Works for macros and inlined code |
| FR-REV-003 | Evidence panel: "why Oxidise thinks this is `&mut [T]`" with links to analysis facts, tests, fuzz results | P1 | Each claim traceable |
| FR-REV-004 | Alternatives panel with one-click accept/override and re-verification of the chosen alternative | P1 | Re-verify <5 min for single function |
| FR-REV-005 | Bulk actions for similar decisions ("apply this ownership rule across all `buf_t` uses") | P1 | Pattern-matched application with verification |
| FR-REV-006 | Comments and assignment (team workflows) | P2 | Integrates with PR comments |
| FR-REV-007 | Review progress and coverage metrics | P2 | Burn-down per module |
| FR-REV-008 | Interfaces: TUI first; web console second; IDE extension (VS Code) optional | P1/P2/P3 | Feature parity for core flows |
| FR-REV-009 | Keyboard-first design and offline operation for the TUI | P2 | No network required |
| FR-REV-010 | Accessibility basics for the web console | P2 | WCAG AA on core flows |

### 7.13 Reporting and equivalence certificates

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-RPT-001 | **Migration report** per run/module: summary, decisions grouped by confidence band, action-required list, `unsafe` inventory, performance deltas, cost, time | P0 | HTML, JSON and Markdown outputs |
| FR-RPT-002 | Report shows distribution and **worst-N** items first | P0 | See Appendix B |
| FR-RPT-003 | **`unsafe` inventory:** each block with taxonomy reason, invariant text, location, and reduction trend vs L0 | P0 | 100% justified-unsafe coverage |
| FR-RPT-004 | **Equivalence certificate** per module: behaviour contract, tests passed, differential execs, coverage, functions proven, UB sites, verifier-strength score, tool/model versions, hashes of source and output | P1 | Machine-readable, human-readable, and signed |
| FR-RPT-005 | Certificate reproducibility: `oxidise verify --certificate X` re-runs and confirms | P1 | Reproduces or explains differences |
| FR-RPT-006 | Compliance exports: memory-safety progress summary, `unsafe` trend, SBOM-style dependency list of introduced crates | P2 | Templates per common frameworks |
| FR-RPT-007 | Trend dashboards across runs: % LOC migrated, `unsafe` density, confidence distribution, cost | P2 | Time-series stored |
| FR-RPT-008 | Diff-friendly report format so reports can be reviewed in PRs | P1 | Stable ordering and IDs |
| FR-RPT-009 | Certificates must state limits honestly (what was *not* verified) | P0 | "Not verified" section mandatory |

### 7.14 CLI

All commands support `--json`, `--quiet`, `--verbose`, `--config`, `--no-network`, `--budget`, and exit codes documented in Appendix A.

| Command | Purpose | Pri |
|---|---|---|
| `oxidise init <path>` | Capture build, detect tests, write `oxidise.toml` | P0 |
| `oxidise analyze` | Build IR, run analyses, produce plan and risk map | P0 |
| `oxidise plan` | Show/edit migration plan | P0 |
| `oxidise migrate <module> [--level 0\|1\|2] [--dry-run]` | Run transpilation ladder with verification | P0 |
| `oxidise verify [module]` | Re-run verification stack; optionally certificate | P0 |
| `oxidise review` | Launch review console | P1 |
| `oxidise report [--format html\|md\|json]` | Generate reports | P0 |
| `oxidise status` | Progress, confidence distribution, `unsafe` trend | P1 |
| `oxidise explain <decision-id>` | Show DR with evidence in terminal | P1 |
| `oxidise rollback <change-id>` | Revert a change | P0 |
| `oxidise rules` | List/add/disable project rules | P1 |
| `oxidise cert <module>` | Build/verify equivalence certificate | P1 |
| `oxidise bench` | Run benchmark corpus scorecard | P0 (internal) |
| `oxidise doctor` | Diagnose environment/toolchain | P1 |
| `oxidise cache` | Inspect/clear caches | P2 |

Requirements:
- FR-CLI-001: every long-running command is resumable and shows progress with ETA. (P0)
- FR-CLI-002: `--dry-run` shows planned changes without writing. (P0)
- FR-CLI-003: all outputs are deterministic given the same inputs/config/model pins. (P0)
- FR-CLI-004: shell completions and man pages. (P2)
- FR-CLI-005: sensible defaults; zero-config first run on a standard CMake project. (P1)

### 7.15 CI/CD and PR integration

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-CI-001 | GitHub Action (and GitLab CI template) running `verify` and posting reports | P1 | Works on reference repos |
| FR-CI-002 | PR generation: one module per PR with report, certificate, and review checklist | P1 | PR body auto-generated |
| FR-CI-003 | Drift check on every C change (see FR-INP-005) | P1 | Fails or warns per policy |
| FR-CI-004 | Cache sharing across CI runs | P2 | Warm run <20% of cold |
| FR-CI-005 | Policy gates: block merge if `unsafe` density rises, confidence tail worsens, or certificates go stale | P2 | Configurable |
| FR-CI-006 | Distributed execution of verification/fuzz jobs | P2 | Linear-ish scaling on workers |

### 7.16 Plugin and extension API

| ID | Requirement | Pri |
|---|---|---|
| FR-PLG-001 | Stable plugin interfaces for: L0 engine, analysers, rewrite rules, verifiers, LLM providers, reporters | P2 |
| FR-PLG-002 | Plugins run sandboxed with declared capabilities | P2 |
| FR-PLG-003 | Versioned API with compatibility policy | P2 |
| FR-PLG-004 | Example plugins and docs | P2 |

### 7.17 Learning from overrides (project rules)

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-RUL-001 | Human overrides generate candidate **project rules** (e.g. "`buf_t.data` always owned `Vec<u8>`") | P1 | Rule shown for approval |
| FR-RUL-002 | Rules are explicit, readable, versioned in the repo (`oxidise-rules.toml`), and testable | P1 | Reviewable like code |
| FR-RUL-003 | Rules applied in later analyses and passed as LLM context | P1 | Repeat-flag rate down >=50% |
| FR-RUL-004 | Rule conflicts detected and reported | P2 | No silent precedence |
| FR-RUL-005 | Optional cross-project rule library (opt-in, privacy-safe) | P3 | Anonymised patterns only |

### 7.18 C++ support

C++ is built in stages with an explicit **detect-and-refuse** policy for out-of-scope constructs.

| Stage | Scope | Target |
|---|---|---|
| S1 | C++ as "better C": classes without inheritance, namespaces, references, overloads, simple `std::vector/string/array`, RAII | >=90% of functions in corpus |
| S2 | Modern C++: `unique_ptr/shared_ptr/optional/variant`, lambdas, `auto`, simple templates, move semantics, `std::map/unordered_map` | >=80% |
| S3 | OO: single/multiple inheritance, virtual dispatch to traits/enum dispatch, operator overloading | >=70% |
| S4 | Heavy templates, SFINAE, CRTP, exceptions, coroutines | Detect and report >=95% of unsupported constructs |

| ID | Requirement | Pri |
|---|---|---|
| FR-CPP-001 | Class/struct to Rust struct + impl; constructors/destructors to `new`/`Drop` with semantics checks | P1 |
| FR-CPP-002 | Template instantiation strategy: map uniform templates to generics; otherwise monomorphise by observed instantiations | P2 |
| FR-CPP-003 | Inheritance/virtual: build class-hierarchy graph; choose trait objects vs enums by closed/open-world analysis | P2 |
| FR-CPP-004 | Exceptions: map to `Result` propagation inside migrated code; `catch_unwind`/abort policy at ABI boundaries | P2 |
| FR-CPP-005 | Move/copy semantics: map to Rust moves; custom copy to `Clone`; flag semantic mismatches | P2 |
| FR-CPP-006 | STL mapping table with coverage report (>=90% of API surface actually used) | P1 |
| FR-CPP-007 | Overload resolution and implicit conversions made explicit | P1 |
| FR-CPP-008 | Strategy option for aliasing-heavy C++: prefer verified-safe patterns, allow documented runtime-checked fallbacks (e.g. `RefCell`) with performance warnings | P2 |
| FR-CPP-009 | C++ certificates identical in structure to C | P1 |
| FR-CPP-010 | Unsupported-construct detector with reasons and workarounds | P0 (for C++) |

### 7.19 Embedded / `no_std` profile

| ID | Requirement | Pri |
|---|---|---|
| FR-EMB-001 | `no_std` output mode: no heap by default, `heapless`/static buffers, explicit allocator policy | P2 |
| FR-EMB-002 | Interrupt-safety and volatile/MMIO patterns mapped to `core::ptr::{read,write}_volatile`/HAL abstractions with flags | P2 |
| FR-EMB-003 | Binary-size and stack-usage gates | P2 |
| FR-EMB-004 | Determinism and timing-sensitivity warnings | P3 |
| FR-EMB-005 | Target triples for common MCU families; QEMU-based verification | P3 |

### 7.20 Security, privacy and deployment modes

| ID | Requirement | Pri | Acceptance criteria |
|---|---|---|---|
| FR-SEC-001 | **Deployment modes:** (a) cloud-hosted models, (b) zero-retention enterprise API, (c) self-hosted, (d) fully air-gapped with local models | P0/P1 | Mode switch in config; mode recorded in certificates |
| FR-SEC-002 | Code never leaves the machine unless the user's configured model policy allows it; explicit per-project allowlist | P0 | Verified by network-egress tests |
| FR-SEC-003 | Secrets scrubbing before any model call (keys, tokens, credentials in code/comments) | P0 | Red-team corpus passes |
| FR-SEC-004 | Prompt-injection defences (FR-LLM-011) | P0 | |
| FR-SEC-005 | Supply-chain hygiene: pinned crate versions, `cargo-deny`/`cargo-audit` in generated workspaces, introduced-dependency report | P1 | |
| FR-SEC-006 | Signed releases, reproducible builds of Oxidise itself | P2 | |
| FR-SEC-007 | Full provenance: model, prompt hash, inputs, tool versions for every generated line | P0 | |
| FR-SEC-008 | Access control and audit logs for team/server deployments | P2 | |
| FR-SEC-009 | Sandbox all execution of untrusted code (running C tests/fuzzers) in containers with resource limits | P0 | Escape tests |
| FR-SEC-010 | Data-retention controls and deletion | P1 | |
| FR-SEC-011 | Export-control and licence-compliance awareness for ingested code (GPL contamination warnings for generated artifacts) | P2 | |

### 7.21 Observability, cost and budget controls

| ID | Requirement | Pri |
|---|---|---|
| FR-OBS-001 | Per-function provenance DB (decisions, attempts, tokens, time, outcomes) | P0 |
| FR-OBS-002 | Cost and token accounting by module, stage and model | P0 |
| FR-OBS-003 | Run traces (OpenTelemetry) for pipeline stages | P2 |
| FR-OBS-004 | Budget caps and projected-cost warnings before runs | P1 |
| FR-OBS-005 | Failure taxonomy dashboard (why functions fail to migrate) | P1 |
| FR-OBS-006 | Opt-in anonymous product telemetry; off by default in air-gapped mode | P2 |

---

## 8. Non-functional requirements

| ID | Area | Requirement |
|---|---|---|
| NFR-001 | Correctness | Zero accepted changes that fail any enabled verifier layer. |
| NFR-002 | Reproducibility | Same input + config + pinned models yields identical or equivalent output for >=95% of functions; all non-determinism logged. |
| NFR-003 | Performance (tool) | Analyse 100k LOC in <10 min on a 16-core workstation; incremental re-analysis of 1% change in <5% of full time. |
| NFR-004 | Scalability | Handle 5M LOC projects via sharding, on-disk IR store, and resumable jobs. |
| NFR-005 | Performance (output) | Migrated code within 1.10x of C runtime on benchmarks by default; larger deltas flagged. |
| NFR-006 | Memory | Analyser memory bounded; degrade precision, not crash, on huge inputs. |
| NFR-007 | Robustness | Frontend failure on one TU never aborts the project; partial results with clear reporting. |
| NFR-008 | Usability | First useful report within 30 minutes on a standard CMake project. |
| NFR-009 | Portability | Linux x86-64 and aarch64 first; macOS second; Windows (WSL first, native later). |
| NFR-010 | Reliability | Crash-safe transactional writes; no partial module state on failure. |
| NFR-011 | Auditability | Every output byte traceable to an input and a decision. |
| NFR-012 | Extensibility | Clear internal module boundaries; plugin API stable once published. |
| NFR-013 | Documentation | Every command, config key, DR kind, rule and metric documented. |
| NFR-014 | Licensing | Dependency licences vetted; output licence implications documented. |
| NFR-015 | Accessibility | CLI colour-blind-safe palettes; web console WCAG AA. |
| NFR-016 | Internationalisation | UTF-8 safe throughout; non-ASCII identifiers/paths supported. |

---

## 9. System architecture

```
                          oxidise.toml / rules.toml
                                     │
C/C++ project ─► [1 Ingest & Build Capture]
                       │  compile_commands, toolchain facts, test inventory
                       ▼
                 [2 Frontend: Clang AST · CFG · macro provenance · config splitting]
                       ▼
                 [3 IR Store  (typed, versioned, queryable)]
                       ▼
                 [4 Semantic Analysis: points-to · alloc/free · nullability ·
                    lifetimes · buffers · errors · concurrency · UB census]
                       ▼
                 [5 Planner: SCC modules · risk · order · cost]
                       ▼
                 [6 Interface-first translation]  ◄── project rules / human overrides
                       ▼
        ┌──────── [7 Ladder: L0 ─► L1 ─► L2] ────────┐
        │              ▲                    │         │
        │   [8 LLM Orchestrator]            │         │
        │   (context · routing · cache ·    │         │
        │    repair loop · critic)          │         │
        │                                   ▼         │
        └──────────► [9 Verification Engine] ◄────────┘
                       build · tests · diff-fuzz · sanitizers ·
                       layout · proofs · perf · mutation strength
                                     ▼
                 [10 Decision Records + Calibrator (confidence)]
                                     ▼
              [11 Review Console] ◄─► [12 Reports & Certificates]
                                     ▼
              [13 Interop: ABI shims · build adapters · drift detection]
                                     ▼
                        Migrated Rust workspace (+ mixed build)
```

### 9.1 Component responsibilities
1. **Ingest:** capture the truth of how code is built and tested.
2. **Frontend:** produce parsed, typed, macro-aware code under each configuration.
3. **IR store:** the single source of program facts; replayable and diffable.
4. **Analysis:** produce evidence-backed facts with confidence.
5. **Planner:** decide what to migrate and in what order.
6. **Interface-first:** fix signatures and types so bodies can parallelise.
7. **Ladder:** transform code through increasing idiomaticity, each step verified.
8. **LLM orchestrator:** supply judgement under strict constraints.
9. **Verification:** the only authority on correctness.
10. **DR + calibrator:** turn evidence into trust.
11. **Review console:** human decisions, fed back as rules.
12. **Reports/certificates:** communicate evidence to humans and auditors.
13. **Interop:** make partial migration practical.

### 9.2 Key design decisions (ADR seeds)
- ADR-001: Rust for the core engine; C++ shim for LibTooling.
- ADR-002: IR is the contract between all stages; no stage reads raw source except the frontend.
- ADR-003: L0 sits behind `L0Engine`. v1 wraps C2Rust (BSD-3-Clause) as a pinned subprocess and does not fork it. Oxidise owns the IR; C2Rust output is an input, not the data model. Own L0 from the IR is required later for C++ and for native macro provenance. C2Rust remains an optional engine and a baseline.
- ADR-004: All model outputs are patches validated against a schema and the verifier.
- ADR-005: Content-addressed caching for every expensive step.
- ADR-006: Datalog (or equivalent constraint solver) considered for points-to/ownership inference.
- ADR-007: SQLite-backed provenance store locally; Postgres for server mode.
- ADR-008: Verification jobs run in containers with resource limits.
- ADR-009: Confidence is computed outside the LLM, from evidence features.

### 9.3 Suggested technology stack
Rust (core), C++ (Clang tooling shim), Python (tooling/eval harness, optional), Souffle or `ascent` (Datalog analyses), SQLite/Postgres, Redis/NATS (job queue, server mode), `cargo` + `clippy` + `miri` + `cargo-fuzz` + AFL++ + `proptest` + Kani + CBMC + sanitizers + `cargo-mutants`, Docker/OCI, OpenTelemetry, a TUI library (e.g. `ratatui`), and a web front end only after the TUI proves the flows.

---

## 10. Data model and schemas

### 10.1 Decision Record (illustrative)
```json
{
  "id": "dr_7f3a9c",
  "kind": "POINTER_KIND",
  "module": "libpng/png_read",
  "location": { "c": "pngrutil.c:412-440", "rust": "png_read/src/util.rs:88-121" },
  "chosen": "&mut [u8]",
  "alternatives": [
    { "option": "Vec<u8> (owned)", "reason_rejected": "no free() on any path" },
    { "option": "*mut u8 (raw)",  "reason_rejected": "slice pairing proven" }
  ],
  "evidence": [
    { "id": "ev_1", "type": "alloc_free_pairing", "summary": "buffer never freed in callee on any path" },
    { "id": "ev_2", "type": "len_pairing", "summary": "param len bounds every deref (loop bound proof)" }
  ],
  "verification": {
    "build": "pass",
    "ported_tests": { "run": 214, "pass": 214 },
    "differential": { "execs": 12400000, "divergences": 0, "line_cov": 0.93, "branch_cov": 0.84 },
    "sanitizers_source": { "asan": "clean", "ubsan": "1 site (signed overflow @ L431)" },
    "proof": "kani: bounds_ok (unwind=16)"
  },
  "tier": "VERIFIED",
  "confidence": 0.962,
  "band": "HIGH",
  "calibrator": "cal_v14",
  "model_provenance": { "model": "<pinned id>", "prompt_hash": "sha256:…", "samples": 5, "agreement": 1.0 },
  "action": "none",
  "created_at": "2026-12-14T10:22:03Z",
  "supersedes": null
}
```

### 10.2 Core entities
`Project`, `Config`, `TranslationUnit`, `Module`, `IRFunction`, `IRType`, `IRPointerFact`, `Evidence`, `DecisionRecord`, `Rewrite`, `Attempt` (LLM or rule), `VerificationRun`, `Counterexample`, `Certificate`, `Rule`, `Override`, `CostLedgerEntry`, `UnsafeBlock`.

### 10.3 Requirements
- DATA-001: all entities have stable IDs and content hashes.
- DATA-002: schemas versioned (semver) with migrations.
- DATA-003: JSON schemas published for all external artifacts (reports, certificates, DRs).
- DATA-004: provenance is append-only.

---

## 11. Benchmark corpus and evaluation framework

The benchmark is a **product asset** and a **credibility asset**.

### 11.1 Corpus
| Tier | Description | Count (target) | Examples of class |
|---|---|---|---|
| A | Tiny, single-file, pure logic | 10+ | JSON parsers, expression evaluators, small hashes |
| B | Mid libraries with tests | 15+ | Compression, YAML/INI parsers, small crypto |
| C | Pointer/macro-heavy | 10+ | Interpreters, key-value stores, text tools |
| D | Stress | 5+ | Large network/crypto subsets, kernel-style idioms |
| E (C++) | Staged difficulty S1-S3 | 10+ | Containers, codecs, utility libs |
| F (embedded) | `no_std`-style firmware modules | 5+ | RTOS pieces, protocol stacks |
| G (seeded bugs) | Known UAF/double-free/leak/overflow cases | 100+ cases | Detection accuracy |

### 11.2 Evaluation components
- **Scorecard harness:** one command computes every metric in section 12 per project and per tier.
- **Baselines:** C2Rust, an existing research system where runnable, and a raw frontier-model translation. Rerun when models or tools update.
- **Gold sets:** ~300 hand-labelled functions for ownership/nullability/buffer inference; ~500 labelled macros.
- **Held-out suites:** independent fuzz corpora and tests never exposed to generators.
- **Mutation harness:** injected migration-bug classes for verifier-strength measurement.
- **Blind human evaluation:** 3+ Rust engineers rate sampled functions for idiomaticity and merge-readiness.
- **Regression gating:** release blocked if any headline metric regresses beyond tolerance.
- **Public leaderboard (optional):** publish corpus and scorecard to build credibility.

---

## 12. Success metrics and targets

### 12.1 North-star
> **Verified-equivalent, mostly-safe, idiomatic KLOC migrated per dollar and per engineer-hour.**

### 12.2 Metrics dictionary and targets (final-product targets; phase targets are yours to set)

| Category | Metric | Definition | Target |
|---|---|---|---|
| Compile | Compile rate | % functions/modules passing `cargo check` | >=99% (A), >=95% (B), >=85% (C) at L0; >=90% within 3 repairs at L2 |
| Correctness | Test pass rate | % original tests passing on Rust | >=98% (A-B) |
| Correctness | Divergence rate | Differential mismatches per 10M execs (excl. triaged source UB) | 0 |
| Correctness | Silent-bug rate | Bugs found by held-out verifiers post-acceptance | <0.5% of functions |
| Safety | `unsafe` density | `unsafe` LOC / total LOC | <15% (A-B) after L1; trending down after L2 |
| Safety | Raw-pointer deref reduction | vs L0 | >=60% (A-B), >=40% (C) |
| Safety | Justified-unsafe | % `unsafe` blocks with reason + invariant | 100% |
| Quality | Clippy warnings/KLOC | pedantic | -80% vs L1 |
| Quality | Idiomaticity | blind human 1-5 | >=4.0 |
| Quality | Merge-readiness | % sampled functions reviewers would merge (minor edits OK) | >=80% |
| Performance | Runtime ratio | Rust/C | <=1.10x default |
| Trust | ECE | calibration error | <0.05 |
| Trust | High-confidence-wrong | % decisions confidence>=0.9 and wrong | <2% |
| Trust | Mutation kill rate | injected bugs caught | >=95% (>=99% security classes) |
| Trust | Fuzz coverage | line/branch of migrated code | >=90% / >=80% |
| Analysis | Ownership-kind accuracy | on gold set | >=85% overall, >=95% high-confidence tier |
| Analysis | Nullability precision | | >=97% |
| Analysis | Buffer-pair recall/precision | | >=80% / >=95% |
| Analysis | Seeded-bug detection | alloc/free bugs found | >=95% with <5% FP |
| Efficiency | Human-touch rate | % functions needing a human decision | <=15% (A-B), <=30% (C) |
| Efficiency | Decision time | median per flagged item | <=60 s |
| Efficiency | Cost/KLOC | tokens + compute | Set from budget; track trend |
| Efficiency | Speed | vs manual estimate | >=5x faster at <=30% cost |
| Scale | Analysis speed | 100k LOC | <10 min |
| Scale | Incremental rerun | 1% change | <5% of full run |
| Adoption | Design-partner pilots | completed | >=3; >=2 convert to paid |
| Adoption | Customer regression rate | in migrated modules | <= equivalent hand-written Rust in same teams |

### 12.3 Kill/pivot signals
- If Oxidise cannot beat the L0 baseline on compile+test rates, rethink architecture.
- If blind reviewers rate L2 output <3.0/5 or silent-bug rate >2%, narrow to the safety-lift (L0+L1) product.
- If mutation kill rate <85%, do **not** market "verified".
- If calibration cannot reach ECE <0.10, drop numeric confidence from marketing and show tiers only.

---

## 13. Risks and mitigations

| # | Risk | Likelihood | Impact | Mitigation |
|---|---|---|---|---|
| R1 | Silent semantic bugs slip through | High | Critical | Layered verification, held-out suites, mutation testing of verifier, honest "not verified" sections |
| R2 | Crowded research field produces better raw translation | High | High | Win on productisation: calibrated trust, coexistence, certificates, UX; reuse published ideas |
| R3 | Source UB makes "equivalence" ill-defined | High | High | UB census, explicit behaviour contract, user-chosen defined behaviour |
| R4 | Legacy code lacks tests | High | High | Generated characterisation tests + fuzz harnesses validated by coverage and mutation score |
| R5 | C++ scope explosion | High | High | Staged subsets; detect-and-refuse is a valid output |
| R6 | Cost per KLOC too high | Medium | High | Deterministic-first, routing, caching, budgets |
| R7 | Calibration fails to generalise across codebases | Medium | High | Per-project recalibration, conservative caps by tier, report uncertainty |
| R8 | Whole-program analysis does not scale | Medium | Medium | Sharding, precision degradation, conservative fallbacks |
| R9 | Customers cannot send code to cloud models | Medium | High | Air-gapped mode with local models; zero-retention options |
| R10 | Build-system diversity | High | Medium | Start with `compile_commands.json`; adapters over time |
| R11 | Model drift/upgrade changes outputs | Medium | Medium | Pinning, caching, regression eval per model change |
| R12 | LLM-generated tests are weak (pass trivially) | Medium | High | Mutation-score gating for generated tests |
| R13 | Licence/IP concerns on generated code | Medium | Medium | Provenance logs, licence scanning, customer-facing policy |
| R14 | Solo-founder bandwidth | High | High | Strict scope control, leverage frontier models for implementation behind spec+tests, reuse OSS components |
| R15 | Over-claiming ("provably safe") damages credibility | Medium | High | Language discipline: claims tied to certificate contents only |
| R16 | Prompt injection via source comments | Low-Med | High | Treat source as data; red-team suite |
| R17 | Performance regressions in output | Medium | Medium | Perf gates and flagged runtime-checked fallbacks |

---

## 14. Dependencies and build-vs-reuse decisions

| Component | Reuse candidate | Decision guidance |
|---|---|---|
| Parsing/AST | Clang/LibTooling | Reuse (non-negotiable) |
| L0 transpiler | C2Rust (BSD-3-Clause) | Wrap C2Rust as a pinned subprocess for v1; build own L0 from the IR in v3. Do not fork. |
| Macro/config handling | Ideas from published preprocessor-aware work | Build natively on provenance map |
| Points-to | Existing analysis frameworks / Datalog | Prototype on Datalog; optimise later |
| Fuzzing | libFuzzer, AFL++, `cargo-fuzz` | Reuse |
| Bounded proofs | Kani, CBMC | Reuse, selectively |
| Mutation testing | `cargo-mutants` + custom C-side injection | Reuse + extend |
| Bindings | `bindgen`, `cbindgen` | Reuse |
| LLMs | Hosted frontier models; open models for local mode | Provider-agnostic |
| TUI | `ratatui`-class library | Reuse |

External risks: toolchain version churn (Clang/rustc), licensing of reused components, model availability and pricing.

C2Rust dependency notes. The licence text below was read on 14 December 2026 from a local clone at tag `v0.22.1` (commit `e9ccd715597f7d63e8635629f4450e040a230118`). Web pages are not a source for these notes.

- Licence BSD-3-Clause. `LICENSE` at that commit is the standard three-clause text: retain copyright notices in source redistributions, reproduce them in binary redistributions' documentation, and do not use the copyright holders' names to endorse derived products. Copyright holders named in that file: Galois, Inc. and Immunant, Inc.
- The same file names one third-party package: `c2rust-ast-printer`, dual-licensed Apache-2.0 and MIT. It does not name a refactor walker. The file at remote `HEAD` `2002a713` adds that walker line. The pin does not include it.
- Compatible with an Apache-2.0 or MIT OR Apache-2.0 Oxidise.
- Maintenance on that clone: last commit on the recorded `HEAD` is 11 December 2026, last release tag is `v0.22.1` on 10 February 2026, and that `HEAD` has 428 commits in the six months before 14 December 2026.
- Still `[UNVERIFIED]`, and still assigned to the C2Rust viability spike: `cargo deny` and `cargo about` on that commit, a container build, and `cargo install c2rust` on stable. The checkout's `rust-toolchain.toml` is `nightly-2022-08-08`. CI at the tag builds with that nightly. The README says the transpile crates can also build on stable. That stable command was not run.

---

## 15. Go-to-market, packaging and licensing

### 15.1 Wedge
**"Evidence-backed C to Rust migration for memory-safety compliance."** Sell the certificate and audit trail, not just the code.

### 15.2 First customers
Embedded/IoT vendors, security-conscious infrastructure teams, defence/government contractors, and OSS foundations. Pick **one** primary persona for the first design partners (recommendation: C libraries with decent test suites in a security-sensitive domain).

### 15.3 Demos that sell
1. Migrate a well-known small C library live; show passing tests and a certificate.
2. A seeded use-after-free found during migration.
3. A chart of `unsafe` density and confidence distribution improving across stages.
4. Incremental coexistence: swap one module into an existing build and run the product's test suite.

### 15.4 Packaging
- **Community/CLI** (open core candidates: benchmark corpus, scorecard, IR schema, basic rules).
- **Team** (review console, PR bot, certificates, dashboards).
- **Enterprise** (self-hosted/air-gapped, SSO/audit logs, support, compliance exports).

### 15.5 Pricing hypotheses
Per-KLOC verified-migrated, annual platform licence, or per-seat for review console; self-hosted premium. Validate with design partners.

### 15.6 Open-source strategy (to decide)
Publishing corpus + scorecard builds credibility; keeping calibrator, orchestration and certificate signing proprietary protects the moat.

---

## 16. Open questions

1. C-first v1, or is there a design partner who needs C++ immediately?
2. Reuse C2Rust internals for L0 or write an own L0 from the IR?
3. Which single persona and domain first (embedded, security-compliance, OSS)?
4. Cloud models only at first, or local-model mode from the start?
5. Which licence for the core and for the corpus/scorecard?
6. Which build systems must be first-class beyond CMake and Make?
7. How strict should "verified" claims be in marketing (tier-only vs numeric)?
8. What behaviour contract defaults are acceptable for source UB (trap, wrap, user-chosen)?
9. Hosting model for the review console (local-only vs team server)?
10. Is academic publication (calibrated confidence for LLM-assisted migration) a goal alongside the product?
11. Naming/trademark clearance for "Oxidise" and the `oxidise` crate/binary names.

---

## 17. Appendices

### Appendix A: CLI reference (condensed)

```
oxidise init <path> [--container] [--config oxidise.toml]
oxidise analyze [--modules a,b] [--configs debug,release] [--jobs N]
oxidise plan [--edit] [--export json]
oxidise migrate <module> [--level 0|1|2] [--dry-run] [--budget $N] [--model <id>] [--no-network]
oxidise verify [module] [--layers build,tests,diff,fuzz,san,proof] [--execs N] [--certificate]
oxidise review [--web|--tui] [--filter band=LOW,kind=POINTER_KIND]
oxidise report [--format html|md|json] [--module X] [--worst N]
oxidise status [--trend]
oxidise explain <decision-id>
oxidise rollback <change-id>
oxidise rules {list|add|disable|test}
oxidise cert {build|verify} <module>
oxidise bench [--tier A,B] [--baseline c2rust]
oxidise doctor
```
**Exit codes:** `0` success; `1` general error; `2` usage; `10` verification failed; `11` low-confidence items require review; `12` budget exceeded; `13` environment/toolchain problem; `14` unsupported construct blocked migration.

### Appendix B: Migration report mock

```
OXIDISE MIGRATION REPORT  ·  module: libfoo/parser  ·  run: 2026-12-14T10:22Z
────────────────────────────────────────────────────────────────────────────
Summary
  Functions migrated:   212 / 224   (12 need human review)
  Evidence tiers:       PROVEN 31 · VERIFIED 158 · HEURISTIC 23 · NEEDS_HUMAN 12
  Confidence:           median 0.97 · p5 0.71 · worst 0.22
  unsafe:               L0 100% → now 6.4% of LOC (14 blocks, all justified)
  Tests:                214/214 ported tests pass
  Differential fuzz:    48.2M execs · 0 divergences · line cov 93% · branch cov 84%
  Verifier strength:    mutation kill rate 96.8%
  Performance:          1.03x C runtime · binary +2.1%

ACTION REQUIRED (worst first)
  [LOW]    22%  Ownership of `buf` could not be inferred in process_buffer()
           evidence: freed on 2 of 3 exit paths; aliased via ctx->cache
           options: Vec<u8> (owned) · &mut [u8] · retain *mut u8 (unsafe)
           → oxidise explain dr_9c21
  [MEDIUM] 71%  Raw pointer converted to &mut in parse_header()
  ...

HIGH-CONFIDENCE SAMPLE (spot-check)
  [HIGH]   94%  malloc/free pattern → Vec<u8>          (VERIFIED)
  [HIGH]   98%  struct token_t → #[repr(C)] struct      (PROVEN layout)

NOT VERIFIED (mandatory section)
  · Timing behaviour · behaviour under signal interruption · 3 functions with source UB (see UB census)
```

### Appendix C: ADR template
```
ADR-NNN: <title>
Status: proposed | accepted | superseded
Context: <forces, constraints>
Decision: <what and why>
Alternatives considered: <list>
Consequences: <good, bad, follow-ups>
Evidence: <benchmarks/experiments>
```

### Appendix D: `unsafe` reason taxonomy
`FFI_BOUNDARY`, `POINTER_ARITHMETIC`, `UNION_PUNNING`, `ALIASING_UNPROVEN`, `SELF_REFERENTIAL`, `MMIO_VOLATILE`, `INLINE_ASM`, `VARARGS`, `SETJMP_LONGJMP`, `UNINIT_MEMORY`, `PERFORMANCE_CRITICAL`, `UNSUPPORTED_CONSTRUCT`, `OTHER (requires text)`. Each block must also carry a one-sentence invariant that a reviewer can check.

### Appendix E: LLM prompt contract (summary)
Every model call must specify: task type; IR-derived context with evidence; allowed output schema; forbidden behaviours (no new crates, no invented APIs, no changes outside the patch region, no removing error handling, no changing public ABI unless instructed); the repair history; and a budget. Outputs are validated against the schema, applied transactionally, verified, and discarded if verification fails.

### Appendix F: Requirement-ID prefixes
`ING` ingestion · `FE` frontend · `IR` representation · `ANA` analysis · `PLN` planner · `INT` interfaces · `L0/L1/L2` ladder · `LLM` orchestration · `VER` verification · `CNF` confidence · `INP` interop · `REV` review · `RPT` reporting · `CLI` command line · `CI` integration · `PLG` plugins · `RUL` rules · `CPP` C++ · `EMB` embedded · `SEC` security · `OBS` observability · `NFR` non-functional · `DATA` data.

---

*End of PRD. Next suggested artifacts: (1) phase plan with entry/exit gates (you), (2) IR schema v0, (3) benchmark corpus manifest, (4) ADR log seeded from section 9.2.*

## Revision log

| Date | Item | Change |
|---|---|---|
| 14 December 2026 | Section 2, C2Rust row | One line: C2Rust is the chosen v1 L0 engine, wrapped not forked. Preprocessing and C++ gaps are Oxidise layers on top. |
| 14 December 2026 | FR-L0-006 | Promoted from an option to a firm requirement. L0 sits behind `L0Engine`. The v1 engine is C2Rust. |
| 14 December 2026 | Section 9.2, ADR-003 | Records the wrap, the IR ownership rule, and own L0 later for C++ and macro provenance. |
| 14 December 2026 | Section 14, L0 row | Set to wrap C2Rust for v1 and build own L0 from the IR in v3. Do not fork. Licence notes added under the table. |
| 14 December 2026 | Section 14, licence notes | Licence, copyright holders, and the ast-printer notice are taken from `LICENSE` in a local clone at `e9ccd715`. Web pages are not a source. Maintenance dates are from that clone. `cargo deny`, `cargo about`, and a build stay unverified. |
