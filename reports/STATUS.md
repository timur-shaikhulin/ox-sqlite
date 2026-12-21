# Status: SQLite 3.55.0, crates 0.1.0

Written by the pipeline that made `crates/`, from `status.json` beside it; not edited by hand.

Measured 2026-12-21 on AMD EPYC Processor (with IBPB), 8 CPUs, Linux 6.8.0-147-generic.

| Image | Digest |
| --- | --- |
| gates | `ghcr.io/timur-shaikhulin/oxlift-gates@sha256:8fbdfed66279690ea9f0f9bdf773578156e93f64db1f1c3df7d9363fc8209178` |
| oxlift | `ghcr.io/timur-shaikhulin/oxlift@sha256:227d262b72bc33c0ca296d14b0d414d2a4b2056b4f107886d99363c724302dc1` |

## Speed against C

| Workload | C at `-O2` | the translation | Time | Instructions |
| --- | --- | --- | --- | --- |
| speedtest1 --size 100 --memdb | 3.256 s | 5.086 s | 1.56× | 60.66 G against 30.80 G: 1.97× |
| an application (insert, index, lookup, aggregate, json, update, fts, integrity) | 2.261 s | 3.267 s | 1.44× |  |

A run's times move with the machine by a tenth and more; the instructions move by less than 1%.

## Size

- ox-rusqlite: package 0.1 MB (unpacked 0.5 MB; crates.io limit 10 MB); cold release build 46 s on 8 cores, peak 2.3 GB in one process
- ox-sqlite: package 2.9 MB (unpacked 20.3 MB; crates.io limit 10 MB); cold release build 47 s on 8 cores, peak 2.3 GB in one process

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
| `crate` | pass | 16 passed, 0 failed ox-sqlite ox-rusqlite, 26M) |
| `crate_translate` | pass | translated: (ox-sqlite ox-rusqlite) |
| `det` | pass | 2 passed, 0 failed |
| `examples` | pass | 8 passed, 0 failed |
| `rusqlite_api` | pass | pass: rusqlite's tests are the committed ones (312 pass, 0 fail, 55 n/a) |
| `safe` | pass | 13 passed, 0 failed |
| `safe_ext` | pass | 6 passed, 0 failed |
| `safe_fuzz` | pass | SAME output and exit code |
| `safe_progs_build` | pass | built: (shell, speed, slt) |
| `safe_shell` | pass | 28 passed, 0 failed |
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
| `safe_slt_api_build` | pass | built: |
| `safe_speed` | pass | 11 passed, 0 failed |
| `tinyhash_crate` | pass | 7 passed, 0 failed ox-tinyhash, 384K) |
