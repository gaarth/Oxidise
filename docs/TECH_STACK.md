# Oxidise technical stack

**Status:** planning baseline, 14 December 2026
**Readers:** Gaarth, Siddhant, and later contributors
**Pairs with:** [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) and [OXIDISE_PRD.md](OXIDISE_PRD.md)

Versions below were read from upstream project pages or crates.io on 14 December 2026. A version that was not checked that way is marked `[UNVERIFIED]`. An editable planning choice is marked `[ASSUMPTION]`.

This document specifies what we build with. It does not restate product requirements. Requirement IDs point at the PRD.

## 1. Guiding principles for choosing technology

1. The verifier is the authority. A tool that we cannot pin, sandbox, and re-run does not sit on the critical path.
2. The product is Rust. C++ exists only where Clang LibTooling forces it. Python is not a product language.
3. A linked crate must use a permissive licence on the allowlist in section 11, and its MSRV must be at or below the project MSRV (1.89).
4. External CLI tools may have a higher MSRV. They run on the stable CI job. They are not linked into `oxidise`.
5. Pin versions in the repo from M1.1 onward. This document records the versions we checked. The lockfile, not this prose, is the pin once code exists.
6. Isolate process crashes. The Clang shim and any execution of project C code run out of process.
7. Prefer a boring crate the two of us can debug over a specialised framework we would have to learn before shipping v1.
8. Do not add a dependency for a helper one of us could write in a few lines. Do not invent a framework ahead of a second caller.
9. Determinism beats convenience. Caches are content-addressed. Model names, seeds, and tool versions are inputs, not ambient state.
10. Learning cost is a selection criterion. Neither builder is assumed to have compiler or program-analysis experience. `[ASSUMPTION]`

## 2. Languages and why

### 2.1 Rust

