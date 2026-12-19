ADR-014: Length-prefixed JSON for the IR binary form

Status: accepted

Context: FR-IR-003 requires a compact binary form as well as JSON. SP-05 says to name a codec from crates.io or, if none qualifies, specify a length-prefixed format. This session did not measure crates.io codecs against JSON.

Decision: The binary form is named `oxir-lp-1`. The bytes are `OXIR`, a little-endian `u16` version `1`, a little-endian `u64` length, then the canonical JSON. JSON remains the interchange. The encoding is not smaller than JSON. A smaller codec is a later pin ADR after a measurement.

Alternatives considered: Naming `postcard` or `bincode` without a version check and a size measurement in this session.

Consequences: `codec::to_binary` and `codec::from_binary` round-trip a schema 1.0.0 bundle. Callers that need a smaller file still use JSON until a measured codec exists.

Evidence: `docs/TECH_STACK.md` section 5.2 and the SP-05 row in `docs/IMPLEMENTATION_PLAN.md` section 11.
