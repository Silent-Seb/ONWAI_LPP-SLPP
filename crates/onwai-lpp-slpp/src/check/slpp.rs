//! SLPP, TS 38.355.

use std::any::Any;

use slpp_types::*;
use uper::{Codec, Fault, Finding, Findings, Reader, Segment, Severity, Size};

use super::{Header, header, ignored, run};

/// Check one message: header rules, the contents of its octet strings, and the presence conditions that can be decided
/// from the message alone.
///
/// The error is that of encoding, for a value built with something out of range.
pub fn check(message: &SLPPMessage) -> Result<Vec<Finding>, Fault> {
    run(message, rule)
}

/// As [`check`], for a value that is not a whole message, such as an information element sent on its own.
pub fn check_value<T: Codec>(value: &T) -> Result<Vec<Finding>, Fault> {
    run(value, rule)
}

/// The Error message that clause 5.4.3 asks for in answer to `data`: `None` if `data` decodes, or if it can be told that it
/// is an Error or Abort message.
///
/// `sessionID` is echoed if it could be read; drop it where PC5-U is not the transport. What depends on the state of a
/// procedure (duplicates, a message type that is not expected) is left to the caller.
pub fn error_reply(data: &[u8]) -> Option<SLPPMessage> {
    let fault = SLPPMessage::from_uper(data).err()?;
    let seen = salvage(data);
    if seen.error_or_abort {
        return None;
    }
    let error_cause = match fault.path.first() {
        Some(Segment::Field("slpp-MessageBody")) => CommonIEsErrorErrorCause::SlppMessageBodyError,
        Some(_) => CommonIEsErrorErrorCause::SlppMessageHeaderError,
        None => CommonIEsErrorErrorCause::Undefined,
    };
    Some(SLPPMessage {
        application_layer_id: None,
        transaction_id: seen.transaction_id,
        end_transaction: true,
        sequence_number: None,
        session_id: seen.session_id,
        acknowledgement: None,
        slpp_message_body: Some(SLPPMessageBody::C1(SLPPMessageBodyC1::Error(
            Error::CriticalExtensions(ErrorCriticalExtensions::Error(ErrorIEs {
                common_ies_error: Some(CommonIEsError { error_cause }),
                late_non_critical_extension: None,
                non_critical_extension: None,
            })),
        ))),
        non_critical_extension: None,
    })
}

#[derive(Default)]
struct Seen {
    transaction_id: Option<u8>,
    session_id: Option<Vec<u8>>,
    error_or_abort: bool,
}

/// What can be read of the header of a message that does not decode.
fn salvage(data: &[u8]) -> Seen {
    let mut seen = Seen::default();
    // stops at the first thing that does not decode
    let _ = (|| -> uper::Result<()> {
        let r = &mut Reader::new(data);
        let mut has = [false; 7];
        for bit in &mut has {
            *bit = r.bit()?;
        }
        if has[0] {
            r.octet_string(Size::ANY)?;
        }
        if has[1] {
            seen.transaction_id = u8::try_from(r.constrained(0, 255)?).ok();
        }
        r.bit()?;
        if has[2] {
            r.constrained(0, 255)?;
        }
        if has[3] {
            seen.session_id = Some(r.octet_string(Size::fixed(6))?);
        }
        if has[4] {
            Acknowledgement::decode(r)?;
        }
        // slpp-MessageBody: c1, then abort or error among its sixteen
        if has[5] && !r.bit()? {
            seen.error_or_abort = matches!(r.bits(4)?, 6 | 7);
        }
        Ok(())
    })();
    seen
}

fn rule(value: &dyn Any, f: &mut Findings<'_>) {
    macro_rules! on {
        ($($ty:ty => $check:expr,)*) => {
            $(if let Some(v) = value.downcast_ref::<$ty>() {
                return $check(v, f);
            })*
        };
    }
    on! {
        SLPPMessage => message,
        SLAoASignalMeasurementInformation => aoa,
        SLRTTSignalMeasurementInformation => rtt,
        SLTDOASignalMeasurementInformation => tdoa,
    }
}

fn message(v: &SLPPMessage, f: &mut Findings<'_>) {
    let error_body = matches!(
        v.slpp_message_body,
        Some(SLPPMessageBody::C1(SLPPMessageBodyC1::Error(_)))
    );
    header(
        &Header {
            transaction_id: v.transaction_id.is_some(),
            end_transaction: v.end_transaction,
            sequence_number: v.sequence_number.is_some(),
            ack_requested: v.acknowledgement.as_ref().map(|a| a.ack_requested),
            ack_indicator: v
                .acknowledgement
                .as_ref()
                .is_some_and(|a| a.ack_indicator.is_some()),
            body: v.slpp_message_body.is_some(),
            error_body,
        },
        f,
    );
    match &v.slpp_message_body {
        Some(SLPPMessageBody::MessageClassExtension(_)) => ignored(
            f,
            "slpp-MessageBody",
            "messageClassExtension: no message of this version",
        ),
        Some(SLPPMessageBody::C1(
            SLPPMessageBodyC1::Spare8
            | SLPPMessageBodyC1::Spare7
            | SLPPMessageBodyC1::Spare6
            | SLPPMessageBodyC1::Spare5
            | SLPPMessageBodyC1::Spare4
            | SLPPMessageBodyC1::Spare3
            | SLPPMessageBodyC1::Spare2
            | SLPPMessageBodyC1::Spare1,
        )) => ignored(f, "slpp-MessageBody", "a spare message type"),
        _ => {}
    }
}

/// Fields that the first element of each list of one ARP has, and no other: `(name, present)` per element.
fn first_element<const N: usize>(
    f: &mut Findings<'_>,
    clause: &'static str,
    list: &'static str,
    lists: impl Iterator<Item = Vec<[(&'static str, bool); N]>>,
) {
    for (i, elements) in lists.enumerate() {
        for (j, fields) in elements.into_iter().enumerate() {
            for (name, present) in fields {
                if present != (j == 0) {
                    let text = if j == 0 {
                        "must be present in the first element"
                    } else {
                        "may only be present in the first element"
                    };
                    let at = [
                        Segment::Field(list),
                        Segment::Item(i),
                        Segment::Item(j),
                        Segment::Field(name),
                    ];
                    f.add(Severity::Error, clause, &at, text);
                }
            }
        }
    }
}

fn aoa(v: &SLAoASignalMeasurementInformation, f: &mut Findings<'_>) {
    first_element(
        f,
        "6.7",
        "sl-AoA-MeasList",
        v.sl_aoa_meas_list.iter().map(|l| {
            l.iter()
                .map(|e| {
                    [
                        ("applicationLayerID", e.application_layer_id.is_some()),
                        ("sl-LCS-GCS-Translation", e.sl_lcs_gcs_translation.is_some()),
                    ]
                })
                .collect()
        }),
    );
}

fn rtt(v: &SLRTTSignalMeasurementInformation, f: &mut Findings<'_>) {
    first_element(
        f,
        "6.8",
        "sl-RTT-MeasList",
        v.sl_rtt_meas_list.iter().map(|l| {
            l.iter()
                .map(|e| [("applicationLayerID", e.application_layer_id.is_some())])
                .collect()
        }),
    );
}

fn tdoa(v: &SLTDOASignalMeasurementInformation, f: &mut Findings<'_>) {
    first_element(
        f,
        "6.9",
        "sl-TDOA-MeasList",
        v.sl_tdoa_meas_list.iter().map(|l| {
            l.iter()
                .map(|e| [("applicationLayerID", e.application_layer_id.is_some())])
                .collect()
        }),
    );
}