- **Choice:** Rust for the engine, the CLI, analyses, the ladder, verification orchestration, reports, and (from v2) the TUI and model client.
- **Version (verified):** Edition 2024, stabilised in Rust 1.85.0 on 20 February 2025 ([Rust blog](https://blog.rust-lang.org/2025/02/20/Rust-1.85.0/), [edition guide](https://doc.rust-lang.org/stable/edition-guide/rust-2024/)). Develop on stable **1.100.1** (27 November 2026, [Rust blog](https://blog.rust-lang.org/2026/11/27/Rust-1.100.1/)). Project MSRV **1.89**, set by `rusqlite` 0.44.0. Next stable after 1.100.1 is scheduled as 1.101.0 on 24 December 2026; we do not chase it mid-milestone.
- **Why we chose it:** The output of the product is Rust, so the tool and the output share a toolchain. Ownership shows up in the type system of the tool itself. The PRD already seeds this as ADR-001.
- **Alternatives considered and why rejected:** A C++ core would duplicate the language we are trying to leave and would make the verifier (Cargo, Miri, Kani) a foreign process with a worse error story. A Go or Python core would add a second runtime and a weaker story for embedding Rust codegen. We did not evaluate those as serious options.
- **Risks:** Rust 1.100 stabilised the never type. We do not depend on new 1.100 behaviour for MSRV 1.89 builds. Edition 2024 is a one-time cost in the first weeks, paid inside M1.1.
- **Licence:** Rust is MIT OR Apache-2.0. The project licence default is the same dual licence (decision D-01).
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** every FR, NFR, and DATA ID except the C++ shim portion of FR-FE-001 and FR-CPP-*.

### 2.2 C++

- **Choice:** C++20 only inside `oxidise-clang-shim`, an out-of-process executable that uses Clang LibTooling. The Rust process never links `libclang` or `libclang-cpp`.
- **Version (verified):** Language mode C++20, which current LibTooling requires in practice. The compiler for the shim is the Clang from LLVM **23.1.7** (1 December 2026). The C++ standard version LLVM 23 itself requires was not re-read in this session. `[UNVERIFIED]` if 23.1.7 demands a newer mode than C++20; the spike SP-01 records the actual `-std=` flag.
- **Why we chose it:** FR-FE-001 needs the AST, types, and a CFG. `clang::CFG::buildCFG` is a C++ API ([CFG docs](https://clang.llvm.org/doxygen/classclang_1_1CFG.html)). The libclang C API is explicitly not a full view of the C++ AST ([Libclang tutorial](https://clang.llvm.org/docs/LibClang.html): "This C interface to Clang will never provide all of the information representation stored in Clang's C++ AST"). Macro provenance (FR-FE-003) needs `SourceManager` expansion locations, which LibTooling exposes and libclang only partially mirrors.
- **Why out of process, not `cxx`:** `cxx` **1.0.206** (10 December 2026, MIT OR Apache-2.0, MSRV 1.88, [crates.io](https://crates.io/crates/cxx)) is a sound way to call C++ from Rust. We still reject in-process linking for v1. A shim crash must not abort the project (NFR-007). Untrusted parse work must be killable and sandboxable (FR-SEC-009). An in-process `libclang-cpp` also pins the Rust binary to one LLVM ABI and makes Windows and macOS builds much harder.
- **Alternatives considered and why rejected:**
  - `clang-sys` / libclang: stable C ABI, but no CFG, and an incomplete AST. Rejected as the semantic frontend. We do not take a dependency on `clang-sys`. Its crates.io version was not needed for this decision and is not pinned. `[UNVERIFIED]` if someone later proposes it; re-check crates.io before adding it.
  - Tree-sitter: FR-FE-009 allows it only as a non-semantic index. That ID is deferred. It is not a frontend.
  - Compiling the shim into the Rust binary with a `build.rs`: hides a multi-gigabyte LLVM build behind `cargo build`. Rejected. A documented `xtask` builds the shim.
- **Risks:** LLVM's C++ API breaks across major versions. We pin major 23. A TU that crashes the shim is reported and skipped, not fatal. The shim is single-threaded in v1 so we do not debug LibTooling races.
- **Licence:** The shim's own source is MIT OR Apache-2.0, same as the project. It links LLVM, which is Apache-2.0 WITH LLVM-exception ([LLVM download page](https://releases.llvm.org/)). That exception is on the allowlist for this link only.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-FE-001, FR-FE-002, FR-FE-003, FR-FE-007, FR-ING-001, FR-ING-003. From v2 also FR-FE-004, FR-FE-005, FR-FE-006, FR-FE-008, FR-FE-010. From v3 also FR-CPP-001 through FR-CPP-010 and FR-ING-009.

### 2.3 Python

- **Choice:** Python is not a product language. The scorecard, baselines runner, and corpus tooling are Rust commands (`oxidise bench`).
- **Version (verified):** none pinned, because we do not depend on it.
- **Why we chose it:** Two people should not carry a third language. The PRD lists Python as optional for eval tooling. We decline that option until a baseline tool cannot be driven any other way.
- **Alternatives considered and why rejected:** A Python eval harness would be faster to sketch and slower to keep honest. Jupyter notebooks are not a release artifact.
- **Risks:** A published baseline (a research transpiler) may ship only as Python. If that happens, it lives under `benchmarks/baselines/` as an optional, documented, non-CI program. It is not imported by the workspace. That exception needs an ADR. C2Rust's own README at tag v0.22.1 lists Python, via `uv`, as a prerequisite for building C2Rust. That Python stays in the image build of the pinned subprocess. It is not an Oxidise dependency.
- **Licence:** not applicable.
- **Owner:** Siddhant, if the exception is ever proposed. Secondary: Gaarth.
- **Used in:** none of the requirement IDs.

### 2.4 Shell policy

- **Choice:** The product contains no shell logic. Contributor and CI scripts are bash, and they run inside the Linux devcontainer. Windows developers use that container. We do not maintain PowerShell equivalents.
- **Version (verified):** bash as provided by the devcontainer image. The image digest is chosen in SP-01, not guessed here.
- **Why we chose it:** NFR-009 makes Linux the first platform. One shell in one container is enough.
- **Alternatives considered and why rejected:** A `just` runner or `make` wrapper. Rejected until `cargo xtask` is actually insufficient. `xtask` stays inside the workspace and is Rust.
- **Risks:** Bash scripts drift. Keep them short. Anything with logic moves into `xtask`.
- **Licence:** not applicable.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** NFR-009, FR-ING-008.

## 3. System architecture

### 3.1 Component diagram

```mermaid
flowchart LR
  subgraph userProc [oxidise process]
    cli[oxidise CLI]
    ingest[ingest]
    ir[IR and store]
    analysis[analysis]
    plan[planner]
    l0[L0Engine]
    map[source mapping]
    l1[L1 lifts]
    verify[verify orchestrator]
    report[reports and DRs]
  end
  subgraph shimProc [shim process]
    clang[LibTooling shim]
  end
  subgraph l0proc [L0 subprocess]
    c2rust[C2Rust transpile]
  end
  subgraph sandbox [per-job container]
    ctests[C tests and sanitizers]
    fuzz[fuzz and differential]
  end
  project[C project] --> ingest
  ingest --> clang
  clang -->|versioned JSON lines| ir
  ir --> analysis
  analysis --> plan
  plan --> l0
  l0 -->|compile_commands.json| c2rust
  c2rust -->|Rust text, not our IR| map
  map --> ir
  ir --> l1
  l1 --> verify
  verify --> ctests
  verify --> fuzz
  verify --> report
```

`L0Engine` is the only type the planner, L1, verifier, and report crates see. The v1 implementation spawns C2Rust. A later implementation, including our own emitter in v3, replaces that backend without those crates changing. Source mapping runs after the subprocess and before L1. It writes our source locations onto our IR. C2Rust's Rust is an input to that step, not a store format.

v2 adds a model client inside `oxidise` and a local-model process outside it. v3 adds worker processes for distributed verification and a separate web process. Those are not in the v1 diagram because they do not exist in v1.

### 3.2 Data flow

1. `oxidise init` reads the build, writes `oxidise.toml`, and stores toolchain facts.
2. For each translation unit and configuration, the CLI spawns `oxidise-clang-shim` with the compile command.
3. The shim writes a versioned IR fragment to stdout and exits. Non-zero exit is a recorded frontend failure, not a project abort (NFR-007).
4. The Rust side checks the fragment against the IR schema, assigns stable IDs, and stores it.
5. Analyses write evidence objects. They do not emit source.
6. The planner reads the store and writes a plan.
7. The ladder calls `L0Engine`. The v1 backend spawns C2Rust on the captured `compile_commands.json` and does not read C2Rust's Rust as IR. Source mapping attaches original C locations, then L1 rewrites run on our IR. The ladder writes a Cargo workspace plus Decision Records.
8. The verifier runs layers, attaches results to those records, and either keeps or rolls back the change (NFR-010).
9. The report reads records and artifacts. It does not recompute them.

No stage except the shim reads raw C as a semantic source. The CLI may hash source files for cache keys and for the provenance map's anchors. That is ADR-002.

### 3.3 Process boundaries

| Process | Lifetime | Talks to the CLI via | May access the network |
|---|---|---|---|
| `oxidise` | one command | n/a | only if the project model policy allows it (v2+) |
| `oxidise-clang-shim` | one TU in v1 | stdin args, stdout JSON lines, stderr logs | no |
| `c2rust transpile` | one invocation per `L0Engine` call in v1 | argv, captured `compile_commands.json`, Rust files on disk, exit code | no |
| verifier container | one job | mounted workspace, exit code, result files | no |
| model provider | one request (v2) | HTTPS | yes, and only then |
| v3 worker | one leased job | the job protocol | no, except the coordinator |

The shim protocol is versioned. Field `protocol = 1` is the v1 contract. Unknown fields are rejected. The schema file is `docs/schemas/shim-protocol-v1.json` once M1.1 writes it. This planning doc does not create that file.

### 3.4 Library crates and binaries

Binaries:

- `oxidise` — the only user-facing binary in v1 and v2.
- `oxidise-clang-shim` — C++ frontend.
- `oxidise-xtask` — dev tasks, not installed for users.

Library crates (Cargo workspace). Names are the API boundary. Do not create a crate that has one caller and no invariant of its own.

| Crate | Role | First version |
|---|---|---|
| `oxidise-ir` | IR types, IDs, JSON and binary codecs, schema version | v1 |
| `oxidise-store` | SQLite plus content-addressed blobs | v1 |
| `oxidise-ingest` | compile commands, manifest, test inventory, graphs | v1 |
| `oxidise-frontend` | shim protocol client, include graph, provenance | v1 |
| `oxidise-analysis` | dataflow analyses and evidence | v1 |
| `oxidise-plan` | SCC plan and risk score | v1 |
| `oxidise-l0` | `L0Engine` trait and the `c2rust` backend module | v1 |
| `oxidise-ladder` | L1 rules, later L2 apply. Calls `L0Engine`. Does not emit L0 itself | v1 |
| `oxidise-verify` | layer runners and result types | v1 |
| `oxidise-report` | Decision Records, HTML, Markdown, JSON | v1 |
| `oxidise-llm` | provider trait, prompts, cache | v2 |
| `oxidise-review` | TUI | v2 |
| `oxidise-plugin` | published plugin traits | v3 |

`oxidise` the binary depends on the library crates. Library crates do not depend on the binary. `oxidise-llm` is not a dependency of v1 crates.

### 3.5 How the C++ shim is isolated and built

- Source lives in `cpp/oxidise-clang-shim/`.
- Build system is CMake, invoked by `cargo xtask build-shim`, using the unpacked LLVM **23.1.7** `clang+llvm` tarball. Official tarballs exist for Linux x86_64 and Linux arm64 ([LLVM 23.1.7 release](https://github.com/llvm/llvm-project/releases/tag/llvmorg-23.1.7)).
- The shim links Clang's LibTooling static libraries from that tarball. It does not download LLVM during a normal `cargo build`.
- v1 runs one TU per process. A crash, a timeout, or a non-zero status becomes a frontend error record.
- Resource limits in v1 are a wall-clock timeout and an address-space note in the devcontainer. A stronger sandbox (containers, the same one used for project C) is allowed for the shim from M1.6 and required before we parse untrusted third-party trees.
- The Rust client treats stdout as data. It does not execute strings from the shim.

## 4. Repository layout

Monorepo, one Cargo workspace. This tree is the proposal M1.1 creates. Until that milestone, only this document and the PRD exist.

```text
oxidise/
  Cargo.toml                 workspace manifest
  Cargo.lock                 committed from the first Rust commit
  rust-toolchain.toml        channel = 1.100.1, components listed in section 9
  rustfmt.toml
  clippy.toml
  deny.toml                  cargo-deny config, from M1.1
  NOTICE                     C2Rust attribution. No endorsement
  README.md
  LICENSE-MIT
  LICENSE-APACHE
  CONTRIBUTING.md
  CODE_OF_CONDUCT.md
  GOVERNANCE.md
  SECURITY.md
  CHANGELOG.md
  CODEOWNERS
  crates/
    oxidise/                 binary
    oxidise-ir/
    oxidise-store/
    oxidise-ingest/
    oxidise-frontend/
    oxidise-analysis/
    oxidise-plan/
    oxidise-l0/              L0Engine; backends/c2rust.rs is the v1 backend
    oxidise-ladder/          L1 and later L2. No L0 emitter in v1
    oxidise-verify/
    oxidise-report/
    oxidise-llm/             added in v2, absent from the v1 workspace
    oxidise-review/          added in v2
    oxidise-plugin/          added in v3
    xtask/
  cpp/
    oxidise-clang-shim/      CMake project
  docs/
    OXIDISE_PRD.md           requirements. Edited only where a later decision says so
    TECH_STACK.md
    IMPLEMENTATION_PLAN.md
    ARCHITECTURE.md          M1.1 skeleton, expanded at M1.3
    ROADMAP.md
    adr/                     ADR-001 onward
    schemas/                 JSON Schemas for external artifacts
    book/                    mdBook, M1.8 user guide start
  benchmarks/
    corpus/                  Tier A and B in v1; later tiers as scheduled
    baselines/               direct c2rust transpile, same pin as the engine
    scorecard/
  tests/
    fixtures/                tiny C programs used by the walking skeleton
    gold/                    labelled cases, seed set in v1, full set in v2
  third_party/
    licenses/                copied licence texts. Not a source checkout
  tools/                     short bash only; logic belongs in xtask
  .github/
    workflows/
    ISSUE_TEMPLATE/
    PULL_REQUEST_TEMPLATE.md
  .devcontainer/
    devcontainer.json        M1.1, digest pinned in SP-01
```

`oxidise-llm`, `oxidise-review`, and `oxidise-plugin` are not created in v1. Empty crates "for later" are speculative structure and are forbidden by the engineering rules in the implementation plan.

## 5. Core technologies

### 5.1 Clang and LLVM

- **Choice:** LLVM/Clang **23.1.7**, distributed as the official prebuilt `clang+llvm` archive inside the devcontainer and in CI. Not the distro `apt` package.
- **Version (verified):** 23.1.7, published 1 December 2026. Tag `llvmorg-23.1.7`. Licence Apache-2.0 WITH LLVM-exception.
- **Why we chose it:** It is the current patch release on the 23 line as of this document. LibTooling is the non-negotiable frontend (PRD section 14). A tarball pin is reproducible. Distro packages drift.
- **Alternatives considered and why rejected:** LLVM 22.1.x is older and would be a second migration later. LLVM 24 is not released as a stable major we can pin today (23.1.x is the active line on [llvm.org](https://llvm.org/index.html)). Building LLVM from source in CI is too slow for a two-person team.
- **Risks:** Patch releases continue (23.1.8 was scheduled for 15 December 2026 on the LLVM schedule page). We stay on 23.1.7 until an ADR bumps the pin. Major 24 is a planned spike, not an automatic upgrade. LibTooling is a large dependency and a large learning cost; that cost is SP-01 and SP-02, not hidden. At tag v0.22.1 the README says LLVM 7 or later (`README.md` line 54). The CI workflows at that tag actually install libclang 15, 17, and 18 (section 5.11 table). 23.1.7 is outside that matrix. Whether the pin builds against this tarball is `[UNVERIFIED]` (OD-09, SP-09). The shim pin does not move to chase C2Rust.
- **Licence:** Apache-2.0 WITH LLVM-exception.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-FE-001, FR-FE-002, FR-FE-003, FR-FE-007, FR-ING-003, FR-L0-003, FR-VER-006.

### 5.2 IR design and serialisation

- **Choice:** A Rust struct tree in `oxidise-ir`, with stable string IDs. Canonical JSON via `serde` and `serde_json` is the interchange form. A compact binary form is required by FR-IR-003 and is an open decision (OD-01, spike SP-05). Until that spike closes, the binary form is not named and is not faked.
- **Version (verified):** `serde` **1.0.230** (8 December 2026, MIT OR Apache-2.0, MSRV 1.71). `serde_json` **1.0.157** (7 December 2026, MIT OR Apache-2.0, MSRV 1.71). Note: crates.io shows `serde` 1.0.229 as yanked. Do not pin 1.0.229.
- **Why we chose it:** JSON is what we can diff, what the shim can emit, and what reports already speak. `serde` is the Rust default and both crates sit under the MSRV.
- **Alternatives considered and why rejected:** A custom text format would cost a parser before we have a product. Cap'n Proto or Protocol Buffers add a code generator and a second schema language. They stay rejected unless SP-05 shows JSON is too slow for the Tier B corpus.
- **Risks:** JSON is large. That is acceptable in v1. The 1M-LOC store target is FR-IR-009 in v3, not a v1 exit. Schema changes need migrations (FR-IR-005, v2). v1 publishes schema version `1.0.0` and does not promise to read a later version.
- **Licence:** MIT OR Apache-2.0.
- **Owner:** Gaarth for the types and the shim mapping. Siddhant reviews the schema before either side builds on it (M1.3 contract).
- **Used in:** FR-IR-001, FR-IR-002, FR-IR-003, FR-IR-004, FR-IR-008, DATA-001, DATA-003.

### 5.3 IR store

- **Choice:** SQLite through `rusqlite` with the `bundled` feature, plus a content-addressed blob directory for IR bodies. Decision Records and provenance rows are append-only (DATA-004).
- **Version (verified):** `rusqlite` **0.44.0** (10 December 2026, MIT, MSRV **1.89.0**). This MSRV is why the project MSRV is 1.89. The base crate documents support for SQLite 3.45.3 or newer. The exact SQLite version compiled in by `bundled` was not copied out of the crate in this session. `[UNVERIFIED]` bundled SQLite version. Record it from the crate notice during M1.1.
- **Why we chose it:** ADR-007 in the PRD already points at SQLite for the local provenance store. SQL is queryable without a new query language. Bundling SQLite avoids a system-library version skew. Both of us can inspect the database with the SQLite CLI.
- **Alternatives considered and why rejected:**
  - Postgres: ADR-007 reserves it for a server mode. There is no server in v1 or v2. Rejected until v3 if a team deployment needs it (FR-SEC-008).
  - `redb` or another pure-Rust key-value store: good crash behaviour, poor ad-hoc queries. Rejected as the primary store. Not version-pinned because we are not taking the dependency. `[UNVERIFIED]` any specific `redb` version.
  - Files of JSON only: no indexes. Fails FR-IR-009 later and makes Decision Record queries painful now.
- **Risks:** SQLite writers are single-process. v1 is single-process, so this is fine. v3 distributed mode must not share one SQLite file across machines; that is called out in section 13. The bundled SQLite licence notice must be recorded before the first release (NFR-014). Rusqlite's README says bundled libraries have their own notices. Do not assume the notice text here.
- **Licence:** `rusqlite` and `libsqlite3-sys` are MIT. Bundled SQLite's notice is `[UNVERIFIED]` until M1.1.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-IR-004, FR-IR-009 (v3 acceptance), FR-OBS-001, FR-CNF-010, DATA-001, DATA-004, NFR-010.

### 5.4 Analysis engine

- **Choice for v1:** a Rust worklist dataflow in `oxidise-analysis`. Intraprocedural, then a simple call-graph propagation for alloc/free, nullability, and buffer/length pairing. No Datalog runtime in v1.
- **Version (verified):** no analysis framework crate. The implementation is ours. `rayon` **1.12.0** (14 April 2026, MIT OR Apache-2.0, MSRV 1.80) is allowed for parallel TU scheduling, not for the dataflow itself.
- **Why we chose it:** v1 analyses are specific (FR-ANA-002, FR-ANA-004, FR-ANA-005, FR-ANA-011). A worklist is something we can test with seeded cases and explain in review. Learning Soufflé or a Datalog macro system at the same time as learning Clang is two learning curves on the critical path.
- **v2 candidate:** `ascent` **0.8.1** (29 August 2026, MIT, MSRV 1.85, [crates.io](https://crates.io/crates/ascent)). Spike SP-04 decides whether points-to (FR-ANA-001) is written in `ascent` or stays a Rust worklist. Pre-1.0: the API can break.
- **Alternatives considered and why rejected:**
  - Soufflé **2.5** (24 March 2025, UPL-1.0). Strong static-analysis Datalog, and the PRD names it. Rejected for v1 because it is a separate language, a C++ build, and the 2.5 release notes record sporadic concurrency issues on ARM. It can be reconsidered only if SP-04 fails and a follow-up spike says `ascent` cannot express the analysis. That follow-up is not scheduled. It would need a new decision.
  - A full context-sensitive points-to in v1: the PRD target includes 1M LOC. That scale is not a v1 exit. FR-ANA-001 is a v2 ID. Stuffing it into v1 would sink the walking skeleton.
- **Risks:** Hand-rolled dataflow will be wrong at joins and at indirect calls. v1 must over-approximate and mark `HEURISTIC` or `NEEDS_HUMAN` (FR-ANA-018). Soundness is tested on seeded cases, not claimed for all C.
- **Licence:** project dual licence. `rayon` MIT OR Apache-2.0. `ascent` MIT, only if SP-04 accepts it.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-ANA-002, FR-ANA-004, FR-ANA-005, FR-ANA-011, FR-ANA-012, FR-ANA-017, FR-ANA-018 in v1. FR-ANA-001 and the rest of FR-ANA-* in v2, except IDs the implementation plan marks otherwise.

### 5.5 Concurrency model

- **Choice:** OS threads. One shim process per TU, bounded by a job limit in `oxidise.toml` (default: number of CPUs). `rayon` 1.12.0 for data-parallel work that is pure (hashing, independent TU stores). No async runtime in v1.
- **Version (verified):** `rayon` 1.12.0 as above. The standard library threads ship with the toolchain.
- **Why we chose it:** The work is process-shaped and CPU-shaped. An async runtime would be a second scheduling model for no I/O benefit in v1.
- **Alternatives considered and why rejected:** Tokio. Useful in v2 for model HTTP, and we will add it then only inside `oxidise-llm`. Its version is not pinned in this document because v1 does not depend on it. Pin it when FR-LLM-001 is implemented, from crates.io, and do not guess now. `[UNVERIFIED]` Tokio version.
- **Risks:** Unbounded shim fan-out will exhaust RAM. The job limit is mandatory. SQLite writes are serialised on one connection.
- **Licence:** `rayon` MIT OR Apache-2.0.
- **Owner:** Gaarth for the job pool. Siddhant for analysis parallelism. Each is secondary on the other's side.
- **Used in:** NFR-003 (v3 numbers), NFR-006 (v3), FR-FE-008 (v2), FR-CLI-001.

### 5.6 Caching

- **Choice:** Content-addressed cache. Key material is BLAKE3 of the canonical inputs (source bytes, compile command, shim protocol version, tool versions, and in v2 the prompt, context, and model id).
- **Version (verified):** `blake3` **1.8.9** (1 December 2026). Licence on crates.io: CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception.
- **Why we chose it:** ADR-005. Re-runs of unchanged TUs and, later, unchanged model calls must be free (FR-LLM-007). BLAKE3 is fast and the crate is maintained.
- **Alternatives considered and why rejected:** SHA-256 from the standard library is fine cryptographically and slower. We do not need a cryptographic hash for cache keys. We still use SHA-256 where an external certificate format expects it (FR-RPT-004, v2). `cacache` was not evaluated far enough to pin a version. `[UNVERIFIED]` `cacache` version. A directory of files named by the hex digest is enough for v1.
- **Risks:** A missing input in the hash (for example the shim git revision) causes false cache hits. The hash preimage list is part of the IR schema contract and is reviewed.
- **Licence:** CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception. We take Apache-2.0 to stay inside the usual dual-licence story.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** ADR-005, FR-LLM-007, FR-CLI-003, NFR-002, FR-CI-004 (v3).

### 5.7 Config format

- **Choice:** TOML for `oxidise.toml` and, in v2, `oxidise-rules.toml`.
- **Version (verified):** `toml` **1.2.3+spec-1.1.0** (25 November 2026, MIT OR Apache-2.0, MSRV 1.85). The `+spec-1.1.0` suffix means TOML 1.1.0 support as published by that crate.
- **Why we chose it:** FR-ING-010 names `oxidise.toml`. TOML is what Cargo already uses. The crate is serde-compatible.
- **Alternatives considered and why rejected:** JSON for the manifest. Harder for humans to comment. YAML. We do not want a YAML parser in the security-sensitive path.
- **Risks:** TOML 1.1 vs 1.0 surprises. The documented schema for `oxidise.toml` sticks to TOML 1.0 features unless we have a reason not to. Comments and formatting: if we rewrite the file, we use `toml_edit` rather than a lossy round trip. `toml_edit`'s version was not checked. `[UNVERIFIED]` `toml_edit` version. Do not add it until a task rewrites user manifests.
- **Licence:** MIT OR Apache-2.0.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-ING-010, FR-CLI-005, FR-RUL-002, FR-SEC-001.

### 5.8 CLI framework

- **Choice:** `clap` with the derive API.
- **Version (verified):** `clap` **4.6.10** (24 November 2026, MIT OR Apache-2.0, MSRV 1.85).
- **Why we chose it:** FR-CLI-* needs subcommands, `--json`, and stable help text. `clap` is the common choice and is maintained.
- **Alternatives considered and why rejected:** Hand-rolled argv parsing. Worse help and worse errors. `argh` was not compared in enough detail to cite a version. `[UNVERIFIED]` `argh` version. We are not blocked on that comparison.
- **Risks:** Derive macros complicate compile errors in the first weeks. That is acceptable.
- **Licence:** MIT OR Apache-2.0.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-CLI-001, FR-CLI-002, FR-CLI-003, FR-CLI-004, FR-CLI-005.

### 5.9 Logging and tracing

- **Choice:** `tracing` for spans, `tracing-subscriber` for the CLI formatter. `--verbose` raises the filter. `--quiet` leaves errors only. `--json` on a command is for machine output, not for logs. Logs go to stderr.
- **Version (verified):** `tracing` **0.1.44** (18 December 2025, MIT, MSRV 1.65). `tracing-subscriber` **0.3.23** (13 March 2026, MIT, MSRV 1.65). The crates.io page for the subscriber crate is `tracing-subscriber` / `tracing_subscriber`.
- **Why we chose it:** Pipeline stages need spans (ingest, shim, analyse, verify) more than they need printf. OpenTelemetry export is FR-OBS-003 and is v3. We do not add an OTel crate in v1.
- **Alternatives considered and why rejected:** `log` plus `env_logger`. Less structure for a multi-stage pipeline. The `log` facade version was not checked because we are not depending on it directly. `[UNVERIFIED]` `log` version.
- **Risks:** `tracing` 0.1.44 is a year old as of this document and still the latest on crates.io. That is acceptable. Do not enable `tokio` features until `oxidise-llm` exists.
- **Licence:** MIT.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-OBS-001, FR-CLI-001, FR-OBS-003 (export comes later; spans start in v1).

### 5.10 Error handling policy

- **Choice:** `thiserror` 2 for library error enums. `anyhow` only in the `oxidise` binary, in `xtask`, and in tests. Library crates do not return `anyhow::Error`.
- **Version (verified):** `thiserror` **2.0.21** (23 September 2026, MIT OR Apache-2.0, MSRV 1.77). `anyhow` **1.0.105** (23 November 2026, MIT OR Apache-2.0, MSRV 1.68).
- **Why we chose it:** This is the split both crates document: libraries expose typed errors, applications add context. Callers of `oxidise-ir` or `oxidise-verify` must be able to match on failure classes (schema mismatch, shim crash, verifier failed, budget exceeded).
- **Rules:**
  - Every library error implements `std::error::Error` and includes the operation and the path or entity id.
  - `?` across a crate boundary maps through `thiserror`'s `#[from]` only when the source error is part of that crate's public story.
  - No `unwrap` or `expect` in non-test code unless the line states the invariant in the message.
  - CLI exit codes follow PRD Appendix A. The mapping from error type to exit code lives in the binary, not in library crates.
- **Alternatives considered and why rejected:** `anyhow` everywhere. It erases the verifier-failed versus usage-error distinction the exit codes need. A hand-written `Error` for every crate. More code, same behaviour; `thiserror` does not appear in the public API surface beyond the derived impls, which is the property we want.
- **Risks:** `thiserror` 2 is a major line. Do not mix 1.x and 2.x.
- **Licence:** MIT OR Apache-2.0 for both.
- **Owner:** Gaarth for the policy. Each crate owner applies it. Secondary reviewer is the other person, on every PR.
- **Used in:** NFR-007, NFR-010, FR-CLI-001, and every library crate.

### 5.11 L0 engine: C2Rust behind `L0Engine`

- **Choice:** Wrap C2Rust. Do not fork it and do not vendor its source. `oxidise-l0` defines `L0Engine`. The v1 backend spawns the pinned `c2rust transpile` binary on our captured `compile_commands.json`. Oxidise owns the IR. C2Rust's Rust text is an input to source mapping, then discarded as a data model. Our own emitter from the IR is v3 (M3.0), required for C++ and for macro provenance C2Rust does not keep. After that, C2Rust stays an optional `L0Engine` backend and the scorecard baseline.
- **Version (verified 14 December 2026 from a local clone, not from a web copy):** Tag `v0.22.1`, commit `e9ccd715597f7d63e8635629f4450e040a230118`, committed 10 February 2026. That commit is the pin. Remote `HEAD` the same day was `2002a713728aba173a1d2f6ab5ff2eecc6b4314c` (committed 11 December 2026) and is not the pin. The crates.io publish date is `[UNVERIFIED]` in this audit. The evidence table below is the source list. Do not build from `master`.
- **Why we chose it:** v1 needs a faithful unsafe translation without spending the milestone on an emitter. The README's own goal is preserved behaviour and passing tests, with safe idiomatic Rust left to later work. That split matches L1 and L2 staying ours. A subprocess crash does not kill the engine (NFR-007), and we can sandbox the binary (FR-SEC-009).
- **Alternatives considered and why rejected:**
  - Own L0 from the IR in v1. Rejected for v1. It is the v3 engine (C++ and native macro provenance). SP-09 can still force it earlier if the wrap fails the go line.
  - Forking or patching C2Rust. Rejected. We would own their LLVM build and their notices, and a fork drifts from the baseline.
  - Linking `c2rust-transpile` into the workspace. Rejected. The pin's refactor tools want a nightly, and a linked copy puts their transitive licences on our `cargo deny` graph. The audit of that tree is a separate checkout at the pinned commit.
  - Corrode. Historical. Not a candidate.
- **Risks:** Source mapping is the main one. `src_loc` on items is line and column only (`c2rust-transpile/src/translator/mod.rs` lines 1300–1304). A file path in that attribute was not found. `docs/known-limitations.md` lines 9 and 23 say comment preservation is partial and macros are unimplemented. Locations after the preprocessor may not be the project's original lines. The 95% mapping target stays `[UNVERIFIED]` until SP-09. A build of this pin, including against LLVM 23.1.7, was not run. `setjmp`/`longjmp` are "likely won't ever support" (`docs/known-limitations.md` line 28), so FR-L0-004 is a flagged stub in our adapter. C++ is outside the C99 sentence in `README.md` line 17. An explicit rejection diagnostic for `.cpp` was not in `known-limitations.md`. That diagnostic text stays `[UNVERIFIED]`. That remote `HEAD` has 428 commits in the six months before 14 December 2026, and the last tag is 10 February 2026, so the pin can go stale (R-28). GNU C that C2Rust skips must be flagged by our adapter (FR-FE-002, FR-L0-004).
- **Licence:** BSD-3-Clause, from `LICENSE` lines 1–16 at `e9ccd715`. Copyright 2017–2019 Galois, Inc. and Immunant, Inc. The third-party notice at that tag names only `c2rust-ast-printer` (Apache-2.0 and MIT; `c2rust-ast-printer/COPYRIGHT`, `LICENSE-APACHE`, `LICENSE-MIT`; crate field `MIT OR Apache-2.0`). The same `LICENSE` at remote `HEAD` adds one line for MIT-licensed AST walkers copied into `c2rust-refactor`. That line and that `COPYRIGHT` file are not in the pin. No `NOTICE` file exists at the pin. `cargo deny` and `cargo about` on the checkout were not run (`cargo-about` version `[UNVERIFIED]`). Compatible with MIT OR Apache-2.0 for Oxidise. No README or release text implies endorsement by Galois or Immunant.

Evidence, read 14 December 2026 from a local clone of `https://github.com/immunant/c2rust` checked out at the pin. The clone is outside this repository. Anything not in this table stays `[UNVERIFIED]` and stays on SP-09.

| Fact | Value | Source file and line | Commit | Date verified |
|---|---|---|---|---|
| Pin | Tag `v0.22.1`. Newest release tag that day. | `git rev-parse HEAD` after `git checkout v0.22.1` | `e9ccd715597f7d63e8635629f4450e040a230118` | 14 December 2026 |
| Tag date | Committer date 10 February 2026 | `git log -1 --format=%cI v0.22.1` | same | 14 December 2026 |
| Remote `HEAD` | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c`, committer date 11 December 2026, subject "Run rustfmt". Not the pin. | `git ls-remote HEAD`, then `git log -1` of that SHA | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c` | 14 December 2026 |
| Toolchain file | `channel = "nightly-2022-08-08"`. Components `rustfmt`, `rustc-dev`, `rust-src`, `miri`, `rust-analyzer`. File name is `rust-toolchain.toml`. There is no `rust-toolchain` without the extension. `c2rust/rust-toolchain.toml` and `c2rust-transpile/rust-toolchain.toml` contain `../rust-toolchain.toml`. | `rust-toolchain.toml` lines 1–3 | `e9ccd715597f7d63e8635629f4450e040a230118` | 14 December 2026 |
| Workspace `rust-version` | `"1.65"`. `license = "BSD-3-Clause"`. `version = "0.22.1"`. `edition = "2021"`. | Root `Cargo.toml` lines 27–35 | same | 14 December 2026 |
| Crate MSRV | `c2rust`, `c2rust-transpile`, and `c2rust-ast-exporter` set `version.workspace`, `edition.workspace`, and `license.workspace`. None sets `rust-version`. | Each crate's `Cargo.toml` lines 1–11 | same | 14 December 2026 |
| CI Clang versions exercised | Linux: libclang 18 on `ubuntu-latest` and libclang 15 on `ubuntu-22.04`. macOS: `llvm@17` on `macos-15`. The internal testsuite repeats 18 and 15 and sets `LLVM_CONFIG_PATH=/usr/bin/llvm-config-${version}`. | `.github/workflows/ci.yml` lines 16–24; `.github/workflows/internal-testsuite.yml` lines 22–26 and 114 | same | 14 December 2026 |
| README LLVM sentence | "C2Rust requires LLVM 7 or later". This is prose. CI's exercised range is 15, 17, and 18. | `README.md` line 54 | same | 14 December 2026 |
| Version check in the build | `build.rs` checks that bindgen's libclang major.minor matches the `clang` executable. It does not reject a numeric minimum or maximum. CMake requires 3.5 through 4.0. A comment says a `PRIVATE` link was added for LLVM 6.0. `AstExporter.cpp` has `CLANG_VERSION_MAJOR` branches from below 7 through 21 and above. | `c2rust-ast-exporter/build.rs` lines 32–58; `src/CMakeLists.txt` lines 1 and 96–97; `src/AstExporter.cpp` lines 1382 and 1284 | same | 14 December 2026 |
| `cargo install c2rust` on stable | `[UNVERIFIED]`. README says the transpiler "now builds using a stable Rust compiler" and that `c2rust` and `c2rust-transpile` "can be built on stable rustc". CI does not run that command. CI installs `nightly-2022-08-08` with `rustc-dev` and `nightly-2023-04-15` with `rustfmt`, then runs `cargo build --release`, which follows `rust-toolchain.toml`. Docker was not installed on this machine (`docker` is not a command), so no container build was attempted. | `README.md` lines 94–96 and 150–152; `.github/workflows/ci.yml` lines 63–67 and 111–115 | same | 14 December 2026 |
| Refactor tools need the pinned nightly | Yes. `c2rust-refactor/src/lib.rs` enables `#![feature(rustc_private)]` and `extern crate rustc_driver` (and the other `rustc_*` crates). README says those tools are pinned to `nightly-2022-08-08` and are not published to crates.io. | `c2rust-refactor/src/lib.rs` lines 6–25; `README.md` lines 150–153; `c2rust-refactor/Cargo.toml` line 52 (`rustc_private = true` under rust-analyzer metadata) | same | 14 December 2026 |
| Preprocessor before translation | Yes, as the repo states it. "We run the C preprocessor before translation to Rust." The exporter feeds the file to Clang's `CommonOptionsParser` and does not show a separate preprocessor binary. | `README.md` lines 352–353; `c2rust-ast-exporter/src/AstExporter.cpp` lines 2970–2986 | same | 14 December 2026 |
| `src_loc` | Attribute `c2rust::src_loc` is formatted `"{line}:{column}"` on items. No file path in that string. | `c2rust-transpile/src/translator/mod.rs` lines 1300–1304 | same | 14 December 2026 |
| Known limits at the pin | Macros: unimplemented, might be implementable. `setjmp`/`longjmp`: likely never. Comments: partial. No C++ bullet. | `docs/known-limitations.md` lines 9, 23, 28 | same | 14 December 2026 |
| `LICENSE` at the pin | 16 lines. Copyright 2017–2019 Galois, Inc. and Immunant, Inc. Standard three-clause BSD, including the no-endorsement clause. One third-party bullet: `c2rust-ast-printer`, Apache 2.0 and MIT. | `LICENSE` lines 1–16 | same | 14 December 2026 |
| `LICENSE` versus remote `HEAD` | One added line: `c2rust-refactor`'s copied Rust AST walkers, MIT, see `c2rust-refactor/src/ast_manip/fold/COPYRIGHT`. That path is not in the tag tree. `git log --follow -- LICENSE` at the tag: `04523516d`, `3b54ea7c5`, `e084c5c6a`, `d396c5224`, `117de4df5`. | `git diff v0.22.1 2002a713728aba173a1d2f6ab5ff2eecc6b4314c -- LICENSE` | both SHAs | 14 December 2026 |
| Other licence files at the pin | `c2rust-ast-printer/COPYRIGHT`, `LICENSE-APACHE`, `LICENSE-MIT`. No `NOTICE` file. Workspace `license` is `BSD-3-Clause`. `c2rust-ast-printer` sets `license = "MIT OR Apache-2.0"`. Crates under `cross-checks/` set `license = "BSD-3-Clause"` themselves. A search for `walker` in `LICENSE` and `c2rust-refactor/` at the tag hits comments about a syntax walker, not a licence notice. | `git ls-files` of `LICENSE`, `COPYRIGHT`, `NOTICE`; `c2rust-ast-printer/Cargo.toml` line 10 | same | 14 December 2026 |
| Maintenance | Last commit on the recorded `HEAD`: 11 December 2026. Last release tag: `v0.22.1` on 10 February 2026. Commits on that `HEAD` since six months before 14 December 2026: 428. | `git log -1`, `git for-each-ref refs/tags`, `git rev-list --count --since="6 months ago"` | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c` | 14 December 2026 |
| Container build and a sample transpile | `[UNVERIFIED]`. `docker` is not installed. No image, no `cargo build --release`, no `compile_commands.json` run. | Shell: `The term 'docker' is not recognized` | n/a | 14 December 2026 |
| `HEAD` toolchain, not the pin | `nightly-2025-01-01`. README at that commit says LLVM 15 or later, and pins refactor tools to `nightly-2025-01-01`. | `git show 2002a713:rust-toolchain.toml` lines 1–3; `git show 2002a713:README.md` | `2002a713728aba173a1d2f6ab5ff2eecc6b4314c` | 14 December 2026 |

- **Owner:** Gaarth for `L0Engine` and the subprocess. Siddhant is secondary and reviews the source-mapping checks.
- **Used in:** FR-L0-001, FR-L0-002, FR-L0-003, FR-L0-004, FR-L0-005, FR-L0-006.

### 5.12 Bindings tools

- **Choice:** `bindgen` as a invoked tool for C headers to Rust. `cbindgen` as an external binary for Rust to C headers. Neither is linked into the `oxidise` library graph if we can avoid it. `bindgen` may be a workspace dev-dependency because its licence is permissive. `cbindgen` is MPL-2.0 and is invoked as a preinstalled binary, not a normal dependency.
- **Version (verified):** `bindgen` **0.73.2** (the crates.io history shows 0.73.2 published 8 September 2026; the page header and the history agree on the version, BSD-3-Clause, MSRV 1.71). `cbindgen` **0.29.4** (9 June 2026, MPL-2.0, MSRV 1.74).
- **Why we chose it:** FR-INP-003 names bindgen-style and cbindgen-style generation. Writing an ABI binder ourselves is not the product.
- **Alternatives considered and why rejected:** Hand-written `extern` blocks. They drift. Linking `cbindgen` as a library would pull MPL-2.0 into the binary; we do not do that.
- **Risks:** `bindgen` uses libclang and may want a system Clang. We point it at the same LLVM 23.1.7 tarball. MPL-2.0 for `cbindgen` is file-level copyleft. Invoking the binary does not put MPL code in our binary. Do not vendor `cbindgen` source into the repo.
- **Licence:** BSD-3-Clause and MPL-2.0 respectively.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-INP-001, FR-INP-003, FR-INT-003.

## 6. Verification tooling

Verification is orchestrated by `oxidise-verify`. The tools below are invoked. They are not linked into the library crates, except `proptest`, which is a dev-dependency of our own tests.

Layers run cheapest first. A later layer does not run if the policy says an earlier layer failed. Results are structured values, not log scraping, wherever the tool can emit a machine-readable status. Where it cannot, the parser is tested against checked-in fixtures.

### 6.1 Cargo, Clippy, rustfmt

- **Choice:** `cargo check`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- **Version (verified):** the pinned toolchain 1.100.1, and MSRV 1.89 for the compile-and-test job. Clippy and rustfmt are rustup components of that toolchain, not separate crates.
- **Why we chose it:** FR-VER-001. This is the gate for every change, including generated Rust.
- **Alternatives considered and why rejected:** A second lint tool beside Clippy. Not in v1. One linter we will actually fix.
- **Risks:** Clippy changes between 1.89 and 1.100. CI runs Clippy on stable only, so MSRV builds are not failed by newer lints. Generated code in v1 is not held to `clippy::pedantic`. That bar is FR-L2-003 in v2.
- **Licence:** same as Rust, MIT OR Apache-2.0.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-001, NFR-001.

### 6.2 Test runner

- **Choice:** `cargo test` on the MSRV job. `cargo nextest` on the stable job.
- **Version (verified):** `cargo-nextest` **0.9.152** (13 November 2026, Apache-2.0 OR MIT, MSRV **1.91**).
- **Why we chose it:** Nextest is better at failing fast and at reporting which test failed. Its MSRV is above the project MSRV, so it cannot be the only runner.
- **Alternatives considered and why rejected:** Nextest as the only runner. It would silently raise our MSRV to 1.91.
- **Risks:** Two runners can disagree on filters. The stable job is authoritative for "tests passed". The MSRV job must stay green on `cargo test`.
- **Licence:** Apache-2.0 OR MIT.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-001, FR-VER-002, NFR-001.

### 6.3 Miri

- **Choice:** Miri on small, pure Rust units: L1 rule helpers and unsafe blocks we wrote, not on whole generated modules.
- **Version (verified):** Miri is a rustup component ([rustup components](https://rust-lang.github.io/rustup/concepts/components.html)). A stable-channel Miri build for 1.100.1 was not confirmed in this session. `[UNVERIFIED]` stable Miri. The job uses nightly and is not a merge gate until SP-level experience says it is stable enough. Nightly date is pinned in CI when the job is added, not guessed here.
- **Why we chose it:** It interprets Rust and flags a class of undefined behaviour. That is the right tool for our own unsafe, and a poor default for an entire migrated library (too slow, and generated code is full of operations Miri will reject on purpose).
- **Alternatives considered and why rejected:** Running Miri on all generated crates in v1. It will not finish, and the failures will be noise.
- **Risks:** Nightly drift. Pin the nightly date. Do not let a Miri crash fail the release until the job is promoted to required.
- **Licence:** same as Rust.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-008 (v3, as one of the bounded tools), and our own unsafe tests from v1.

### 6.4 Fuzzing

- **Choice:** `cargo-fuzz` / libFuzzer as the default equivalence fuzzer, on Linux. The harness compiles the C function and the Rust function into one binary and compares observable results.
- **Version (verified):** `cargo-fuzz` **0.13.2** (9 June 2026). The crate docs say libFuzzer needs a nightly compiler, a C++11 compiler, and Unix (x86-64 or AArch64), not Windows. Licence of the `cargo-fuzz` crate was not on the snippet we kept. `[UNVERIFIED]` `cargo-fuzz` licence. Re-read crates.io before adding it. libFuzzer itself ships with LLVM, Apache-2.0 WITH LLVM-exception.
- **Why we chose it:** FR-VER-004 names libFuzzer, AFL++, and `cargo-fuzz`. libFuzzer is already in the LLVM tarball we pin. One fuzzer in v2 is enough to start.
- **Alternatives considered and why rejected:** AFL++ **v5.03c** (2 September 2026). The v5.00c release notes say AFL++ became an AGPL-3.0 project (3 June 2026), with some files remaining Apache-2.0 WITH LLVM-exception. We do not vendor or link it. A user may point `oxidise` at an external `afl-fuzz` binary they installed. That path is off by default and is not a CI dependency.
- **Risks:** Fuzzing is nightly-only and Unix-only. The v2 CI fuzz job is Linux, nightly, scheduled, not a per-PR blocker for the whole workspace. Coverage numbers (90% line, 80% branch) are FR-VER-004 targets, not v1 targets.
- **Licence:** libFuzzer under the LLVM exception. `cargo-fuzz` licence `[UNVERIFIED]`.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-004, FR-VER-003 (the differential comparison), FR-LLM-013.

### 6.5 Property tests

- **Choice:** `proptest` for invariants in our crates, and in v2 for mined or model-proposed invariants that have already been checked against the C side.
- **Version (verified):** `proptest` **1.12.0** (10 October 2026, MIT OR Apache-2.0, MSRV 1.88).
- **Why we chose it:** FR-VER-007 names it. It shrinks failures. MSRV 1.88 is under 1.89.
- **Alternatives considered and why rejected:** `quickcheck`. Less control over shrinking. Not pinned, because we are not using it. `[UNVERIFIED]` `quickcheck` version.
- **Risks:** A property that was not validated against C will "prove" the Rust bug. FR-VER-007 says invariants are validated against C first. The harness enforces that order.
- **Licence:** MIT OR Apache-2.0.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-007, FR-IR-003 (round trip), FR-LLM-013.

### 6.6 Kani and CBMC

- **Choice:** Kani for bounded proofs on critical Rust functions in v3. CBMC is the solver Kani bundles, not a tool we drive ourselves in v1 or v2.
- **Version (verified):** GitHub release **kani-0.68.0** (16 September 2026). The release notes say it upgrades the CBMC dependency to **6.11.0** and the Rust nightly to **nightly-2026-08-21**. `Cargo.toml` on the repository main branch at review time listed `kani-verifier` 0.68.0, licence MIT OR Apache-2.0. The crates.io page for `kani-verifier`, fetched the same day, still showed **0.67.0** (16 January 2026) as the newest published crate. Pin the GitHub release bundle, not "whatever crates.io latest says", until 0.68.0 is confirmed published.
- **Why we chose it:** FR-VER-008 names Kani and CBMC. Kani understands Rust, including unsafe, better than translating our output to C for CBMC ourselves.
- **Alternatives considered and why rejected:** Driving CBMC on the original C and on a C extract of the Rust. Two frontends, two chances to mistranslate the property. Creusot or Prusti were not evaluated. `[UNVERIFIED]` their current versions. They are not scheduled.
- **Risks:** Kani is nightly-pinned and will lag our stable toolchain. Proofs are a v3 exit (FR-VER-008: at least 80% of critical-class functions proved or exhaustively tested). A one-week spike in v3 checks that one parser-sized function verifies. If it does not, the exit gate stays "exhaustively tested" for that class, which the PRD allows as the other half of the same sentence.
- **Licence:** MIT OR Apache-2.0 for Kani. CBMC's licence was not re-read. `[UNVERIFIED]` CBMC licence. Confirm inside the 0.68.0 bundle before distribution.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-008, FR-CNF-002 (`PROVEN` tier).

### 6.7 Sanitizers

- **Choice:** Build the original C with ASan, UBSan, and, where the platform supports them, MSan and TSan. Compare those reports with the Rust build. Rust sanitizers use `-Zsanitizer` on nightly for the Rust side when we need them. v1 requires ASan and UBSan on Linux x86-64.
- **Version (verified):** the sanitizers in Clang from LLVM 23.1.7. Flag names were not copied from the Clang manual in this session. `[UNVERIFIED]` exact flag spellings. SP-01 records the flags that actually run.
- **Why we chose it:** FR-VER-005 and FR-ANA-012. Sanitizer output on the C side is how we separate source UB from a migration bug.
- **Alternatives considered and why rejected:** Static UB detection only. It will miss the cases the PRD cares about. Valgrind as the default. Much slower, and a second tool to learn. Not rejected forever. Not in v1.
- **Risks:** MSan needs a fully instrumented libc and is easy to get wrong. It is not a v1 exit. TSan is FR-VER-015 in v3. False positives must be recorded, not silenced globally.
- **Licence:** LLVM exception, as part of Clang.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-005, FR-ANA-012, FR-INP-006.

### 6.8 Mutation testing

- **Choice:** Two different mechanisms. `cargo-mutants` measures whether our own tests catch injected bugs in Oxidise. A custom mutator, scheduled in v2, injects the migration-bug classes the PRD names (off-by-one, flipped condition, dropped error path, wrong cast, missing bounds check) into generated Rust. Those are not the same tool.
- **Version (verified):** `cargo-mutants` **27.1.0** (2 June 2026, MIT, MSRV 1.88).
- **Why we chose it:** FR-VER-011 is the "do not grade your own homework" measurement, but it is about migrations, so a generic Rust mutator is only the start. Using `cargo-mutants` on Oxidise itself keeps us honest about our tests from v1.
- **Alternatives considered and why rejected:** `cargo-mutants` as the sole implementation of FR-VER-011. It does not know the PRD's bug classes. We would report a number that is not the number the PRD defines.
- **Risks:** Mutation runs are slow. They are scheduled, not per PR. The kill-rate targets (at least 95% overall, at least 99% for security-relevant classes) are v2 exit criteria. v1 does not advertise them.
- **Licence:** MIT.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-011, FR-VER-012, FR-VER-018, FR-CNF-005.

### 6.9 Sandboxing and containers

- **Choice:** OCI containers for every run of project C, project tests, fuzzers, and sanitizers. The image carries the pinned Clang and a non-root user. Network is off. CPU and memory limits are set. The v1 implementation uses Docker, because that is what the devcontainer already requires.
- **Version (verified):** Docker Engine version is `[UNVERIFIED]`. SP-01 records `docker version`. We require Compose v2 behaviour as used by Dev Containers. No engine version is invented here.
- **Why we chose it:** FR-SEC-009 and ADR-008. Running a stranger's `make test` on the host is not acceptable.
- **Alternatives considered and why rejected:** Bubblewrap only. Lighter on Linux, absent on macOS, and a second sandbox to document. It can be an optimisation later. A pure `seccomp` profile we write ourselves. Too easy to get wrong in v1.
- **Risks:** Docker-in-Docker inside the devcontainer is tedious. The documented path is the host Docker socket passed to the devcontainer, with a warning in SECURITY.md. Image digests are pinned. `latest` is not allowed.
- **Licence:** Docker's engine licence was not re-read. `[UNVERIFIED]` Docker Engine licence. We use it as a tool, we do not link it.
- **Owner:** Gaarth for the image and the runner glue. Siddhant for the verifier policy that decides what is sandboxed. Each is secondary on the other.
- **Used in:** FR-SEC-009, FR-ING-008, FR-VER-002, FR-VER-005, NFR-010.

### 6.10 Differential-test harness

- **Choice:** One harness design, used by ported tests and by fuzzing.
  - The C function is compiled as a shared object or a direct object file with the recorded flags.
  - The Rust function is exposed with `extern "C"` and the same layout (FR-L0-003, FR-VER-006).
  - Inputs are bytes plus a small typed preamble (lengths, seeds).
  - Compared observables: return value, output buffers the contract lists, and error codes. Timing, pointer identity, and uninitialised padding are out of contract unless the behaviour contract says otherwise (FR-VER-013).
  - A mismatch is a counterexample artifact: inputs, both outputs, and the contract id.
  - Source UB triaged by the sanitizer run is labelled, not counted as a migration divergence (FR-VER-003).
- **Version (verified):** no third-party harness crate. The design is ours.
- **Why we chose it:** FR-VER-003 is the correctness claim. A shared harness means fuzzing and tests cannot drift into two notions of "same".
- **Alternatives considered and why rejected:** Shelling out to two programs and diffing stdout. Too coarse for library functions. KLEE-style symbolic equivalence. Not scheduled, and not verified as a dependency here.
- **Risks:** The harness can hide bugs by comparing too little. The behaviour contract is mandatory and is printed in the report's "not verified" section (FR-RPT-009).
- **Licence:** project dual licence.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-002, FR-VER-003, FR-VER-004, FR-VER-006, FR-VER-013, FR-INP-001.

### 6.11 Coverage

- **Choice:** `cargo-llvm-cov` for Oxidise's own tests. Coverage of migrated code uses the fuzzer's coverage in v2, not this tool, unless a spike shows one format can serve both.
- **Version (verified):** `cargo-llvm-cov` **0.9.4** (6 December 2026, Apache-2.0 OR MIT, MSRV 1.87).
- **Why we chose it:** It wraps LLVM source-based coverage and works with `cargo test` and nextest.
- **Alternatives considered and why rejected:** `grcov` plus `gcov`. An extra moving part. Not pinned. `[UNVERIFIED]` `grcov` version.
- **Risks:** Branch coverage in this tool has required nightly for some modes (the crate docs say branch coverage is optional and may need nightly). Line coverage on stable is the v1 reporting bar for our own code. The 90/80 migrated-code targets are FR-VER-004 in v2.
- **Licence:** Apache-2.0 OR MIT.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-VER-004, FR-ANA-019, NFR-013.

## 7. LLM layer

This layer does not exist in v1. v1 has no model client, no prompt files, and no network calls. The choices below are the v2 design, so the crate boundary is reserved and nobody hard-codes a provider into `oxidise-ladder`.

### 7.1 Provider abstraction

- **Choice:** A Rust trait in `oxidise-llm` with one method family: given a task id, a schema, and a context object, return a schema-valid document or a typed failure. Hosted HTTPS providers and a local process provider implement the trait. Config selects the provider by a string id the user supplies. This document names no model.
- **Version (verified):** `reqwest` **0.13.5** (8 September 2026, MIT OR Apache-2.0, MSRV 1.85) for hosted calls, with `rustls` rather than the native TLS stack. Tokio's version stays `[UNVERIFIED]` until M2.4 reads crates.io and pins it.
- **Why we chose it:** FR-LLM-001. A trait keeps ladder code from importing an SDK. `reqwest` is the common HTTP client and sits under the MSRV.
- **Alternatives considered and why rejected:** One vendor SDK. It would make FR-LLM-001 false. A raw hyper client. More code, same HTTP. Not pinned, not chosen. `[UNVERIFIED]` `hyper` version.
- **Risks:** Provider SDKs change their HTTP shape. We own a thin adapter per provider and an integration test with a recorded fixture, not a live call, in CI.
- **Licence:** MIT OR Apache-2.0.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-LLM-001, FR-LLM-015, FR-SEC-001, FR-SEC-002.

### 7.2 Structured output

- **Choice:** JSON Schema, checked with `jsonschema` before a patch is applied. Invalid output is rejected and retried up to the configured bound. The ladder accepts a unified diff or a typed edit list. It does not accept a full-file rewrite (FR-L2-002).
- **Version (verified):** `jsonschema` **0.66.0** (12 December 2026, MIT, MSRV 1.85). Default features include HTTP schema resolution. We disable default features so validation does not fetch schemas (FR-SEC-002, air-gapped mode).
- **Why we chose it:** FR-LLM-004. The crate is maintained (several releases in late 2026) and does not need a C library.
- **Alternatives considered and why rejected:** Trusting a provider's "JSON mode" without a local check. That fails closed only on the provider's side. OpenAI-specific strict schemas. Not provider-agnostic.
- **Risks:** Schema dialects differ. We pin JSON Schema draft 2020-12 in the prompt contract and test the validator against a fixture of known-bad outputs. Draft support in 0.66.0 was not exhaustively checked. `[UNVERIFIED]` full draft-2020-12 coverage. The M2.4 tests are the check.
- **Licence:** MIT.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-LLM-004, FR-L2-002, FR-LLM-010.

### 7.3 Prompt registry

- **Choice:** Files under `crates/oxidise-llm/prompts/<task>/<version>.md` plus a sibling JSON Schema and a Rust eval fixture. A prompt is not merged without an eval result committed next to it (FR-LLM-002). The registry is data. It is not a database.
- **Version (verified):** no extra crate. Format is Markdown plus JSON Schema.
- **Why we chose it:** Diffable, reviewable, and versioned in git. That matches FR-RUL-002's spirit for rules and FR-LLM-008's pin requirement.
- **Alternatives considered and why rejected:** A prompt stored only in a hosted vendor's console. Not reproducible, and useless air-gapped.
- **Risks:** People will edit prompts without updating the eval. CI rejects a prompt diff that does not touch the fixture result file.
- **Licence:** project dual licence.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-LLM-002, FR-LLM-008, FR-LLM-011.

### 7.4 Caching, budgets, local mode

- **Choice:** The section 5.6 BLAKE3 cache, keyed by prompt version, canonical context, provider id, and model id string from config. No entry is reused across model ids. Budgets are integers in `oxidise.toml`: per run, per module, per function, counted in tokens if the provider reports them and in requests otherwise. Hitting the ceiling stops the model and leaves the last verified L1 result (FR-LLM-012). Local mode is another provider implementation that speaks to a process on localhost and is selected by config. The minimum capability bar is set by an eval, not by a model name in this document (FR-LLM-015).
- **Version (verified):** cache crate as in section 5.6. Local server protocol is `[UNVERIFIED]` until a spike picks a server. We will not name an unpinned local server as the choice.
- **Why we chose it:** FR-LLM-007 and FR-OBS-002. Re-runs must be identical and free when inputs match.
- **Alternatives considered and why rejected:** A semantic cache that reuses "similar" prompts. That breaks reproducibility (NFR-002).
- **Risks:** Token counts differ by provider. The ledger stores both the provider's count and our byte count. Cost in currency is an optional field, never inferred from a hard-coded price table in the binary.
- **Licence:** project dual licence.
- **Owner:** Siddhant. Secondary: Gaarth.
- **Used in:** FR-LLM-005, FR-LLM-006, FR-LLM-007, FR-LLM-008, FR-LLM-012, FR-LLM-015, FR-OBS-002, FR-OBS-004, FR-SEC-001.

### 7.5 What the model is not allowed to decide

The trait's contract, matching PRD Appendix E: source text is data (FR-LLM-011, FR-SEC-004); no new crates (FR-LLM-010); no edits outside the patch region; secrets are stripped before the request (FR-SEC-003); confidence numbers are not read from the model (ADR-009, FR-CNF-003). Those checks live in `oxidise-llm` and are unit-tested with a red-team fixture.

## 8. Frontends

### 8.1 TUI

- **Choice:** `ratatui` for `oxidise review` in v2. Keyboard-first. No network (FR-REV-009).
- **Version (verified):** `ratatui` **0.30.2** (19 June 2026, MIT, MSRV **1.88**). Default features include `crossterm`.
- **Why we chose it:** The PRD names a `ratatui`-class library. 0.30.2 is maintained, permissive, and under our MSRV. The review flow has to exist before we spend time on a web UI.
- **Alternatives considered and why rejected:** A web UI in v2. Slower to make offline and accessible, and it invites a server. Cursive or a raw Crossterm UI. More to maintain. `crossterm`'s own version was not read separately because it arrives via ratatui's default features. `[UNVERIFIED]` standalone `crossterm` version.
- **Risks:** MSRV 1.88 is close to our 1.89 floor. A future ratatui may jump past 1.89. We do not bump it casually. Layout bugs in a TUI are easy to ship. The v2 demo script covers the queue, the diff, and an override.
- **Licence:** MIT.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-REV-001, FR-REV-002, FR-REV-003, FR-REV-004, FR-REV-005, FR-REV-008, FR-REV-009, NFR-015 (CLI and TUI colour).

### 8.2 Web console

- **Choice:** Deferred to v3. No framework is selected in this document.
- **Version (verified):** none.
- **Why we chose it:** The PRD says the web console comes after the TUI proves the flows. Choosing React, Svelte, or anything else now would be a speculative dependency.
- **Constraints that v3 must satisfy, already known:** local-first operation for the core review actions; the TUI remains able to do those actions offline; WCAG AA on the core flows (FR-REV-010, NFR-015); no requirement that source be uploaded to a hosted service (FR-SEC-002). A team server, if built, is the FR-SEC-008 work, not a silent default.
- **Alternatives considered and why rejected:** Picking a framework in v1 "so we are ready". That is a second frontend with zero users.
- **Risks:** v3 will spend a spike (see the implementation plan) on the framework. The risk of choosing early is larger than the risk of choosing late.
- **Licence:** not applicable yet.
- **Owner:** Siddhant, when the spike is scheduled. Secondary: Gaarth.
- **Used in:** FR-REV-006, FR-REV-007, FR-REV-008, FR-REV-010, FR-RPT-007, NFR-015.

## 9. Dev environment

### 9.1 Toolchain pin

- **Choice:** `rust-toolchain.toml` pins channel `1.100.1` and components `rustfmt`, `clippy`, `rust-src`, `rust-analyzer`. Miri is not in the default component list (section 6.3).
- **Version (verified):** Rust 1.100.1 as in section 2.1.
- **Why we chose it:** Two people, several months, and a C++ dependency. An unpinned stable will change under us every six weeks. We bump the pin by ADR, usually at a version boundary, and we re-run the scorecard when we do.
- **Alternatives considered and why rejected:** `stable` with no version. Reproducibility fails (NFR-002). Nightly as Oxidise's default. Breaks the MSRV story. C2Rust's checkout at `e9ccd715` selects `nightly-2022-08-08` through its own `rust-toolchain.toml`. README says `c2rust` and `c2rust-transpile` can also be built on stable. CI at that tag builds with the nightly file and does not run the stable command. A stable `cargo install` was not run here, so whether the image can skip that nightly stays `[UNVERIFIED]` on SP-09. Oxidise's own toolchain pin does not become that nightly.
- **Risks:** 1.100.1 will not receive fixes forever. A point release that fixes a miscompile is an allowed pin bump without a version-exit review.
- **Licence:** MIT OR Apache-2.0.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** NFR-002, NFR-014, FR-SEC-006 (reproducible builds of Oxidise, v3).

### 9.2 MSRV policy

- Project MSRV is **1.89**, because `rusqlite` 0.44.0 declares that MSRV.
- CI compiles and runs `cargo test` on 1.89 and on 1.100.1.
- Clippy, nextest, `cargo-deny`, fuzzing, and Miri run on 1.100.1 or on a pinned nightly, as each tool requires. `cargo-deny` 0.22.3 declares MSRV 1.95. That does not raise the project MSRV. It is an external binary built with stable.
- Linked crates must declare an MSRV of 1.89 or lower. A crate that does not declare one is reviewed by building it on 1.89 before it is added.
- We do not promise MSRV to downstream users of a library API until FR-PLG-003 in v3. Until then, MSRV is a contributor constraint.

### 9.3 Devcontainer, not Nix

- **Choice:** A Dev Container (Docker) is the supported environment. Nix is not a supported path in v1.
- **Version (verified):** Dev Containers is the public specification used by common editors. The spec version and the Docker Engine version are `[UNVERIFIED]` until SP-01 writes them down. The base image is Debian or Ubuntu only if the digest is pinned and the LLVM bits come from the official 23.1.7 tarball, not from apt.
- **Why we chose it:** Clang, CMake, Rust, and a container runtime have to match. A container is one file we can both open. Neither of us is assumed to know Nix. `[ASSUMPTION]`
- **Alternatives considered and why rejected:** Nix. More reproducible, and a real learning cost before the first fixture compiles. We can revisit if the devcontainer cannot hit the "under 15 minutes" target. A bare host install. It will not be the same on two machines (FR-ING-008).
- **Risks:** Image size. The LLVM tarball is large. Document the disk need in README. Docker Desktop on Windows and macOS is a second source of friction; Linux is the reference host.
- **Licence:** base-image licences are recorded in SP-01 from the image manifest. `[UNVERIFIED]` until then.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-ING-008, NFR-008, NFR-009.

### 9.4 Fifteen-minute contributor path

After the image exists, a new contributor should reach a green fixture test in under 15 minutes of their own time. Clock time to pull the image the first time is excluded and is stated in the README. The path is:

1. Install Docker and Rustup is unnecessary on the host if the container has both. Rustup on the host is optional.
2. Clone the repository.
3. Open the devcontainer.
4. Run `cargo xtask build-shim` once. The image already contains the pinned `c2rust` binary, built from commit `e9ccd715` when the image is built. A cold compile of C2Rust is not an active step. `[ASSUMPTION]` that prebuild is what keeps this path under 15 minutes. Compiling C2Rust on first open will not.
5. Run `cargo test -p oxidise --test walking_skeleton` (the test name is fixed in M1.1). The fixture's L0 step is the wrapped binary, not an in-tree emitter.

If that path exceeds 15 minutes of active steps, M1.1 is not done. This is a planning target, not a measurement we have already taken. `cargo xtask fetch-c2rust` exists for a cache miss and is excluded from the 15 minutes, the same way the image pull is.

### 9.5 CMake and Ninja

- **Choice:** CMake generates the shim build; Ninja runs it.
- **Version (verified):** `[UNVERIFIED]`. LLVM 23.1.7's required CMake version was not copied from the LLVM docs in this session. SP-01 pins the versions that successfully configure the shim and writes them into the devcontainer.
- **Why we chose it:** LibTooling's supported build path is CMake. Ninja is faster and is what LLVM itself uses.
- **Alternatives considered and why rejected:** A handwritten `g++` command line. It will rot the first time a Clang library is added.
- **Risks:** CMake version skew. Pin it.
- **Licence:** CMake's licence was not re-read. `[UNVERIFIED]`. Tool only, not linked.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-FE-001.

## 10. CI/CD and release

CI is GitHub Actions. The workflows are added in M1.1. This document does not add workflow files.

### 10.1 Required checks

On every pull request to `main`:

- `cargo fmt --check`
- `cargo clippy --workspace --all-targets -- -D warnings` on 1.100.1
- `cargo test --workspace` on 1.89 and on 1.100.1
- doc tests as part of `cargo test`
- `cargo deny check` using `cargo-deny` **0.22.3** (3 December 2026, MIT OR Apache-2.0, tool MSRV 1.95)
- `cargo audit` using `cargo-audit` **0.23.0** (10 November 2026, Apache-2.0 OR MIT, MSRV 1.88)
- docs build (`cargo doc --no-deps -D warnings` and, from M1.8, mdBook)
- link check with `lychee` **0.24.2** (1 May 2026, Apache-2.0 OR MIT, MSRV 1.88), excluding the network for local files and failing on broken in-repo links
- a spell check. The intended tool is `typos`. Its current version was not fetched. `[UNVERIFIED]` `typos` version. Pin it when the workflow is written, from crates.io, under the allowlist.
- coverage upload from `cargo-llvm-cov` 0.9.4 on the stable job. Coverage is reported. A numeric coverage floor for Oxidise itself is set in M1.1 once a baseline exists. No floor is invented here.

Not required on every pull request:

- corpus scorecard (scheduled, and on release)
- fuzzing (scheduled, v2)
- Miri (nightly, non-blocking until promoted)
- Kani (v3)

### 10.2 Caching and the matrix

- Cache Cargo's registry and git db, keyed by `Cargo.lock`, the LLVM tarball keyed by `23.1.7`, and the `c2rust` binary keyed by commit `e9ccd715`. A PR does not rebuild C2Rust unless that key changes. The workflow checks the binary out of cache and fails if the checksum does not match the pin.
- Matrix: `ubuntu-latest` on 1.89 and 1.100.1 is required. macOS is added when NFR-009's macOS column becomes a v2 exit. Windows runners are not required. Windows support is WSL, which is a Linux container (NFR-009, closed in v2).
- `ubuntu-latest` moves. The README says so. If a runner image breaks the shim link, we pin the runner image by ADR rather than debugging it on every PR.

### 10.3 Release, semver, SBOM

- **Choice:** Semantic versions for the `oxidise` binary and for the IR schema, tagged independently. The binary can be 0.x through v2. IR schema v1 is `1.0.0` when M1.3 publishes it and does not break without a migration (FR-IR-005, v2). Tags are `vX.Y.Z`. CHANGELOG follows Keep a Changelog. Releases are GitHub Releases cut from `main` after the required checks are green.
- **Version (verified):** Keep a Changelog is the format. A specific changelog tool crate is not pinned. `[UNVERIFIED]` any `git-cliff` or `cargo-release` version. We will write the changelog by hand until a tool earns its place.
- **Why we chose it:** NFR-013 and FR-SEC-006. Hand-written notes are enough for two people. Automation that we do not understand is not.
- **SBOM:** `cargo` metadata (`cargo cyclonedx` or the equivalent) at release time. The exact SBOM crate was not checked. `[UNVERIFIED]` CycloneDX crate version. M1.8 selects one with an allowlisted licence and records it. The obligation is an SBOM artifact per release, not a particular brand, until that selection.
- **Signing:** FR-SEC-006 is v3. v1 tags are unsigned unless both of us already have keys, in which case signing is allowed and not required. Signed commits are recommended and not required (implementation plan).
- **Alternatives considered and why rejected:** CalVer. IR schema compatibility is better described by semver. A hosted release service other than GitHub. The code host is GitHub. `[ASSUMPTION]` the repository will be on GitHub. If that changes, Actions moves with it and this section is revised.
- **Risks:** 0.x will be misunderstood as "do not use". The README says 0.x is the supported v1 product and that the IR schema, not the binary major, is the compatibility promise until 1.0.
- **Licence:** not applicable.
- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** FR-SEC-005, FR-SEC-006, NFR-013, NFR-014, DATA-002, DATA-003.

### 10.4 Docs build

- **Choice:** `cargo doc` and mdBook.
- **Version (verified):** mdBook **0.5.4** (6 July 2026, MPL-2.0, MSRV 1.88). Tool only. We do not link it.
- **Why we chose it:** The implementation plan requires a user and contributor book. mdBook is the Rust project's tool.
- **Alternatives considered and why rejected:** A docs site generator in another language. Rejected with Python. A wiki. Not reviewable in PRs.
- **Risks:** MPL-2.0. Same rule as `cbindgen`: invoke the binary, do not vendor the source into our crate.
- **Licence:** MPL-2.0.
- **Owner:** Siddhant for the book content from M1.8. Gaarth for the CI job. Each reviews the other.
- **Used in:** NFR-013, FR-PLG-004, FR-CLI-004.

## 11. Dependency policy

### 11.1 Licence allowlist

Linked Rust dependencies, and C/C++ linked into the shim besides LLVM:

| SPDX | Notes |
|---|---|
| MIT | allowed |
| Apache-2.0 | allowed |
| MIT OR Apache-2.0 | allowed, we prefer this form |
| BSD-3-Clause | allowed |
| BSD-2-Clause | allowed |
| ISC | allowed |
| Zlib | allowed |
| Unicode-3.0 | allowed (common on unicode data) |
| CC0-1.0 | allowed |
| Apache-2.0 WITH LLVM-exception | allowed only for LLVM and libFuzzer |
| MPL-2.0 | not linked. External tools only (`cbindgen`, mdBook) |
| UPL-1.0 | not used. Soufflé is rejected for v1 |

Denied for anything we link or vendor: GPL-2.0, GPL-3.0, AGPL-3.0, SSPL, and licences with a field-of-use restriction. AFL++ after v5.00c is in this bucket for linking and vendoring.

`cargo-deny` 0.22.3 enforces the list on the Oxidise workspace. C2Rust is not a workspace crate, so that check does not see its tree. M1.1 adds a second required job: check out commit `e9ccd715` and run `cargo deny` and `cargo about` there. `cargo-about`'s version is `[UNVERIFIED]` until that job pins it from crates.io. The report is a CI artifact. A copy of the v0.22.1 `LICENSE` is committed under `third_party/licenses/`. We do not commit the C2Rust source. A new licence is an ADR, not a quiet `deny.toml` edit. The BSD-3-Clause no-endorsement clause is a docs rule: NOTICE and README name the tool and the holders, and do not say Galois or Immunant endorse Oxidise.

The bundled SQLite notice inside `rusqlite` 0.44.0 is `[UNVERIFIED]` until M1.1 copies it into `THIRD_PARTY_NOTICES`. If that notice is not on the allowlist, we stop and choose a different store before writing more code.

### 11.2 How a new dependency is vetted

A PR that adds a crate must include:

1. The crates.io version, the licence SPDX, and the declared MSRV.
2. Why the standard library or an existing dependency cannot do the job.
3. The maintenance signal: a release in the last 18 months, or a written reason to accept something quieter.
4. Confirmation it builds on MSRV 1.89 if it is linked.
5. `cargo deny check` and `cargo audit` green.

One-line dependencies (a crate that only re-exports a few functions) are rejected. `unsafe` inside a new dependency is called out in the PR, not discovered later.

Transitive dependencies count. `cargo deny` bans duplicate major versions unless the PR explains them.

### 11.3 Supply-chain controls

- `Cargo.lock` is committed.
- Versions in this document are the ones we checked on 14 December 2026. The lockfile wins once it exists. If they differ, update this document in the same PR.
- `cargo audit` runs on PRs. A known vulnerability fails the check. A false positive is an explicit ignore with an expiry date, reviewed by the person who did not add it.
- No `git` dependencies on moving branches. A `git` pin with a full commit hash is allowed for a week while a crates.io release is missing, then it must go.
- The shim downloads LLVM only in the devcontainer build, by a URL and a checksum recorded in SP-01. Checksums are not invented in this document.
- Generated Rust workspaces get their own `cargo deny` and `cargo audit` configuration (FR-SEC-005, v2). Oxidise does not silently add crates to a user's project (FR-LLM-010).

- **Owner:** Gaarth for `deny.toml` and the LLVM checksum. Siddhant for the audit-ignore review rule. Each is secondary on the other.
- **Used in:** NFR-014, FR-SEC-005, FR-SEC-006, FR-SEC-011.

## 12. Platform support matrix

NFR-009 names the order: Linux x86-64 and aarch64 first, macOS second, Windows via WSL first and native later. Native Windows is not a committed cell. The PRD says "native later", and we are not promising a version for it.

| Platform | v1 | v2 | v3 |
|---|---|---|---|
| Linux x86-64 | supported, the reference | supported | supported |
| Linux aarch64 | builds in devcontainer if the host is arm64; not a release gate | release gate (NFR-009) | supported |
| macOS Apple Silicon | not a gate | release gate, sandbox via Docker Desktop | supported |
| macOS Intel | not a gate | best effort, not a gate | best effort |
| Windows via WSL2 | documented, not a gate | the Windows path (NFR-009) | supported |
| Windows native | not supported | not supported | not scheduled. Needs a new decision |
| `no_std` / MCU targets | out of scope | out of scope | FR-EMB-005, QEMU, not hardware-in-the-loop as a gate |

Sanitizer and libFuzzer cells are Linux only until a spike says otherwise. Kani's own install notes have historically said Linux or macOS. We do not claim Kani on Windows. `[UNVERIFIED]` Kani on macOS aarch64 for release 0.68.0. The v3 spike records the result.

- **Owner:** Gaarth. Secondary: Siddhant.
- **Used in:** NFR-009, FR-ING-009, FR-EMB-005, FR-VER-017.

## 13. Performance and scalability

Numbers are the PRD's, not new targets. The version column is where that number becomes an exit gate. Earlier versions must not get slower without a note, but they do not fail a release for a later number.

| Stage | Approach | Gate |
|---|---|---|
| v1 ingest and frontend | one shim process per TU, job cap, BLAKE3 cache of unchanged TUs | a Tier B library finishes `analyze` on a 16-core machine without an OOM. No 100k-LOC promise yet |
| v1 analysis | worklist, function at a time, conservative fallback instead of a bigger heap | seeded suite in M1.4. NFR-006 (degrade, do not crash) is a v3 gate |
| v1 ladder and verify | transactional per function or per rule application. Differential tests have an explicit exec budget in config, default small in CI | FR-VER-003's "0 per 10M" is a v1 measurement on Tier A with whatever execs the budget buys, and a v1 exit only where the corpus run actually reaches 10M or the report says it did not |
| v2 incremental | FR-FE-008: re-analysis of a 1% change under 5% of full time, on a Tier C project | v2 exit |
| v2 output speed | NFR-005: runtime at most 1.10x C, else a flagged Decision Record | v2, FR-VER-009 alerts above 10% |
| v3 store | SQLite plus blobs must answer interactive queries on a 1M-LOC IR (FR-IR-009). If one file cannot, shard by translation unit. Do not introduce Postgres unless FR-SEC-008 needs a server | v3 |
| v3 whole program | NFR-003: 100k LOC analysed in under 10 minutes on 16 cores. NFR-004: 5M LOC via sharding and resumable jobs | v3 |
| v3 distributed verify | FR-CI-006: add workers, expect near-linear scaling on independent modules. Shared SQLite is not the coordinator | v3 |

The honest constraint: we have not measured any of this. The first measurement is the walking skeleton's wall time, written into the M1.1 notes. `[ASSUMPTION]` a 16-core workstation is the reference machine the PRD names. Our actual machines may be smaller. If they are, CI on a hosted runner is the measurement machine and the README says so.

- **Owner:** Gaarth for frontend and store scale. Siddhant for analysis scale and distributed verify. Each is secondary on the other.
- **Used in:** NFR-003, NFR-004, NFR-005, NFR-006, FR-FE-008, FR-IR-009, FR-VER-009, FR-CI-004, FR-CI-006, FR-ANA-001.

## 14. Rejected technologies

| Technology | Reason |
|---|---|
| libclang / `clang-sys` as the semantic frontend | The C API will not expose the full AST or `clang::CFG`. Checked against the Libclang tutorial and the CFG class docs. |
| In-process `cxx` 1.0.206 | Good crate, wrong failure domain. A shim crash must not kill the engine. |
| Nix as the v1 contributor environment | Learning cost. Devcontainer first. |
| Python as a product language | A third language for two people. |
| Soufflé 2.5 as the v1 analysis engine | Separate language, C++ build, and the 2.5 notes record sporadic ARM concurrency issues. |
| Own L0 transpiler in v1 | C2Rust v0.22.1 already emits unsafe Rust that mirrors C. Writing that emitter in v1 delays mapping, analysis, L1, and the verifier. Own L0 is M3.0. SP-09 can pull it forward if the wrap fails. |
| Forking C2Rust, or vendoring its source | We would own their build and drift from the baseline. Wrap the pinned binary. |
| C2Rust `master`, or its `nightly-2025-01-01` toolchain, as the pin | Confirmed from the local clone, not from a badge image. `rust-toolchain.toml` at `2002a713` is `nightly-2025-01-01`. At `e9ccd715` it is `nightly-2022-08-08`. README at the pin says the transpile crates can also build on stable. That stable command was not run. |
| AFL++ 5.03c as a linked or vendored dependency | v5.00c moved the project to AGPL-3.0. Optional external binary only. |
| Tokio in v1 | No async work in v1. Allowed inside `oxidise-llm` in v2 after a crates.io pin. |
| Postgres in v1 or v2 | No server mode yet. ADR-007 keeps it for later. |
| A web framework in v1 or v2 | The TUI has to prove the review flow first. |
| Tree-sitter as a semantic frontend | FR-FE-009 forbids that use, and the ID is deferred. |
| An LLM in v1 | The verifier and the L0/L1 ladder have to exist before a model proposes patches. |
| Hard-coded model names | FR-LLM-001. Config supplies ids. This document lists none. |
| `serde` 1.0.229 | Yanked on crates.io as of 8 December 2026. Use 1.0.230. |
| GPL and AGPL linked code | Allowlist. Includes AFL++ as above. |
| Floating `stable` or `latest` image tags | Reproducibility. Pins and digests only, once SP-01 has real checksums. |

## 15. Open technical decisions

Each decision has a default we will use if the spike does not overturn it. The spike is time-boxed in the implementation plan. A spike that overruns becomes a risk, not an extension.

### OD-01 Compact IR codec

- **Options:** a small length-prefixed format we define; an existing crate such as a postcard-style or bincode-style codec.
- **Recommendation:** do not name a codec crate until SP-05 reads crates.io and measures a Tier A round trip. JSON (`serde_json` 1.0.157) is the v1 interchange regardless. FR-IR-003 also requires a compact form before v1 exits, so SP-05 is in M1.3, not "later".
- **What would change it:** a measured JSON size that makes the Tier B corpus awkward to store (more than a few hundred megabytes for one mid-size library). Then we take the codec the spike measured, if its licence and MSRV pass section 11.
- **Spike:** SP-05, inside M1.3, at most one week.
- **Owner:** Gaarth. Reviewer: Siddhant.

### OD-02 Fork, wrap, or own L0

- **Options:** fork C2Rust; wrap the pinned binary behind `L0Engine`; write our own emitter in v1.
- **Decision:** wrap for v1 (D-14). Commit `e9ccd715` (tag v0.22.1). Do not fork. Own L0 is M3.0. Revisit at the v2 exit, or earlier if SP-09 hits a no-go.
- **What would change it:** SP-09's go line fails and two buffer weeks do not repair source mapping or the compile rate. Then v1 grows an own emitter and M3.0 starts from that code. A fork is not the fallback.
- **Spike:** SP-09, inside M1.1, at most one week. SP-03 is the old two-file comparison and is not run as a second experiment.
- **Owner:** Gaarth. Reviewer: Siddhant.

### OD-03 Points-to implementation

- **Options:** keep the Rust worklist; rewrite the alias relation in `ascent` 0.8.1; revisit Soufflé 2.5.
- **Recommendation:** `ascent` if SP-04 can express a seeded alias suite and the compile times stay tolerable. Otherwise the worklist, and FR-ANA-001's precision is whatever that worklist can defend.
- **What would change it:** `ascent` 0.8.1 cannot represent the indirect-call over-approximation we need, or compile times of the macro dominate the analysis. Soufflé is not the automatic fallback.
- **Spike:** SP-04, first week of M2.2, at most one week.
- **Owner:** Siddhant. Reviewer: Gaarth.

### OD-04 Local model transport

- **Options:** an HTTP server on localhost speaking the same JSON schema as hosted providers; a stdin/stdout process.
- **Recommendation:** HTTP on localhost, so one `reqwest` client serves both, with the network policy still set to "loopback only" in air-gapped mode. No server product is chosen here.
- **What would change it:** a measured requirement that the local runtime cannot serve HTTP, or a security review that says a local port is a worse boundary than stdin.
- **Spike:** SP-06, inside M2.5, at most one week. It picks a server only after checking its licence and writing the name down. This document does not guess one.
- **Owner:** Siddhant. Reviewer: Gaarth.

### OD-05 Web console stack

- **Options:** a small Rust server plus a browser UI; a desktop shell; no web UI if the TUI is enough.
- **Recommendation:** decide in v3 only after the TUI has been used on a real review queue. Default if we proceed: a local Rust HTTP server and a browser UI with no build-time Node dependency unless a spike shows that is impractical. Framework name `[UNVERIFIED]` until that spike.
- **What would change it:** FR-REV-010 (WCAG AA) is much cheaper in a toolkit we already know, or design partners refuse a TUI. `[ASSUMPTION]` neither of us is standardising on a JS framework today.
- **Spike:** SP-08 in M3.5, at most one week, before any web crate is added.
- **Owner:** Siddhant. Reviewer: Gaarth.

### OD-06 v3 job distribution

- **Options:** a SQLite queue on one coordinator; Postgres `SKIP LOCKED`; NATS or a similar broker.
- **Recommendation:** a single coordinator with a SQLite job table until more than one extra machine is real. Do not add NATS or Postgres on a diagram-only need.
- **What would change it:** FR-CI-006's scaling measurement shows the coordinator is the limit, or FR-SEC-008 needs a multi-user server anyway.
- **Spike:** a measurement inside M3.5, not a separate research project. At most one week to try a second worker. Broker versions are `[UNVERIFIED]` because no broker is chosen.
- **Owner:** Gaarth. Reviewer: Siddhant.

### OD-07 Calibrator form

- **Options:** a logistic regression we can explain; a gradient-boosted model; no numeric score if calibration fails the PRD kill signal (ECE under 0.10, else tiers only).
- **Recommendation:** start with a model whose coefficients we can print next to a Decision Record. Feature list is FR-CNF-004. If ECE cannot get under 0.10 on the held-out set, ship tiers and stop publishing a probability (PRD section 12.3).
- **What would change it:** a simple model misses the 0.05 ECE target by a wide margin and a more flexible model hits it without breaking the "confidence never exceeds the evidence tier" rule (FR-CNF-007).
- **Spike:** not a library spike. M2.6 builds the simple model first. A second model is allowed only inside that milestone's buffer, still reviewed.
- **Owner:** Siddhant. Reviewer: Gaarth.

### OD-08 Native Windows

- **Options:** WSL only; a native shim build with the Windows LLVM installer.
- **Recommendation:** WSL2 is the Windows story (NFR-009). Native is not scheduled.
- **What would change it:** a design partner who cannot use WSL, and a spike that links the shim with the official Windows LLVM 23.1.7 package (the release has a Windows x64 installer).
- **Spike:** none scheduled. A future spike would be at most one week and would not enter a milestone until this decision is reopened.
- **Owner:** Gaarth. Reviewer: Siddhant.

### OD-09 LLVM for the shim and for C2Rust

- **Options:** one LLVM, 23.1.7, for the shim and for the C2Rust build; two pins, 23.1.7 for the shim and whichever LLVM the v0.22.1 build accepts for C2Rust.
- **Recommendation:** try 23.1.7 for both in SP-01 and SP-09. At `e9ccd715`, README says LLVM 7 or later and CI installs libclang 15, 17, and 18. Neither says 23.1.7 works. The container build was not run on 14 December 2026. If the build fails, keep 23.1.7 for the shim and add a second LLVM only for the C2Rust image layer. Do not move the shim to LLVM 14 or 21 to make C2Rust comfortable.
- **What would change it:** a build log from the pinned commit against the 23.1.7 tarball. Success closes this toward one LLVM. Failure closes it toward two, with both checksums written down. Versions are not guessed here.
- **Spike:** the C2Rust build attempt inside SP-09, using the tarball SP-01 already unpacked. At most the same week.
- **Owner:** Gaarth. Reviewer: Siddhant.

### OD-10 Source mapping from C2Rust output

- **Options:** trust `#[c2rust::src_loc = "line:col"]` plus the input file from `compile_commands.json`; parse comments; match tokens back to preprocessed output; give up and show only the Rust.
- **Recommendation:** the attribute plus the compile-command input file. The attribute format is verified at v0.22.1 and carries no file path. Whether one output file is one input file, and whether the line is the original source line rather than a preprocessed line, is `[UNVERIFIED]` until SP-09. Comments are a weak second source: the pin lists comment preservation as partial.
- **What would change it:** the 50-function sample in SP-09. Under 50% resolved to a real project line is a no-go for the wrap. 50% to 80% stays a wrap and spends at most two v1 buffer weeks on the mapper. The v1 exit target is separate and higher (implementation plan, v1 exit).
- **Spike:** SP-09.
- **Owner:** Gaarth for the mapper. Siddhant reviews the sample.


