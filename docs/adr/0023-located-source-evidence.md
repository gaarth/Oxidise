# ADR 023 - Located source evidence for v1

Status: implemented in the local v1 candidate

## Context

Issue #52 needs declaration identity, CFG membership, pointer predicates, indexed access, and integer semantics from Clang. Legacy IR 1.0.0 has function-level call arrays and pointer hints. Those arrays cannot distinguish mutually exclusive frees or locate an arithmetic promotion.

## Decision

Add the optional `source_facts` array to each function in shim protocol 1 and IR 1.0.0. The first CFG block is the entry when this field is present. Every fact has an expansion location, an optional block ID, and a tagged observation. A declaration is identified by its canonical declarator file, line, column, and name. The project reader normalizes paths inside the captured root before sealing the IR.

| C input | Evidence emitted |
|---|---|
| `void *p = malloc(4); if (flag) free(p);` | The allocation call includes the declaration of `p` in the branch condition block. The free carries the same declaration in its pointer arguments and belongs to the taken branch. An exit with a live allocation is reported for review. |
| `if (!p) return 0; return *p;` | A parameter observation names the declaration of `p`. A null-test observation records that the true edge is the null edge. A test absent from the CFG has an unknown edge. |
| `for (unsigned i=0; i<n; ++i) sum += buf[i];` | The index observation records the declarations for `buf`, `i`, and `n`. The matching loop comparison supplies a bound candidate. Bounds, aliasing, and initialization still need proof. |
| `unsigned total = value + 1u;` | The arithmetic observation names `+`, the promoted unsigned type and its width, and the operator location. Analysis labels the site as wrapping. Signed arithmetic with unresolved ranges remains a UB-risk candidate. |

Direct calls name their callee when one exists. Unresolved callees, declarations, blocks, edges, and loop bounds are null. Pointer returns, alias assignments, and unresolved rebindings mark the allocation lifetime unknown. The CFG pass also resolves a one-parameter cleanup helper when its entire body unconditionally frees that argument. Custom allocators, arbitrary aliasing, interprocedural frees, and general loop invariants need additional analysis.

A missing array selects the legacy analysis path. An empty array means the new shim reported zero source observations. The writer omits the field for legacy functions so existing canonical content hashes can still be reproduced. Older strict readers reject the additive field in newly emitted bundles.

## Evidence

The native integration test captures and reads real Clang output, exercises 128 seeded allocation cases, and checks pointer guards, loop bounds, and arithmetic. Existing stored IR and CLI fixtures exercise the legacy read path.
