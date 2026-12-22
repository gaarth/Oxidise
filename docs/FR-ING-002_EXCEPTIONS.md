# FR-ING-002 exceptions for v1

Recorded 2026-12-22 against M1.2. The first v1 buffer week (master plan
week 22) is allocated to these three unfinished reference captures.

| Build system | Status | Reference capture still required |
|---|---|---|
| Meson | EXCEPTION | Init can read an existing compilation database. It does not run Meson setup or locate the native Ninja export. Run one reference project from init through analysis with native capture. |
| Autotools | EXCEPTION | Init can read a database produced by interception. It does not configure an Autotools project and capture its Make build. Run one reference project through both steps. |
| Bazel | EXCEPTION | Init detects the legacy workspace/build markers and can read a prepared database. It does not extract Bazel compile actions or generate a database. Run one reference project through action capture and analysis. |

CMake and Make automatic capture passed on the packet demo. A prepared
database can be used for the three systems above while the reference
captures remain open. [Implementation plan](IMPLEMENTATION_PLAN.md)
