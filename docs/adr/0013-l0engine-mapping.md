ADR-013: L0Engine and the source-mapping record

Status: accepted

Context: The ladder and a later verifier have to read engine output without matching on C2Rust types.

Decision: `L0Engine::translate` returns `EngineOutput`. Each `MappedItem` has a name, an optional project file, and an optional line. A path outside the project root, a `/tmp/` path, or a `.i` file is a miss. `setjmp` and `longjmp` are flagged. `TestDouble` implements the same trait.

Alternatives considered: Returning C2Rust ASTs. Treating a preprocessed line number as a project line.

Consequences: Callers use `read_engine`. The c2rust backend spawns `c2rust transpile <compile_commands> --emit-build-files`. A spawn failure is an error.

Evidence: `docs/IMPLEMENTATION_PLAN.md` M1.5. `docs/TECH_STACK.md` section 5.11 on `src_loc` being `line:column` without a path.
