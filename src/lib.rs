//! SoftReed: lexer -> parser -> type checker -> typed tree (HIR) -> bytecode -> VM.
pub mod ast;
pub mod check;
pub mod codegen;
pub mod debug;
pub mod diag;
pub mod driver;
pub mod exhaustive;
pub mod fmt;
pub mod habits;
pub mod hir;
pub mod json;
pub mod lexer;
pub mod lint;
pub mod memory;
pub mod natives;
#[cfg(feature = "native")]
pub mod package;
pub mod parser;
pub mod repl;
#[cfg(feature = "native")]
pub mod server;
pub mod system;
pub mod task;
pub mod types;
pub mod value;
pub mod vm;
pub mod web;

/// The language and command name live here so a rebrand is a small change.
pub const LANG: &str = "SoftReed";
pub const EXT: &str = "reed";
