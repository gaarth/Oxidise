# ADR 025 - v1 exits with a dated libdeflate exception

Status: accepted 2026-12-24

## Context

The v1 exit requires Tier B compile of at least 95% and a Tier A and B test pass rate of at least 98%. Oxidise builds 14/15 Tier B modules and passes 24/25 test suites. Direct C2Rust at `e9ccd715` builds 12/15. libdeflate is the only failure on both gates.

C2Rust drops libdeflate's x86 SIMD functions and emits unaligned vector types that it does not define. libdeflate has no supported switch for a portable x86 build. The remaining routes would edit the benchmark input or fake the missing functions. Neither is an honest measurement.

Master section 5 applies the PRD kill signal when both the wrapped and the direct run fall below the section 12 numbers. Both are below 95% on Tier B. That signal guards against an adapter that adds nothing over C2Rust. Here the wrapped run builds two more modules than the direct run, and one upstream construct accounts for the whole shortfall.

## Decision

v1 exits with this dated exception for libdeflate on the Tier B compile and test rows. The exception does not lower either threshold or reclassify libdeflate. The scorecard keeps reporting 14/15 and 24/25.

The own L0 backend in M3.0 owns libdeflate. It is the backend's first target beyond parity with the C2Rust baseline. The v1 release note states both misses and this exception.

## Evidence

Gate runs 51614235646 and 51638151431 on the reference image. [Upstream limits](../V1_UPSTREAM_LIMITS.md)
