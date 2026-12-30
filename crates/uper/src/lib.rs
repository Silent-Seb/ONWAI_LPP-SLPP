//! Unaligned PER, BASIC-PER UNALIGNED variant of Rec. ITU-T X.691 (02/2021). Clause numbers in this crate are of that edition.
//!
//! [`Writer`] and [`Reader`] carry the encoding rules as methods. Composite types are built from them by the caller:
//!
//! - `BOOLEAN` is [`Writer::bit`], `NULL` is nothing;
//! - a `SEQUENCE` is its extension bit, one bit per `OPTIONAL` or `DEFAULT` root component, the components, then (if the
//!   extension bit is set) [`Writer::extension_bitmap`] and one [`Writer::open_type`] per addition present (clause 19);
//! - `CHOICE` and `ENUMERATED` use [`Writer::index`], and a `CHOICE` extension alternative is an open type (clauses 14, 23);
//! - `SEQUENCE OF`, `OCTET STRING`, `BIT STRING` and character strings use a [`Size`].
//!
//! Decoding accepts hostile input without panicking, and the methods that return data allocate in proportion to the input
//! (a string whose characters take no bits is capped at 64K). A caller of [`Reader::counted`] or [`Reader::sized`] whose items
//! can take no bits must bound their number itself.
//!
//! Forms that a conforming sender does not produce, such as a number with leading zero octets, are accepted; encoding the
//! value again gives the canonical form.
#![forbid(unsafe_code)]

mod codec;
mod inspect;
mod read;
#[cfg(feature = "serde")]
pub mod text;
mod types;
mod write;

pub use codec::{Codec, Extensions, Fault, Segment};
pub use inspect::{Finding, Findings, Rule, Severity};
pub use read::Reader;
pub use types::{Alphabet, BitString, Error, Index, Result, Size};
pub use write::Writer;

/// Length determinants below this bound are constrained whole numbers (11.9.4.1).
const K64: u64 = 0x1_0000;
/// The unit of fragmentation (11.9.3.8).
const K16: usize = 0x4000;

/// Number of bits of a constrained whole number whose range is `span + 1` (11.5.6).
fn width(span: u64) -> u32 {
    u64::BITS - span.leading_zeros()
}
