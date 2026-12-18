#!/usr/bin/env python3
"""The ox-sqlite repository: SQLite's translation, every file generated
(docs/development.md, "The ox-sqlite repository"). Called by
tools/sqlite_repo.sh and tools/sqlite_crate.sh.

  sqlite_repo.py fill TEMPLATE OUT [KEY=VALUE ...]
      TEMPLATE with its @KEY@ fields filled (the facts below, then the
      KEY=VALUE given) and its leading <!-- ... --> comment dropped. A
      field left unfilled is an error.
  sqlite_repo.py assemble SAFE OUT [PREVIOUS]
      the repository's tree in OUT (emptied first): SAFE/ox-sqlite (the
      engine, self-contained with its runtime in src/crt/) and
      SAFE/ox-rusqlite (rusqlite's API over it), the gates (REPO_GATES_TREE)
      and the files of the repository's root; its
      CHANGELOG.md computed from PREVIOUS, the repository's previous tree
      (tools/sqlite_changelog.py).
  sqlite_repo.py required-checks
      the CI's jobs that must pass for a pull request to merge: its job
      "CI passed" (which waits for every job of docs/repo/ci.yml but those
      that may fail, continue-on-error, and fails if one did); without one,
      each of those jobs by the name GitHub gives it (a matrix expanded).
  sqlite_repo.py settings
      the repository's settings on GitHub, made what they must be (gh api;
      run again whenever the CI's jobs change): squash merges only, merged
      automatically when allowed, branches deleted when merged, and the
      ruleset "main: pull requests with green CI" on the default branch: no
      push but by a pull request, no force push or deletion, the required
      checks above (from GitHub Actions), no one bypassing it.

The facts: SQLITE_VERSION, SQLITE_SHA3, RUST_MIN, RUSTC_VERSION,
RUSQLITE_VERSION and LLVM_COMMIT (toolchain.lock); REPO_URL; API_TYPED and
API_TESTED (tests/safe_crate/sqlite3/api-coverage.txt); RUSQLITE_PASS,
RUSQLITE_APPLICABLE and RUSQLITE_FAILS (rusqlite-api.txt); CPP2RS_COMMIT
and LLVM_BRANCH_COMMIT (the two repositories' HEAD: assemble only)."""
import os
import re
import shutil
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO_URL = "https://github.com/timur-shaikhulin/ox-sqlite"
# The safe crates' only dependencies (F-NOUNSAFE, D39), the first ones
# required: ox-sqlite, the operating system (nix, jiff); ox-rusqlite
# (L2-SPLIT), the engine, rusqlite's iterators and flag sets (bitflags,
# L2-FLAGS) and the optional conversions of D34. Gate `crate`
# (tools/sqlite_crate.sh) and the assembly below check them.
SAFE_DEPS = {
    "ox-sqlite": (("nix", "jiff"), ()),
    "ox-rusqlite": (("ox-sqlite",), ("fallible-iterator", "fallible-streaming-iterator", "bitflags", "chrono", "time",
                                     "jiff", "uuid", "url", "serde_json", "csv")),
}


def check_deps(pkg, text):
    """An error message if the manifest `text` of the safe package `pkg`
    lacks a required dependency or names one beyond its allowed list."""
    required, optional = SAFE_DEPS[pkg]
    deps = manifest_deps(text)
    for dep in required:
        if dep not in deps:
            return f"{pkg}'s manifest does not declare {dep}"
    if deps - set(required) - set(optional):
        return (f"{pkg}'s manifest declares {sorted(deps - set(required) - set(optional))}, "
                f"beyond the allowed {', '.join(required + optional)}")
    return None


def manifest_deps(text):
    """Every dependency a Cargo manifest names (normal, dev, build, and per
    target), by its package name."""
    import tomllib
    m = tomllib.loads(text)
    tables = [m] + list(m.get("target", {}).values())
    out = set()
    for t in tables:
        for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
            for name, spec in t.get(kind, {}).items():
                out.add(spec.get("package", name) if isinstance(spec, dict) else name)
    return out


def lock():
    """toolchain.lock's KEY=VALUE lines."""
    out = {}
    for line in open(os.path.join(ROOT, "toolchain.lock")):
        m = re.match(r"^(\w+)=(\"[^\"]*\"|\S+)", line)
        if m:
            out[m.group(1)] = m.group(2).strip('"')
    return out


