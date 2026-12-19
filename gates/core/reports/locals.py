#!/usr/bin/env python3
"""Which of a safe crate's address-taken locals are Rust locals (backlog
R-LREP, R-LOCAL1, R-LOCAL2, R-PLACE; docs/locals.md).

Inputs (core/reports/locals.sh passes them): LOCALS, the crate's locals.json
(cir-rust --locals-report); optionally COUNTS, a counted run's
CRT_COUNT_LOCALS file ("id count" lines: how often each local was made).

A local's verdict:
  rust        a Rust local (lent as &mut x to place parameters, read as
              bytes, a record's [u8; N] through its views)
  memory      in checked memory (m.alloca), for the reason given
Output: Markdown on stdout; with LOCK, the lock: one line per local,
`local FUNCTION NAME VERDICT`, sorted (the library's LIB_LOCKS/locals.txt).
Usage: locals.py LOCALS [COUNTS|-] [LOCK]"""
import collections
import json
import sys

d = json.load(open(sys.argv[1]))
counts = {}
if len(sys.argv) > 2 and sys.argv[2] != "-":
    for line in open(sys.argv[2]):
        i, n = line.split()
        counts[int(i)] = int(n)
locals_ = d["locals"]
s = d["summary"]


def pct(a, b):
    return f"{100 * a / b:.1f}%" if b else "-"


n = len(locals_)
by = collections.Counter(l["verdict"] for l in locals_)
print("| Address-taken locals | |")
print("| --- | ---: |")
print(f"| locals in memory before (address taken) | {n} |")
print(f"| **Rust locals** (`rust`) | **{by['rust']} ({pct(by['rust'], n)})** |")
print(f"| in memory (`memory`) | {by['memory']} |")
print(f"| pointer parameters | {s['pointer_params']} |")
print(f"| place parameters: `impl crt::Place<T>` / `impl crt::Bytes` | {s['params_place']} / {s['params_bytes']} |")
print(f"| generic functions; of them called with a local and with memory (two forms) | {s['functions_generic']}; {s['functions_two_forms']} |")
print(f"| scalar places LLVM does not prove `captures(none)` (information) | {s['place_llvm_not_nocapture']} |")
if counts:
    tot = sum(counts.values())
    w = collections.Counter()
    for l in locals_:
        w[l["verdict"]] += counts.get(l["id"], 0)
    print(f"| allocations in the counted run | {tot} |")
    print(f"| **of them Rust locals** | **{w['rust']} ({pct(w['rust'], tot)})** |")
print()
print("Why locals stay in memory (the first reason found):")
print()
print("| Reason | Locals |" + (" Allocations |" if counts else ""))
print("| --- | ---: |" + (" ---: |" if counts else ""))
why = collections.Counter()
whyw = collections.Counter()
for l in locals_:
    if l["verdict"] != "rust":
        r = l.get("why", "")
        if r.startswith("passed to the C library"):
            r = "passed to the C library"
        why[r] += 1
        whyw[r] += counts.get(l["id"], 0)
for r, k in sorted(why.items(), key=lambda x: (-whyw[x[0]], -x[1], x[0])):
    print(f"| {r} | {k} |" + (f" {whyw[r]} |" if counts else ""))
if counts:
    print()
    print("The locals made most often:")
    print()
    print("| Function | Local | Bytes | Allocations | Verdict | Why |")
    print("| --- | --- | ---: | ---: | --- | --- |")
    for l in sorted(locals_, key=lambda l: -counts.get(l["id"], 0))[:40]:
        if counts.get(l["id"], 0) == 0:
            break
        print(f"| {l['function']} | {l['local']} | {l['bytes']} | {counts[l['id']]} | {l['verdict']} | {l.get('why', '')} |")

if len(sys.argv) > 3:
    lock = sorted(f"local {l['function']} {l['local'] or '-'} {l['verdict']}" for l in locals_)
    open(sys.argv[3], "w").write("\n".join(lock) + "\n")
