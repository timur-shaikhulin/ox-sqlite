# Status: SQLite 3.55.0, crates 0.1.0

Written by the pipeline that made `crates/`, from `status.json` beside it; not edited by hand.

Measured 2026-12-25 on Intel(R) Xeon(R) 6975P-C, 4 CPUs, Linux 7.0.0-1018-aws.

| Image | Digest |
| --- | --- |
| gates | `ghcr.io/timur-shaikhulin/oxlift-gates@sha256:c7b00f0796ee290ced329896737e98b2593f03fd5d891aeb54d8ab8ab0f7d73e` |
| oxlift | `ghcr.io/timur-shaikhulin/oxlift@sha256:3bb96ed92e0c53223b8304ee9f78c5b9f41831263bcc8bb120bb366881e15d60` |

## Speed against C

| Workload | C at `-O2` | the translation | Time | Instructions |
| --- | --- | --- | --- | --- |
| speedtest1 --size 100 --memdb | 2.792 s | 4.047 s | 1.45× | not counted |
| an application (insert, index, lookup, aggregate, json, update, fts, integrity) | 1.723 s | 2.44 s | 1.42× | not counted |

A run's times move with the machine by a tenth and more. This machine does not count instructions.

## Size

- ox-rusqlite: package 0.2 MB (unpacked 1.0 MB; crates.io limit 10 MB); cold release build 47 s on 4 cores, peak 2.2 GB in one process
- ox-sqlite: package 3.1 MB (unpacked 26.7 MB; crates.io limit 10 MB); cold release build 44 s on 4 cores, peak 2.2 GB in one process

## Platforms

| Platform | Target | Checked in CI by |
| --- | --- | --- |
| Linux x86-64 | `x86_64-unknown-linux-gnu` | crate, msrv, rusqlite-api, safe-ext, slt |
| Linux ARM64 | `aarch64-unknown-linux-gnu` | crate, msrv, rusqlite-api, safe-ext, slt |
| macOS ARM64 | `aarch64-apple-darwin` | crate, msrv, rusqlite-api, safe-ext, slt |
| Windows x86-64 | `x86_64-pc-windows-msvc` | crate, msrv, rusqlite-api, safe-ext, slt |

Other 64-bit little-endian targets are not checked; 32-bit and big-endian targets are refused at compile time.

## The gates

| Gate | Verdict | Result |
| --- | --- | --- |
| `api` | pass | pass: the API's pointer facts are the committed ones (1148 of 1148 complete) |
| `api_ux` | pass | pass: the friendliness report is the committed one (0 to do, 78 not applicable) |
| `confidential` | pass | pass: nothing marked confidential |
| `crate` | pass | 18 passed, 0 failed |
| `crate_translate` | pass | translated: (ox-sqlite ox-rusqlite) |
| `crt` | pass | test result: ok. 88 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.31s |
| `det` | pass | 2 passed, 0 failed |
| `examples` | pass | 8 passed, 0 failed |
| `gates_test` | pass | OK |
| `no_unsafe` | pass | pass: no `unsafe` but what the list says |
| `refusals` | pass | 54 passed, 0 failed |
| `rusqlite_api` | pass | pass: rusqlite's tests are the committed ones (312 pass, 0 fail, 55 n/a) |
| `safe` | pass | 18 passed, 0 failed |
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
