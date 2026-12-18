# The gates' datasets

Every input of the gates that is not generated, as its origin publishes
it. `SHA256SUMS` lists every file; `tools/gates_prepare.sh` checks them all
(and each origin's own sums, below) before it unpacks anything.

| Folder | What | Origin | Its own check | Licence |
| --- | --- | --- | --- | --- |
| `sqlite/` | SQLite 3.55.0: the amalgamation and the full sources (fuzzcheck's databases, the test programs, the C the translations are compared with) | [sqlite.org/download.html](https://sqlite.org/download.html) | SHA3-256 `d1ae05ff834bde94ce8d795034d3727ea12fae09711b96703539ba580b824214` (amalgamation) and the source zip's, as sqlite.org lists them (toolchain.lock) | public domain |
| `sqllogictest/` | sqllogictest at check-in `ab599cbdd0`: its driver and its 622 test files (1.1 GB unpacked), as zstd chunks of one tar | [sqlite.org/sqllogictest](https://sqlite.org/sqllogictest), check-in `ab599cbdd0976a63c5cfc7755588f716a7621f27` | Fossil's `manifest` (in the tar): every file's hash | MIT, BSD, CC0 or GPL, at your choice (its COPYRIGHT.md) |
| `crates/` | rusqlite 0.43.0 (its test suite, run on ox-rusqlite) | [crates.io](https://crates.io) | the SHA-256 the crates.io index lists | MIT |

From outside the repository the gates take only: crates.io, for the Rust
dependencies their packages name (pinned by Cargo.lock, which Cargo checks);
a C compiler (clang), for the C builds the translations are compared with;
zstd and the system's usual tools (`tools/ci_setup.sh` installs
them on Ubuntu 24.04).