def words(items):
    """A list in prose: `a`, `b` and `c`."""
    items = [f"`{x}`" for x in items]
    return items[0] if len(items) == 1 else ", ".join(items[:-1]) + " and " + items[-1] if items else "none"


def facts():
    t = lock()
    v = int(t["SQLITE_VERSION"])
    f = {
        "SQLITE_VERSION": f"{v // 1000000}.{v // 10000 % 100}.{v // 100 % 100}",
        "SQLITE_SHA3": t["SQLITE_AMALGAMATION_SHA3"],
        "RUST_MIN": t["RUST_MIN_VERSION"].removesuffix(".0"),
        "RUSTC_VERSION": t["RUSTC_VERSION"],
        "RUSQLITE_VERSION": t["RUSQLITE_VERSION"],
        "LLVM_COMMIT": t["LLVM_COMMIT"],
        "REPO_URL": REPO_URL,
        "SQLITE_VERSION_NUMBER": t["SQLITE_VERSION"],
        "SLT_CHECKIN": t["SLT_CHECKIN"],
        # (the CI's gate groups, one runner each: docs/ci-gates.md)
        "GATES_GROUPS": ", ".join(subprocess.run([sys.executable, os.path.join(ROOT, "tools", "gates.py"), "--groups"],
                                                 stdout=subprocess.PIPE, text=True, check=True).stdout.split()),
    }
    locks = os.path.join(ROOT, "tests", "safe_crate", "sqlite3")
    fns = [l.split() for l in open(os.path.join(locks, "api-coverage.txt")) if l.startswith("function ")]
    f["API_TYPED"] = str(sum(1 for x in fns if x[2] == "typed"))
    f["API_TESTED"] = str(sum(1 for x in fns if x[2] == "typed" and "tested" in x[3:]))
    verdicts = {}
    for l in open(os.path.join(locks, "rusqlite-api.txt")):
        m = re.match(r"^(\S+) (pass|fail|n/a)", l)
        if m:
            verdicts[m.group(1)] = m.group(2)
    passed = [n for n, s in verdicts.items() if s == "pass"]
    failed = sorted(n for n, s in verdicts.items() if s == "fail")
    f["RUSQLITE_PASS"] = str(len(passed))
    f["RUSQLITE_APPLICABLE"] = str(len(passed) + len(failed))
    f["RUSQLITE_FAILS"] = words(failed)
    return f


def fill(template, out, extra):
    f = facts()
    f.update(extra)
    text = open(template).read()
    text = re.sub(r"\A<!--.*?-->\n*", "", text, flags=re.S)
    text = re.sub(r"@([A-Z0-9_]+)@", lambda m: f[m.group(1)] if m.group(1) in f else m.group(0), text)
    left = sorted(set(re.findall(r"@([A-Z0-9_]+)@", text)))
    if left:
        sys.exit(f"sqlite_repo.py: {template}: no value for {', '.join(left)}")
    with open(out, "w") as o:
        o.write(text)


def head(path):
    return subprocess.run(["git", "-C", path, "rev-parse", "HEAD"], stdout=subprocess.PIPE, check=True,
                          text=True).stdout.strip()


def copy(src, dst, names):
    """The files and folders `names` of src, into dst."""
    os.makedirs(dst, exist_ok=True)
    for n in names:
        s = os.path.join(src, n)
        if os.path.isdir(s):
            shutil.copytree(s, os.path.join(dst, n))
        elif os.path.isfile(s):
            shutil.copy(s, os.path.join(dst, n))
        else:
            sys.exit(f"sqlite_repo.py: no {s}")


