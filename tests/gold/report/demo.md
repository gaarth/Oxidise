# Migration report: demo

## Decisions, worst first
- [Low] 0.20 dr_a raw pointer (NeedsHuman)
  - action: review
  - location: demo.c:1
  - rust: (none)
  - build: not run
  - evidence: ev1 (nullability) unknown stays raw
- [Medium] 0.80 dr_b raw pointer (Heuristic)
  - action: review
  - location: demo.c:1
  - rust: (none)
  - build: not run
  - evidence: ev1 (nullability) unknown stays raw

## Not verified
- timing
- source UB
