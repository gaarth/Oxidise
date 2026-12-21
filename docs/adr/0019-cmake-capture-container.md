ADR-019: Native CMake capture in a container

Status: proposed

Context: M1.2 requires a standard CMake C project to produce a compilation database without a hand-written export. Its CMake configure step can execute project code. FR-SEC-009 requires the execution of untrusted code to be sandboxed. ADR-008 defines the pinned reference devcontainer and records the container flag in the project manifest.

Decision: When the project's existing compile_commands.json is available, init reads it using the current path. When a standard CMake project has no database, oxidise init --container uses native CMake's compilation database export with Ninja inside a new constrained container. Provisioning builds or imports the image with the approved devcontainer toolchain and records its immutable local image ID. The runner resolves only that ID from the local runtime, never an unverified mutable tag. A capture may use CMake and a compiler in the image. It cannot pull an image or fetch project dependencies.

The container sees read-only project source and one writable Oxidise-owned build directory beneath the project. It uses stable in-container source and build paths. The runner disables networking, uses an unprivileged user and a read-only root filesystem, drops privileges and capabilities, applies process, memory, CPU, wall-time and output limits, and removes the container when it finishes or fails. Temporary files outside the build directory use a bounded private in-memory filesystem. It has no access to credentials, the Docker socket, or the caller's other project directories. If the runtime or limits are unavailable, or CMake fails to export a valid database, init reports the capture error and leaves the manifest unwritten. It does not fall back to running CMake on the host.

The manifest records the generated database's project-relative location. Consumers run Clang, C2Rust, and CTest with the same source and build mount paths so the database's compiler paths and generated headers remain valid across stages. Init dry-run can inspect a supplied database but does not launch CMake, create a build directory, or write a manifest. If database generation is needed, the dry-run output identifies that prerequisite.

Alternatives considered: Asking every user to create a database. Invoking CMake on the host. Rewriting command paths from the container into host paths.

Consequences: A standard project with the reference tools and local dependencies needs no project-specific configuration to capture. Builds that download dependencies during configure need those dependencies supplied before capture. The capture acceptance check runs a real reference CMake project, reads the generated export, and confirms the source, working directory and generated headers are accessible to the next stage. It also covers dry-run and a configure failure. The devcontainer and command paths must be exercised on two machines before claiming the M1.2 reproducibility requirement.

Evidence: ADR-008, M1.2, FR-ING-001, FR-ING-002, FR-ING-008, FR-CLI-005, and FR-SEC-009. Issue 26.
