//! The READMEs as documentation, so that their code blocks are tests.
#![forbid(unsafe_code)]

#[doc = include_str!("../../../README.md")]
pub mod readme {}

#[doc = include_str!("../../ox-rusqlite.md")]
pub mod ox_rusqlite_readme {}
