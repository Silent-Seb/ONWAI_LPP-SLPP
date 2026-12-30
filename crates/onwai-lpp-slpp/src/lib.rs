//! LPP (TS 37.355) and SLPP (TS 38.355): decode and encode.
//!
//! ```
//! use onwai_lpp_slpp::lpp;
//!
//! // LPP-Message: transaction 1 of the location server, request capabilities
//! let bytes = [0x90, 0x02, 0x00, 0x00];
//! let msg = lpp::decode(&bytes)?;
//! assert_eq!(msg.transaction_id.as_ref().map(|t| t.transaction_number), Some(1));
//! assert_eq!(lpp::encode(&msg)?, bytes);
//! # Ok::<(), onwai_lpp_slpp::Fault>(())
//! ```
//!
//! [`lpp::check`] and [`slpp::check`] report what the encoding rules cannot express: header rules and presence
//! conditions that can be decided from one message. `error_reply` builds the Error message of clause 5.4.3.
//!
//! A decoding error names the field it happened in ([`Fault`]). What a later version of a specification adds is kept in the
//! value (`unknown_extensions`, `Unrecognized`) and written back by `encode`.
//!
//! In SLPP the content of the positioning methods travels inside `OCTET STRING`s; the generated types have a `*_contents`
//! method for each, such as `RequestCapabilitiesIEs::sl_rtt_request_capabilities_contents`.
#![forbid(unsafe_code)]

mod check;
mod segmentation;

pub use uper::{BitString, Codec, Error, Extensions, Fault, Finding, Segment, Severity};

/// The entry points of one protocol.
macro_rules! protocol {
    ($message:ident) => {
        /// Decode one message; only its padding may follow it.
        pub fn decode(data: &[u8]) -> Result<$message, Fault> {
            $message::from_uper(data)
        }

        /// As [`decode`], also giving the places where something of a later version was received.
        pub fn decode_noting(data: &[u8]) -> Result<($message, Vec<Vec<Segment>>), Fault> {
            $message::from_uper_noting(data)
        }

        /// Encode one message.
        pub fn encode(message: &$message) -> Result<Vec<u8>, Fault> {
            message.to_uper()
        }
    };
}

/// LPP, TS 37.355: the message is `LPP-Message`. The broadcast assistance data types are here too.
pub mod lpp {
    pub use lpp_types::*;
    use uper::{Codec, Fault, Segment};

    pub use crate::check::lpp::{check, check_value, error_reply};
    pub use crate::segmentation::{
        Progress, SegmentError, SegmentationInfo, mark_segments, progress, segmentation_info,
    };

    protocol!(LPPMessage);
}

/// SLPP, TS 38.355: the message is `SLPP-Message`.
pub mod slpp {
    pub use slpp_types::*;
    use uper::{Codec, Fault, Segment};

    pub use crate::check::slpp::{check, check_value, error_reply};

    protocol!(SLPPMessage);
}
