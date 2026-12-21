# Migration report: alloc

## Decisions, worst first
- [Low] 0.20 dr_fail raw pointer (NeedsHuman)
  - action: do not apply
  - location: alloc.c:4
  - rust: src/alloc.rs:9
  - build: fail
  - evidence: ev-build (build) cargo check failed

## Not verified
- the build gate failed
