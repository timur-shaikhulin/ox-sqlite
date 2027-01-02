# Status: SQLite 3.55.0, crates 0.2.3

Written by the pipeline that made `crates/`, from `status.json` beside it; not edited by hand.

Measured 2027-01-02 on AMD EPYC 9V74 80-Core Processor, 4 CPUs, Linux 7.0.0-1020-azure.

| Image | Digest |
| --- | --- |
| gates | `ghcr.io/timur-shaikhulin/oxlift-gates@sha256:ea989a2946be78607c2da2b7a13b9ef6118644e75962eab24766f41328786e82` |
| oxlift | `ghcr.io/timur-shaikhulin/oxlift@sha256:839b884490eedc726f30f2aa554aaff286660acd9911ebde3ea787079b15e061` |

## Speed against C

| Workload | C at `-O2` | the translation | Time | Instructions |
| --- | --- | --- | --- | --- |
| speedtest1 --size 100 --memdb | 3.316 s | 4.906 s | 1.48× | not counted |
| an application (insert, index, lookup, aggregate, json, update, fts, integrity) | 2.821 s | 3.844 s | 1.36× | not counted |

A run's times move with the machine by a tenth and more. This machine does not count instructions.

## Size

- ox-rusqlite: package 0.3 MB (unpacked 1.2 MB; crates.io limit 10 MB); cold release build 52 s on 4 cores, peak 2.2 GB in one process
- ox-sqlite: package 3.1 MB (unpacked 27.3 MB; crates.io limit 10 MB); cold release build 50 s on 4 cores, peak 2.2 GB in one process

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
| `crt` | pass | test result: ok. 102 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.18s |
| `det` | pass | 2 passed, 0 failed |
| `examples` | pass | 8 passed, 0 failed |
| `gates_test` | pass | OK |
| `no_unsafe` | pass | pass: no `unsafe` but what the list says |
| `refusals` | pass | 54 passed, 0 failed |
| `rusqlite_api` | pass | pass: rusqlite's tests are the committed ones (304 pass, 0 fail, 66 n/a) |
| `safe` | pass | 22 passed, 0 failed |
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
