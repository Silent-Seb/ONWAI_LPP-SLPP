//! Checks beyond the encoding: what a decoded message can still have wrong.

use uper::{Codec, Fault, Finding, Findings, Rule, Segment, Severity, Writer};

pub(crate) mod lpp;
pub(crate) mod slpp;

/// Encode `message` with `rule` looking on, and note what of a later version it holds.
fn run<T: Codec>(message: &T, rule: Rule) -> Result<Vec<Finding>, Fault> {
    let mut w = Writer::inspecting(rule);
    if let Err(error) = message.encode(&mut w) {
        // the writer keeps the path only inside the crate that owns it
        return Err(message.to_uper().err().unwrap_or(Fault {
            error,
            path: Vec::new(),
        }));
    }
    let mut findings = w.take_findings();
    let (_, unknown) = T::from_uper_noting(&w.finish())?;
    findings.extend(unknown.into_iter().map(|path| Finding {
        severity: Severity::Info,
        clause: "6.1",
        path,
        text: "of a later version; not interpreted".to_owned(),
    }));
    Ok(findings)
}

/// The component `name` of the value the rule was called with.
fn field(name: &'static str) -> [Segment; 1] {
    [Segment::Field(name)]
}

/// A presence condition "present if and only if `required`".
fn exactly_if(
    f: &mut Findings<'_>,
    clause: &'static str,
    name: &'static str,
    present: bool,
    required: bool,
    when: &str,
) {
    if present != required {
        let text = if required {
            format!("must be present {when}")
        } else {
            format!("may only be present {when}")
        };
        f.add(Severity::Error, clause, &field(name), text);
    }
}

/// A presence condition "not present unless `allowed`".
fn only_if(
    f: &mut Findings<'_>,
    clause: &'static str,
    name: &'static str,
    present: bool,
    allowed: bool,
    when: &str,
) {
    if present && !allowed {
        f.add(
            Severity::Error,
            clause,
            &field(name),
            format!("may only be present {when}"),
        );
    }
}

/// A presence condition "mandatory if `required`".
fn needed_if(
    f: &mut Findings<'_>,
    clause: &'static str,
    name: &'static str,
    present: bool,
    required: bool,
    when: &str,
) {
    if required && !present {
        f.add(
            Severity::Error,
            clause,
            &field(name),
            format!("must be present {when}"),
        );
    }
}

/// What the header of either protocol has.
struct Header {
    transaction_id: bool,
    end_transaction: bool,
    sequence_number: bool,
    ack_requested: Option<bool>,
    ack_indicator: bool,
    body: bool,
    error_body: bool,
}

/// The rules of the header fields: TS 37.355 and TS 38.355, field descriptions of the message and clause 4.3.3.
fn header(h: &Header, f: &mut Findings<'_>) {
    const FIELDS: &str = "6.2";
    let ack_requested = h.ack_requested == Some(true);
    if !h.body {
        if h.transaction_id {
            f.add(
                Severity::Warning,
                FIELDS,
                &field("transactionID"),
                "is omitted when there is no message body; a receiver ignores it",
            );
        }
        if h.sequence_number {
            f.add(
                Severity::Error,
                FIELDS,
                &field("sequenceNumber"),
                "shall be omitted when there is no message body",
            );
        }
        if h.end_transaction {
            f.add(
                Severity::Warning,
                FIELDS,
                &field("endTransaction"),
                "is set in a message without body",
            );
        }
        if !h.ack_indicator && !ack_requested {
            f.add(
                Severity::Warning,
                FIELDS,
                &[],
                "has neither a message body nor an acknowledgement",
            );
        }
    } else if !h.transaction_id && !h.error_body {
        f.add(
            Severity::Warning,
            FIELDS,
            &field("transactionID"),
            "is missing from a message with a body",
        );
    }
    if ack_requested {
        needed_if(
            f,
            "4.3.3.1",
            "sequenceNumber",
            h.sequence_number,
            true,
            "when an acknowledgement is requested",
        );
        if !h.body {
            f.add(
                Severity::Error,
                "4.3.3.1",
                &field("acknowledgement"),
                "an acknowledgement is requested for a message without body",
            );
        }
    }
}

/// The fields a `CHOICE` or `SEQUENCE` of a later version hides.
fn ignored(f: &mut Findings<'_>, name: &'static str, what: &str) {
    f.add(Severity::Warning, "6.1", &field(name), what.to_owned());
}
