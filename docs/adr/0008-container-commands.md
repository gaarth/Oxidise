ADR-008: Project commands run in a container

Status: accepted

Context: `oxidise init --container` has to mean the same thing on two machines. The supported environment is the devcontainer, not a host-specific install.

Decision: The devcontainer is the reference environment. It pins Ubuntu 24.04 by digest and LLVM 23.1.7 by the GitHub release checksum. Native Windows is not a v1 target. Verification sandboxes beyond the devcontainer are not implemented in this tree.

Alternatives considered: Nix. A bare host install as the supported path.

Consequences: Docker is required to build the image. This session did not build it. `init --container` records the flag and hashes it with the manifest.

Evidence: `docs/TECH_STACK.md` section 9.3. `docs/OXIDISE_PRD.md` section 9.2.
