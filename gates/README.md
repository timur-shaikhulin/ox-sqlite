# The gates

Every check this version of ox-sqlite passed before it was merged, here
to run again by anyone, without the translator: SQLite 3.55.0's own
suites (sqllogictest, fuzzcheck, speedtest1, the shell's scripts), the
external suite (processes, threads, crashes, faults, fuzzing), rusqlite's
suite through the crates, and the crates' own checks, each on the translated code and, where
the suite compares, against SQLite's C built here.

```sh
core/ci_setup.sh                                      # Ubuntu 24.04 x86-64: packages and Rust, once
./run                                                 # every replay gate; ./run --group NAME: one group
python3 core/platform_gates.py crate                  # cross-platform: crate, msrv, rusqlite-api, safe-ext, slt
```

About 20 minutes on 8 cores and 20 GB of memory; 15 GB of disk for `./run`.
On Linux ARM64, macOS ARM64, and Windows x86-64 (and Linux x86-64 when
dispatched with `mode=platform-gates`), CI runs `core/platform_gates.py`
(`crate`, `msrv`, `rusqlite-api`, `safe-ext`, and sharded `slt`) directly
against the repository's shipped crates.

| Folder | What |
| --- | --- |
| `translations/` | the translator's work: each test program SQLite's suites need, translated (one translation of SQLite per option set the suite uses), and every other call of the translator the gates make, each with the call it answers (`call.json`) |
| `data/` | the datasets, as their origins publish them (`data/DATA.md`) |
| `oxlift`, `core/`, `libs/sqlite/`, `lang/c/` | the gates: their command and scheduler (`./oxlift test`, `core/gates.py`), the scripts that build and run each suite and the tests written for the crates (`libs/sqlite/`), the runtime the test programs use and the small C tests (`lang/c/`) |

The gates are oxlift's, the translator's project (its source is not
public yet), as of the commit that made this version (`cb6d745d3c9bd959622714f935abdaeafe9317e1`,
the translator `3302f141b5b4a400ad4ae43b36ee6dd0f8ce389c`). There they run with the translator;
here `translations/` answers each call of it (`core/tstore.py`), and
everything else runs as it is: every build of the translated code, every C
build it is compared with, every test. Two gates test the translator itself
and are not here (`lit`, `det`).

Licence: MIT or Apache-2.0, at your option; the datasets their own
(`data/DATA.md`).
