//! Turns the ASN.1 of TS 37.355 and TS 38.355 into Rust: [`spec`] extracts the modules from the Word documents, [`Family`]
//! parses them.
#![forbid(unsafe_code)]

pub mod emit;
mod family;
mod lex;
pub mod model;
mod names;
mod parse;
pub mod sample;
pub mod spec;

pub use family::{Family, members};
pub use parse::parse_module;
