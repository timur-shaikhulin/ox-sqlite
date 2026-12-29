# How this repository changes

- **`crates/` and `platform/` are never edited here.** They are the
  translation that `oxlift.toml` names, made by
  [oxlift](https://github.com/timur-shaikhulin/oxlift), and CI translates
  again and fails if they differ by a byte. A bug of the crates is
  reported as an issue here and fixed in oxlift; the fix arrives with the
  next translation.
- **`reports/` is written by the pipeline** that changes `crates/`.
- **`README.md`, `docs/` and `examples/` are written by hand.** A pull
  request that touches only them runs their own checks (links, the
  examples built and run, the READMEs' code blocks as tests) and merges
  in minutes.
- **Links and images in `README.md` and `docs/ox-rusqlite.md` are full
  addresses** on `main`, unless they stay on the page. The two are also the
  crates' pages on crates.io, where a relative link leads nowhere.
- **Into `main`** by pull request only, merged when the check `CI passed`
  is green. The factory's pull requests (a newer oxlift, a newer SQLite)
  merge by themselves; others are merged by the owner.
- **A release** is its own pull request, "Release X.Y.Z", kept up to date
  after every merge. Merging it is the release; publishing waits for the
  owner's approval. It cannot merge while an issue labelled
  `likelihood:high` is open, nor before
  [ox-sqlite-qa](https://github.com/timur-shaikhulin/ox-sqlite-qa) has
  passed on the commit it releases.
- **Issues**: a program that does not work after moving from rusqlite has a
  [form](../.github/ISSUE_TEMPLATE/moving-from-rusqlite.yml); everything else is
  a blank issue. A bug has a `likelihood` label (how likely a user is to
  meet it). A bug nothing happens to for 14 days (3 with
  `likelihood:high`) is labelled `needs-decision`. What the owner decides
  not to fix is closed as `known-limitation` and listed in [limitations.md](limitations.md); the
  README names the main ones in short.
