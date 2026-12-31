# Status: SQLite 3.55.0, crates 0.1.0

Written by the pipeline that made `crates/`, from `status.json` beside it; not edited by hand.

Measured 2026-12-31 on AMD EPYC 9V74 80-Core Processor, 4 CPUs, Linux 7.0.0-1020-azure.

| Image | Digest |
| --- | --- |
| gates | `ghcr.io/timur-shaikhulin/oxlift-gates@sha256:ee004f8df1d478ffe6bb3212011cf7764728bf3630ad4620d10c0c4ac57e6459` |
| oxlift | `ghcr.io/timur-shaikhulin/oxlift@sha256:07c19c4fe45d2200eac56bed10229f677fd34e73313bdfd8f222d5df09ec80a9` |

## Speed against C

| Workload | C at `-O2` | the translation | Time | Instructions |
| --- | --- | --- | --- | --- |
| speedtest1 --size 100 --memdb | 3.271 s | 4.986 s | 1.52× | not counted |
| an application (insert, index, lookup, aggregate, json, update, fts, integrity) | 2.888 s | 3.961 s | 1.37× | not counted |

A run's times move with the machine by a tenth and more. This machine does not count instructions.

## Size

- ox-rusqlite: package 0.3 MB (unpacked 1.2 MB; crates.io limit 10 MB); cold release build 54 s on 4 cores, peak 2.2 GB in one process
- ox-sqlite: package 3.1 MB (unpacked 26.8 MB; crates.io limit 10 MB); cold release build 50 s on 4 cores, peak 2.2 GB in one process

## Platforms

| Platform | Target | Checked in CI by |
| --- | --- | --- |
| Linux x86-64 | `x86_64-unknown-linux-gnu` | crate, msrv, rusqlite-api, safe-ext, slt |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | crate, msrv, rusqlite-api, safe-ext, slt |
| Linux x86-64, musl | `x86_64-unknown-linux-musl` | musl |
| Linux ARM64, musl | `aarch64-unknown-linux-musl` | musl |
| macOS ARM64 | `aarch64-apple-darwin` | crate, msrv, rusqlite-api, safe-ext, slt |
| Windows x86-64 | `x86_64-pc-windows-msvc` | crate, msrv, rusqlite-api, safe-ext, slt |

`aarch64-pc-windows-msvc` is allowed and not checked; every other target is refused at compile time.

## The gates

| Gate | Verdict | Result |
| --- | --- | --- |
| `api` | pass | pass: the API's pointer facts are the committed ones (1148 of 1148 complete) |
| `api_ux` | pass | pass: the friendliness report is the committed one (0 to do, 84 not applicable) |
| `confidential` | pass | pass: nothing marked confidential |
| `crate` | pass | 18 passed, 0 failed |
| `crate_translate` | pass | translated: (ox-sqlite ox-rusqlite) |
| `crt` | pass | test result: ok. 97 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.35s |
| `det` | pass | 2 passed, 0 failed |
| `examples` | pass | 8 passed, 0 failed |
| `gates_test` | pass | OK |
| `no_unsafe` | pass | pass: no `unsafe` but what the list says |
| `refusals` | pass | 54 passed, 0 failed |
| `rusqlite_api` | pass | pass: rusqlite's tests are the committed ones (304 pass, 0 fail, 66 n/a) |
| `safe` | pass | 20 passed, 0 failed |
| `safe_ext` | pass | 7 passed, 0 failed |
| `safe_fuzz` | pass | SAME output and exit code |
| `safe_progs_build` | pass | built: (shell, speed, slt) |
| `safe_shell` | pass | 44 passed, 0 failed |
| `safe_slt:0/10` | pass | 32 passed, 0 failed |
| `safe_slt:1/10` | pass | 80 passed, 0 failed |
| `safe_slt:2/10` | pass | 126 passed, 0 failed |
| `safe_slt:3/10` | pass | 130 passed, 0 failed |
| `safe_slt:4/10` | pass | 128 passed, 0 failed |
| `safe_slt:5/10` | pass | 152 passed, 0 failed |
| `safe_slt:6/10` | pass | 148 passed, 0 failed |
| `safe_slt:7/10` | pass | 148 passed, 0 failed |
| `safe_slt:8/10` | pass | 148 passed, 0 failed |
| `safe_slt:9/10` | pass | 152 passed, 0 failed |
| `safe_slt_api:0/4` | pass | 304 passed, 0 failed |
| `safe_slt_api:1/4` | pass | 332 passed, 0 failed |
| `safe_slt_api:2/4` | pass | 304 passed, 0 failed |
| `safe_slt_api:3/4` | pass | 304 passed, 0 failed |
| `safe_slt_api_build` | pass | built |
| `safe_speed` | pass | 11 passed, 0 failed |
| `tinyhash_crate` | pass | 8 passed, 0 failed |
