# Changelog

What changed in each version of this repository. Every version is a
translation of one SQLite release by one version of the translator,
oxlift. This file is generated: each entry compares a version with the
one before it.

The crates' versions name the SQLite they hold: `0.1.0+sqlite.3.55.0` is
SQLite 3.55.0.

## 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

### ox-sqlite

- No change to its C API (`capi`).

### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

### Translator

- Made with oxlift `0cde01fc11`, translator `6392f0c09d` (the previous version: oxlift).
- Changes in the translator:
  - cir-rust: Level 1 of a library without tables or an allocator; the rules in libs/
  - oxlift: the branch's files, identifiers and flags renamed from cpp2rs
  - oxlift: the branch's README names the project oxlift

## 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07). The first version of this repository, made with oxlift.
