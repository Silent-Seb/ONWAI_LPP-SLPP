//! Turns the ASN.1 of TS 37.355 and TS 38.355 into Rust: [`spec`] extracts the modules from the Word documents, [`Family`]
//! parses them.
#![forbid(unsafe_code)]

mod family;
mod lex;
pub mod model;
mod parse;
pub mod spec;

pub use family::{Family, members};
pub use parse::parse_module;
