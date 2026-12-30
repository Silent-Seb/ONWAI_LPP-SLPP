//! Looking at a value while it is encoded: a [`Rule`] sees every `SEQUENCE` and reports what the encoding rules cannot
//! express, such as a presence condition. The path to each finding comes from the encoder.

use std::any::Any;
use std::fmt;

use crate::{Codec, Segment, Writer};

/// How much a [`Finding`] matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Nothing is wrong; worth knowing.
    Info,
    /// The receiver ignores it, or it is unusual.
    Warning,
    /// A rule of the specification is broken.
    Error,
}

/// One thing a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub severity: Severity,
    /// The clause of the protocol specification.
    pub clause: &'static str,
    /// Where, from the outermost value.
    pub path: Vec<Segment>,
    pub text: String,
}

/// `error 5.4.3 at a.b[0]: text`
impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        write!(f, "{severity} {}", self.clause)?;
        if !self.path.is_empty() {
            f.write_str(" at ")?;
            crate::codec::write_path(f, &self.path)?;
        }
        write!(f, ": {}", self.text)
    }
}

/// Called with each `SEQUENCE` before it is encoded; `value` is the generated struct.
pub type Rule = fn(value: &dyn Any, findings: &mut Findings<'_>);

/// Where a [`Rule`] reports, at the value it was called with.
#[derive(Debug)]
pub struct Findings<'w> {
    path: &'w [Segment],
    found: &'w mut Vec<Finding>,
}

impl Findings<'_> {
    /// Report something at `below`, relative to the value.
    pub fn add(
        &mut self,
        severity: Severity,
        clause: &'static str,
        below: &[Segment],
        text: impl Into<String>,
    ) {
        // hostile input can repeat a fault without end; the first ones are enough
        if self.found.len() < MAX_FINDINGS {
            self.found.push(Finding {
                severity,
                clause,
                path: [self.path, below].concat(),
                text: text.into(),
            });
        }
    }
}

const MAX_FINDINGS: usize = 256;

#[derive(Debug, Clone)]
pub(crate) struct Inspection {
    rule: Rule,
    found: Vec<Finding>,
}

impl Writer {
    /// A writer that shows every `SEQUENCE` it encodes to `rule`.
    pub fn inspecting(rule: Rule) -> Self {
        let mut w = Self::new();
        w.inspection = Some(Inspection {
            rule,
            found: Vec::new(),
        });
        w
    }

    /// What has been found so far.
    pub fn take_findings(&mut self) -> Vec<Finding> {
        self.inspection
            .as_mut()
            .map(|i| std::mem::take(&mut i.found))
            .unwrap_or_default()
    }

    /// Show a value to the rule, if there is one. Generated code calls this for each `SEQUENCE`.
    pub fn visit(&mut self, value: &dyn Any) {
        if let Some(i) = &mut self.inspection {
            let mut findings = Findings {
                path: &self.path,
                found: &mut i.found,
            };
            (i.rule)(value, &mut findings);
        }
    }

    /// Look into the `T` carried in the `OCTET STRING` component `name`. Generated code calls this; nothing is written.
    /// A content that does not decode is an error of `clause`.
    pub fn contained<T: Codec>(&mut self, name: &'static str, clause: &'static str, octets: &[u8]) {
        let Some(inspection) = self.inspection.take() else {
            return;
        };
        let mut inner = Self::new();
        inner.path = self.path.clone();
        inner.path.push(Segment::Field(name));
        inner.inspection = Some(inspection);
        let base = inner.path.clone();
        match T::from_uper_noting(octets) {
            Ok((value, unknown)) => {
                for place in unknown {
                    inner.report(
                        Severity::Info,
                        clause,
                        [base.clone(), place].concat(),
                        "of a later version; not interpreted",
                    );
                }
                // it was just decoded, so it encodes
                if let Err(error) = value.encode(&mut inner) {
                    inner.report(Severity::Error, clause, base, error.to_string());
                }
            }
            Err(fault) => inner.report(
                Severity::Error,
                clause,
                [base, fault.path].concat(),
                format!("the content does not decode: {}", fault.error),
            ),
        }
        self.inspection = inner.inspection;
    }

    fn report(
        &mut self,
        severity: Severity,
        clause: &'static str,
        path: Vec<Segment>,
        text: impl Into<String>,
    ) {
        if let Some(i) = &mut self.inspection {
            let mut findings = Findings {
                path: &[],
                found: &mut i.found,
            };
            findings.add(severity, clause, &path, text);
        }
    }
}
