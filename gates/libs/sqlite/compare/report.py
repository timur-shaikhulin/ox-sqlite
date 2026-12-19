#!/usr/bin/env python3
"""The comparison's tables from its raw results (libs/sqlite/compare/compare.sh run):
medians, ratios to SQLite's C, and every result checked against C's.

  python3 libs/sqlite/compare/report.py RESULTS_DIR > report.md

Raw files: speedtest1.ENGINE.K.txt (sqlbench's output; c-original is
SQLite's own speedtest1), tpch.ENGINE.qN.K.txt ("ok SECONDS ROWS HASH" or
"error ..."), failures.txt, env.txt."""
import glob
import math
import os
import re
import statistics
import sys

R = sys.argv[1]
NAMES = {"c": "SQLite (C)", "ox": "ox-sqlite", "turso": "Turso", "fsqlite": "FrankenSQLite",
         "graphite": "graphitesql", "c-original": "SQLite's speedtest1.c"}
ENGINES = [e for e in ("c", "ox", "turso", "fsqlite", "graphite")
           if glob.glob(os.path.join(R, f"speedtest1.{e}.*.txt")) or glob.glob(os.path.join(R, f"tpch.{e}.*"))]


def fmt(x, d=3):
    return "–" if x is None else f"{x:.{d}f}"


def ratio(a, b):
    return None if a is None or b is None or b == 0 else a / b


def speedtest(e):
    """{test: [seconds per run]}, [totals], {hashes}, set of skipped tests."""
    tests, totals, hashes, skipped, names = {}, [], set(), set(), {}
    for f in sorted(glob.glob(os.path.join(R, f"speedtest1.{e}.*.txt"))):
        if f.endswith(".err"):
            continue
        txt = open(f, errors="replace").read()
        for m in re.finditer(r"^\s*(\d+) - (.*?)\.*\s+(?:(\d+\.\d+)s|skipped)\s*$", txt, re.M):
            n = int(m.group(1))
            names[n] = m.group(2).strip()
            if m.group(3) is None:
                skipped.add(n)
            else:
                tests.setdefault(n, []).append(float(m.group(3)))
        t = re.search(r"TOTAL\.*\s+(\d+\.\d+)s", txt)
        if t:
            totals.append(float(t.group(1)))
        h = re.search(r"Verification Hash: (\d+) (\w+)", txt)
        if h:
            hashes.add((int(h.group(1)), h.group(2)))
    return tests, totals, hashes, skipped, names


def tpch(e, q):
    """(median seconds or None, rows, hash, error text)."""
    ts, rows, h, err = [], None, None, None
    for f in sorted(glob.glob(os.path.join(R, f"tpch.{e}.q{q}.*.txt"))):
        line = open(f, errors="replace").readline().strip()
        if line.startswith("ok "):
            _, s, n, hh = line.split()
            ts.append(float(s))
            rows, h = int(n), hh
        else:
            err = line[6:] if line.startswith("error ") else line
    return (statistics.median(ts) if ts else None), rows, h, err


out = []
p = out.append
p("# Results\n")
if os.path.exists(os.path.join(R, "env.txt")):
    p("```\n" + open(os.path.join(R, "env.txt")).read().strip() + "\n```\n")

# ---- speedtest1
st = {e: speedtest(e) for e in ["c-original"] + ENGINES}
p("## speedtest1, test set main, in memory\n")
p("The median of the runs' TOTAL; the hash is speedtest1's `--verify` hash of every result row.\n")
p("| Engine | Total (s) | Against C | Tests run | Skipped (failed) | Result hash |")
p("| --- | --- | --- | --- | --- | --- |")
cref = statistics.median(st["c"][1]) if st.get("c") and st["c"][1] else None
chash = st["c"][2] if st.get("c") else set()
for e in ["c-original"] + ENGINES:
    tests, totals, hashes, skipped, _ = st[e]
    tot = statistics.median(totals) if totals else None
    if skipped:
        hs = "not comparable (tests skipped)"
    elif not hashes:
        hs = "–"
    elif hashes == chash:
        hs = "same as C"
    else:
        hs = "differs: " + ", ".join(f"{n} {h[:16]}" for n, h in sorted(hashes))
    p(f"| {NAMES[e]} | {fmt(tot)} | {fmt(ratio(tot, cref), 2)}x | {len(tests)} | "
      f"{', '.join(map(str, sorted(skipped))) or 'none'} | {hs} |")