def assemble(safe_out, out, previous=None):
    if os.path.isdir(out):
        shutil.rmtree(out)
    os.makedirs(out)
    # the safe crates as tools/sqlite_crate.sh made them, side by side: the
    # engine self-contained with its runtime folded into src/crt/, rusqlite's
    # API depending on it by path (and exact version: Cargo keeps the
    # version when it publishes)
    for safe_pkg in SAFE_DEPS:
        copy(os.path.join(safe_out, safe_pkg), os.path.join(out, safe_pkg),
             ["Cargo.toml", "README.md", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE-SQLITE", "src", "tests", "examples"])
        text = open(os.path.join(out, safe_pkg, "Cargo.toml")).read()
        paths = re.findall(r'^(.*)\bpath\s*=.*$', text, re.M)
        allowed = [] if safe_pkg == "ox-sqlite" else ['ox-sqlite = { version = "=']
        if len(paths) != len(allowed) or not all(p.startswith(a) for p, a in zip(paths, allowed)) or \
                (allowed and 'path = "../ox-sqlite" }' not in text):
            sys.exit(f"sqlite_repo.py: {safe_pkg}'s manifest: path dependencies {paths}")
        # the operating system through nix and jiff, not libc (F-OS); nothing
        # but the allowed dependencies (F-NOUNSAFE)
        err = check_deps(safe_pkg, text)
        if err:
            sys.exit(f"sqlite_repo.py: {err}")
    # the root: README, licences, SQLite's notice, git's settings
    llvm = os.environ.get("LLVM_SRC") or sys.exit("sqlite_repo.py: LLVM_SRC (tools/env.sh)")
    fill(os.path.join(ROOT, "docs", "repo", "README.md"), os.path.join(out, "README.md"),
         {"CPP2RS_COMMIT": head(ROOT), "LLVM_BRANCH_COMMIT": head(llvm)})
    for n in ("LICENSE-MIT", "LICENSE-APACHE"):
        shutil.copy(os.path.join(ROOT, n), os.path.join(out, n))
    # (SQLite's notice, as ox-sqlite carries it)
    shutil.copy(os.path.join(safe_out, "ox-sqlite", "NOTICE-SQLITE"), os.path.join(out, "NOTICE-SQLITE"))
    with open(os.path.join(out, ".gitattributes"), "w") as f:
        f.write("# generated by cpp2rs (tools/sqlite_repo.sh): the translations are collapsed in diffs\n"
                "ox-sqlite/src/** linguist-generated\nox-rusqlite/src/** linguist-generated\n"
                "gates/translations/** linguist-generated -diff\ngates/data/** binary\n")
    with open(os.path.join(out, ".gitignore"), "w") as f:
        f.write("# generated by cpp2rs (tools/sqlite_repo.sh)\ntarget/\nCargo.lock\ngates/build/\n")
    # the CI (S-CRATECI): each crate's tests and examples, and the gates,
    # from the repository's own gates/
    os.makedirs(os.path.join(out, ".github", "workflows"))
    # the gates (G-TWOPHASE...): everything the full gates need without the
    # translator (tools/gates_tree.sh, REPO_GATES_TREE)
    if os.environ.get("REPO_GATES_TREE"):
        shutil.copytree(os.environ["REPO_GATES_TREE"], os.path.join(out, "gates"), symlinks=True)
    fill(os.path.join(ROOT, "docs", "repo", "ci.yml"), os.path.join(out, ".github", "workflows", "ci.yml"), {})
    # the changelog: this tree against the previous one (the last of all)
    import sqlite_changelog
    text = sqlite_changelog.changelog(previous if previous and os.path.isdir(previous) else None, out, ROOT, llvm)
    with open(os.path.join(out, "CHANGELOG.md"), "w") as f:
        f.write(text)
    err = check_public(out, [ROOT, llvm, os.environ.get("WORK", ""), os.environ.get("LLVM_BUILD", ""),
                             os.path.expanduser("~")])
    if err:
        sys.exit(f"sqlite_repo.py: {err}")


def check_public(tree, paths):
    """An error message if the public tree names a private repository (a
    link to the owner's GitHub other than REPO_URL) or a path of the machine
    that made it (S-PUBREPO); None if it does not."""
    owner = REPO_URL.rsplit("/", 1)[0] + "/"
    link = re.compile(re.escape(owner).encode() + rb"[\w.-]+")
    paths = [p.rstrip("/").encode() + b"/" for p in paths if p and p != "/"]
    bad = []
    for d, dirs, files in os.walk(tree):
        dirs[:] = [x for x in dirs if x not in (".git", "target")]
        for n in files:
            f = os.path.join(d, n)
            b = open(f, "rb").read()
            for m in link.finditer(b):
                if m.group(0).decode() != REPO_URL:
                    bad.append(f"{os.path.relpath(f, tree)} links to {m.group(0).decode()}")
            for p in paths:
                if p in b:
                    bad.append(f"{os.path.relpath(f, tree)} names the path {p.decode()}")
    return "; ".join(sorted(set(bad))[:10]) if bad else None


def required_checks():
    """The names of the CI's jobs that must pass (see the docstring)."""
    import tempfile
    import yaml
    with tempfile.NamedTemporaryFile("r", suffix=".yml") as t:
        fill(os.path.join(ROOT, "docs", "repo", "ci.yml"), t.name, {})
        ci = yaml.safe_load(open(t.name))
    if "ci" in ci["jobs"]:
        # (the job that passes when every other may-not-fail job passed: the
        # one required check; the others are checked to be in its needs)
        need = set(ci["jobs"]["ci"]["needs"])
        left = sorted(k for k, j in ci["jobs"].items() if k != "ci" and not j.get("continue-on-error") and k not in need)
        if left:
            sys.exit(f"sqlite_repo.py: ci.yml: job ci does not wait for {left}")
        return [ci["jobs"]["ci"]["name"]]
    out = []
    for key, job in ci["jobs"].items():
        if job.get("continue-on-error"):
            continue
        name = job.get("name", key)
        matrix = job.get("strategy", {}).get("matrix", {})
        names = [name]
        for k, values in matrix.items():
            names = [n.replace("${{ matrix.%s }}" % k, str(v)) for n in names for v in values]
        if any("${{" in n for n in names):
            sys.exit(f"sqlite_repo.py: the job {key}'s name is not known before it runs: {names}")
        out += names
    return out


RULESET = "main: pull requests with green CI"


def settings():
    import json
    repo = REPO_URL.removeprefix("https://github.com/")

    def gh(*args, body=None):
        # (GitHub answered a repository's settings with 500 for a few
        # minutes after the repository was made: tried again, ten times)
        for attempt in range(10):
            r = subprocess.run(["gh", "api", *args] + (["--input", "-"] if body is not None else []),
                               input=json.dumps(body) if body is not None else None,
                               stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            if r.returncode == 0:
                return json.loads(r.stdout) if r.stdout.strip() else None
            print(f"gh api {' '.join(args)}: {r.stderr.strip()}; again in 60 s", file=sys.stderr)
            time.sleep(60)
        sys.exit(f"sqlite_repo.py: gh api {' '.join(args)} failed ten times")

    gh("-X", "PATCH", f"repos/{repo}", body={
        "allow_squash_merge": True, "allow_merge_commit": False, "allow_rebase_merge": False,
        "allow_auto_merge": True, "delete_branch_on_merge": True,
        "squash_merge_commit_title": "PR_TITLE", "squash_merge_commit_message": "PR_BODY"})
    actions = 15368     # (GitHub Actions' app: only its checks count)
    ruleset = {
        "name": RULESET, "target": "branch", "enforcement": "active", "bypass_actors": [],
        "conditions": {"ref_name": {"include": ["~DEFAULT_BRANCH"], "exclude": []}},
        "rules": [
            {"type": "deletion"},
            {"type": "non_fast_forward"},
            {"type": "pull_request", "parameters": {
                "required_approving_review_count": 0, "dismiss_stale_reviews_on_push": False,
                "require_code_owner_review": False, "require_last_push_approval": False,
                "required_review_thread_resolution": False, "allowed_merge_methods": ["squash"],
                # (the commits' author, cpp2rs@localhost, is no GitHub user)
                "require_extra_approval_for_unattributed_changes": False}},
            {"type": "required_status_checks", "parameters": {
                "strict_required_status_checks_policy": False, "do_not_enforce_on_create": False,
                "required_status_checks": [{"context": c, "integration_id": actions} for c in required_checks()]}},
        ]}
    old = [r["id"] for r in gh(f"repos/{repo}/rulesets") or [] if r["name"] == RULESET]
    if old:
        gh("-X", "PUT", f"repos/{repo}/rulesets/{old[0]}", body=ruleset)
    else:
        gh("-X", "POST", f"repos/{repo}/rulesets", body=ruleset)
    print(f"{repo}: squash merges, auto-merge; ruleset {RULESET!r} requires {', '.join(required_checks())}")


def main():
    if len(sys.argv) == 2 and sys.argv[1] == "required-checks":
        print("\n".join(required_checks()))
    elif len(sys.argv) == 2 and sys.argv[1] == "settings":
        settings()
    elif len(sys.argv) >= 4 and sys.argv[1] == "fill":
        extra = dict(a.split("=", 1) for a in sys.argv[4:])
        fill(sys.argv[2], sys.argv[3], extra)
    elif len(sys.argv) in (4, 5) and sys.argv[1] == "assemble":
        assemble(*sys.argv[2:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
