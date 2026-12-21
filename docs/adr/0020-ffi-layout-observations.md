ADR-020: Compare measured C and Rust FFI layouts

Status: proposed

Context: FR-VER-006 requires agreement on size, alignment, and field offsets for FFI-visible types. The existing comparison accepts only supplied sizes and alignments. An ABI struct can keep both values while its fields move.

Decision: Each verification request identifies the target, ABI-relevant compilation settings, and the expected set of FFI-visible types and mapped fields. The verifier compiles and runs paired probes for the original C declarations and migrated Rust types using that target and those settings. C uses the actual headers and measures with `sizeof`, `_Alignof`, and `offsetof`. Rust measures the actual migrated types with `size_of`, `align_of`, and `offset_of`. Both probes report observations in bytes, keyed by the expected type and field identities. An explicit mapping handles names that changed during migration. The verifier does not assume that source declaration order establishes the correspondence.

The verifier compares target identity and observation coverage before comparing values. A type agrees when its measurements and every mapped field offset agree. A mismatch records the type or field identity and both measurements. A missing, unexpected, duplicated, or unsupported observation causes an incomplete comparison and prevents acceptance. For example, a bit-field whose offset cannot be obtained with C `offsetof` needs separate measurement support. A compiler or probe failure is an execution failure. The module passes the layout layer only when every expected type agrees. An empty type set may be declared not applicable when the module has no FFI-visible types. It contributes no measured types to the scorecard.

Build and run the project probes within the containment required by FR-SEC-009. A probe failure never falls back to guessed layout facts. Pass counts and mismatches apply only to the measured target and settings, so the verifier keeps those values with the result. This contract does not revise the Decision Record schema.

Alternatives considered: Comparing just size and alignment. Reading Rust source field order. Using host layout values when the migration targets a different ABI. None can detect all required offsets on the target.

Consequences: A consumer can count the measured types, name offset mismatches, and distinguish an incomplete comparison from a passing one. Acceptance compiles original C and migrated Rust probes for the same target. A struct with members `uint32_t first` and `uint8_t second` must agree with the corresponding `#[repr(C)]` Rust struct. Reversing the Rust fields keeps size and alignment equal on x86-64 while moving both offsets, and must fail the layout gate. Include a missing-field control so partial coverage cannot pass.

Evidence: M1.5 and M1.6 in `docs/IMPLEMENTATION_PLAN.md`. FR-L0-003, FR-VER-006, and FR-SEC-009 in `docs/OXIDISE_PRD.md`. The exploratory C probe on pinned Linux Clang 23.1.7 measured size 8, alignment 4, and offsets 0 and 4. Rust 1.100.1 on Windows x64 measured the same values for the corresponding type and offsets 4 and 0 after reordering, with identical size and alignment. The exploratory runs use different targets, so they demonstrate the test case and do not establish layout agreement on a supported target. Issue 35.
