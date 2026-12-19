# Changelog

What changed in each version of this repository. Every version is a
translation of one SQLite release by one version of the translator,
cpp2rs. This file is generated: each entry compares a version with the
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

- Made with cpp2rs `511e17f570`, translator `89e5bb400a` (the previous version: cpp2rs `a77d71ec66`, translator `89e5bb400a`).
- Changes in cpp2rs:
  - Research: where the translation's time goes against C
  - Backlog: S-PTRORD and S-STALE, the code audit's open faults (phase 2)
  - Research: ox-sqlite against SQLite's C and the Rust rewrites
  - Research: successful language translators and a direction for cpp2rs
  - Research: the comparison states ox-sqlite's two open safety faults
  - S-PTRORD: a pointer before an object compares below it, as in C
  - S-STALE: a freed statement's or blob's handle is caught

## 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07), translated again by a newer translator.

### ox-sqlite

- No change to its C API (`capi`).

### ox-rusqlite

- rusqlite's own tests: 312 of the 312 that apply pass.

### Translator

- Made with cpp2rs `a77d71ec66`, translator `89e5bb400a` (the previous version: cpp2rs `e4170c61ee`, translator `89e5bb400a`).
- Changes in cpp2rs:
  - R-REPO: the ox-sqlite repository made anew

## 0.1.0+sqlite.3.55.0

**SQLite 3.55.0** (released 2026-12-07). The first version of this repository, made with cpp2rs `e4170c61ee`, translator `89e5bb400a`.