p("")
# per test
allt = sorted(set().union(*[set(st[e][0]) | st[e][3] for e in ENGINES]))
names = {}
for e in ENGINES:
    names.update(st[e][4])
p("Per test: the median seconds, and in brackets the ratio to SQLite (C) through the same harness.\n")
p("| Test | " + " | ".join(NAMES[e] for e in ENGINES) + " |")
p("| --- |" + " --- |" * len(ENGINES))
for t in allt:
    cells = []
    c = statistics.median(st["c"][0][t]) if t in st["c"][0] else None
    for e in ENGINES:
        if t in st[e][3]:
            cells.append("failed")
        elif t in st[e][0]:
            v = statistics.median(st[e][0][t])
            rr = ratio(v, c)
            cells.append(fmt(v) + ("" if e == "c" or rr is None else f" ({rr:.1f}x)"))
        else:
            cells.append("–")
    p(f"| {t} {names.get(t, '')[:48]} | " + " | ".join(cells) + " |")
p("")

# ---- TPC-H
p("## TPC-H, scale factor 1, the 22 queries\n")
p("The median seconds of the runs; `wrong` is a result whose row count or hash differs from C's; "
  "`error` the engine refused the query or crashed; `timeout` it ran out of time.\n")
p("| Query | " + " | ".join(NAMES[e] for e in ENGINES) + " |")
p("| --- |" + " --- |" * len(ENGINES))
sums = {e: 0.0 for e in ENGINES}
okall = {e: 0 for e in ENGINES}
wrong = {e: 0 for e in ENGINES}
failed = {e: 0 for e in ENGINES}
logs = {e: [] for e in ENGINES}
errors = []
for q in range(1, 23):
    c = tpch("c", q)
    cells = []
    for e in ENGINES:
        t, rows, h, err = tpch(e, q)
        if t is None:
            failed[e] += 1
            kind = "timeout" if err and "timeout" in err else "error"
            cells.append(kind)
            errors.append(f"- {NAMES[e]}, Q{q}: {err}")
            continue
        if e != "c" and (rows != c[1] or h != c[2]):
            wrong[e] += 1
            cells.append(f"wrong ({fmt(t, 2)})")
            errors.append(f"- {NAMES[e]}, Q{q}: {rows} rows, hash {h}; C: {c[1]} rows, hash {c[2]}")
            continue
        okall[e] += 1
        sums[e] += t
        if c[0]:
            logs[e].append(math.log(t / c[0]) if t > 0 and c[0] > 0 else 0)
        rr = ratio(t, c[0])
        cells.append(fmt(t, 2) + ("" if e == "c" or rr is None else f" ({rr:.1f}x)"))
    p(f"| Q{q} | " + " | ".join(cells) + " |")
p("")
p("| Engine | Correct | Wrong | Error or timeout | Geometric mean against C (correct queries) |")
p("| --- | --- | --- | --- | --- |")
for e in ENGINES:
    gm = math.exp(sum(logs[e]) / len(logs[e])) if logs[e] else None
    p(f"| {NAMES[e]} | {okall[e]} | {wrong[e]} | {failed[e]} | {'–' if e == 'c' else fmt(gm, 2) + 'x'} |")
p("")
if errors:
    p("Failures, as each engine reported them:\n")
    out.extend(errors)
    p("")
rpath = os.path.join(R, "rows.txt")
if os.path.exists(rpath):
    p("speedtest1's result rows against SQLite (C)'s, in order and as sorted multisets:\n")
    p("```\n" + open(rpath).read().strip() + "\n```\n")
fpath = os.path.join(R, "failures.txt")
if os.path.exists(fpath):
    p("speedtest1 tests skipped after a failure:\n")
    p("```\n" + open(fpath, errors="replace").read().strip() + "\n```")
print("\n".join(out))
