#!/usr/bin/env python3
"""How the safe crate reaches the library's records by name (docs/records.md;
backlog milestone R, D24 as D29 restates it). Records are views over C's
bytes: a field loaded or stored goes through its record's view
(`mem.view::<R>(p).f()`, `mem.view_mut::<R>(p).set_f(v)`); a member used
otherwise (an array, a member record, a bit-field's unit, its address)
is its address by name (`p.add(R::f)`). The goal: every member load and
store through a view.

Inputs (core/reports/records.sh passes them): RECORDS, the safe crate's
records.json (cir-rust --records-report: per record its member accesses
in the CIR); LIB, the crate's src/lib.rs.

A record's status:
  view    it has a view type (`impl crt::Record for R`): fields of it are
          loaded or stored
  addr    its members are only addressed (arrays, member records,
          bit-field units), by name
  none    no member of it is reached by name in the code (used whole, or
          only at offset 0)
Output: Markdown on stdout; with LOCK, the lock: one line per record,
`record NAME STATUS`, sorted (the library's LIB_LOCKS/records.txt).
Usage: records.py RECORDS LIB [LOCK]"""
import collections
import json
import glob
import os
import re
import sys

recs = json.load(open(sys.argv[1]))["records"]
# lib.rs and the engine's functions in their parts (lang/c/modsplit.py, G-MODS)
lib = open(sys.argv[2]).read() + "".join(
    open(f).read() for f in sorted(glob.glob(os.path.join(os.path.dirname(sys.argv[2]), "engine", "*.rs"))))
total_cir = sum(r["member_accesses"] for r in recs)

viewed = set(re.findall(r"^impl crt::Record for (\w+) \{", lib, re.M))
offsets = collections.defaultdict(set)      # record -> its offset constants
for blk in re.finditer(r"^impl (\w+) \{\n((?:(?:    ///[^\n]*\n)?    pub const \w+: i64 = \d+;\n)+)\}", lib, re.M):
    offsets[blk.group(1)] = set(re.findall(r"pub const (\w+):", blk.group(2)))
# (a view of checked memory, mem.view::<R>(p); of a record local's or a place
# parameter's bytes, R::view(..): backlog R-LOCAL2, R-PLACE)
views = collections.Counter(re.findall(r"\bmem\.view(?:_full)?(?:_mut)?::<(\w+)>\(", lib))
views.update(re.findall(r"(?<![\w:])(\w+)::view(?:_mut)?\(", lib))
addrs = collections.Counter()
for r, f in re.findall(r"\.add\((\w+)::(\w+)\)", lib):
    if f in offsets.get(r, ()):
        addrs[r] += 1

# loads and stores through a pointer built from a member's address (an
# element of a member array, a field of a record reached so): not yet
# through a view
by_ptr = 0
for l in lib.splitlines():
    m_ = re.search(r"\bmem\.(?:ld|st)\w*(?:::<[^>]*>)?\((.*)", l)
    if m_ and any(f in offsets.get(r, ()) for r, f in re.findall(r"\.add\((\w+)::(\w+)\)", m_.group(1))):
        by_ptr += 1
n_views = sum(views.values())
n_addrs = sum(addrs.values())
loads = len(re.findall(r"\bmem\.ld\w*(?:::<[^>]*>)?\(", lib))
stores = len(re.findall(r"\bmem\.st\w*(?:::<[^>]*>)?\(", lib))
bits = len(re.findall(r"\bmem\.(?:ld|st)_bits\(", lib))


def pct(a, b):
    return f"{100 * a / b:.1f}%" if b else "-"


def status(name):
    if name in viewed:
        return "view"
    if addrs[name]:
        return "addr"
    return "none"


rows = [(r["record"], status(r["record"]), r["member_accesses"], views[r["record"]], addrs[r["record"]]) for r in recs]

print("| Records of the safe crate | |")
print("| --- | ---: |")
print(f"| records | {len(rows)} |")
print(f"| with a view type (`view`) | {sum(1 for _, s, *_ in rows if s == 'view')} |")
print(f"| only addressed by name (`addr`) | {sum(1 for _, s, *_ in rows if s == 'addr')} |")
print(f"| member accesses in the CIR | {total_cir} |")
print(f"| member loads and stores in the code | {n_views + by_ptr} |")
print(f"| **through views** (`mem.view::<R>(p).f()`, `R::view(..).f()`, `set_f`) | **{n_views} ({pct(n_views, n_views + by_ptr)})** |")
print(f"| through a pointer to a member (`mem.ld(p.add(R::f)...)`: array elements) | {by_ptr} |")
print(f"| member addresses by name (`p.add(R::f)`: arrays, member records, bit-field units, `&p->f`) | {n_addrs} |")
print(f"| bit-field reads and writes on their unit (`mem.ld_bits`, `mem.st_bits`) | {bits} |")
print(f"| loads through a pointer in the code (`mem.ld*`) | {loads} |")
print(f"| stores through a pointer in the code (`mem.st*`) | {stores} |")
print()
print("| Record | Member accesses (CIR) | Status | Through its view | Addressed by name |")
print("| --- | ---: | --- | ---: | ---: |")
for n, s, a, v, d in sorted(rows, key=lambda x: (-x[2], x[0])):
    print(f"| {n} | {a} | {s} | {v} | {d} |")

if len(sys.argv) > 3:
    lock = sorted(f"record {n} {s}" for n, s, *_ in rows)
    open(sys.argv[3], "w").write("\n".join(lock) + "\n")
