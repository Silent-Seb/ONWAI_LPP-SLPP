//! LPP message segmentation, TS 37.355 4.3.5, without the state around it.
//!
//! The sender divides the content of a message body among several messages; which part goes where is its choice.
//! [`mark_segments`] sets `segmentationInfo` in them. The receiver keeps the messages of one session and transaction and
//! asks [`progress`] whether they are all there. The specification defines no way to merge them into one message: the
//! segments are processed as they are.
//!
//! Segmentation of broadcast assistance data (`AssistanceDataSIBelement`) is another mechanism and is not here.

use std::fmt;

use lpp_types::*;

pub use lpp_types::SegmentationInfoR14 as SegmentationInfo;

/// Why a list of messages is not a segmented message. `index` is the position in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SegmentError {
    /// The list is empty.
    Empty,
    /// The message has no body that can be segmented: not one of the five requests and responses in their known form.
    NotSegmentable { index: usize },
    /// The message has no `segmentationInfo`.
    NoMark { index: usize },
    /// The message has another type than the first: 5.4.3 asks for an Error message and discarding all segments.
    OtherType { index: usize },
    /// The message belongs to another transaction than the first.
    OtherTransaction { index: usize },
    /// The message comes after the one that said no more are on the way.
    AfterLast { index: usize },
    /// The message type has no place for `segmentationInfo` without `CommonIEs`, whose other components are mandatory.
    NoCommonIes { index: usize },
    /// `earlyFixReport` is present, with which `segmentationInfo` shall not be included.
    EarlyFixReport { index: usize },
}

impl fmt::Display for SegmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (index, text) = match *self {
            Self::Empty => return f.write_str("no segments"),
            Self::NotSegmentable { index } => (index, "has no body that can be segmented"),
            Self::NoMark { index } => (index, "has no segmentationInfo"),
            Self::OtherType { index } => (index, "has another message type than the first"),
            Self::OtherTransaction { index } => (index, "belongs to another transaction"),
            Self::AfterLast { index } => (index, "follows the last segment"),
            Self::NoCommonIes { index } => (index, "needs its CommonIEs"),
            Self::EarlyFixReport { index } => (index, "has earlyFixReport"),
        };
        write!(f, "message {index} {text}")
    }
}

impl std::error::Error for SegmentError {}

/// Whether a list of segments is complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    MoreOnTheWay,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    ProvideCapabilities,
    RequestAssistanceData,
    ProvideAssistanceData,
    RequestLocationInformation,
    ProvideLocationInformation,
}

/// The `R9` form of the body `$body` holds, by reference or mutably as the match goes.
macro_rules! ies {
    ($body:expr, $variant:ident, $extensions:ident, $choice:ident, $r9:ident) => {
        match $body {
            LPPMessageBodyC1::$variant($variant {
                critical_extensions: $extensions::C1($choice::$r9(ies)),
            }) => Some(ies),
            _ => None,
        }
    };
}

/// The type of a body that can be segmented, and its mark.
fn mark_of(message: &LPPMessage) -> Option<(Kind, Option<SegmentationInfo>)> {
    let Some(LPPMessageBody::C1(body)) = &message.lpp_message_body else {
        return None;
    };
    macro_rules! read {
        ($kind:ident, $extensions:ident, $choice:ident, $r9:ident, $common:ident, $group:ident) => {
            if let Some(ies) = ies!(body, $kind, $extensions, $choice, $r9) {
                let group = ies.$common.as_ref().and_then(|c| c.$group.as_ref());
                return Some((Kind::$kind, group.and_then(|g| g.segmentation_info_r14)));
            }
        };
    }
    read!(
        ProvideCapabilities,
        ProvideCapabilitiesCriticalExtensions,
        ProvideCapabilitiesCriticalExtensionsC1,
        ProvideCapabilitiesR9,
        common_ies_provide_capabilities,
        group1
    );
    read!(
        RequestAssistanceData,
        RequestAssistanceDataCriticalExtensions,
        RequestAssistanceDataCriticalExtensionsC1,
        RequestAssistanceDataR9,
        common_ies_request_assistance_data,
        group1
    );
    read!(
        ProvideAssistanceData,
        ProvideAssistanceDataCriticalExtensions,
        ProvideAssistanceDataCriticalExtensionsC1,
        ProvideAssistanceDataR9,
        common_ies_provide_assistance_data,
        group1
    );
    read!(
        RequestLocationInformation,
        RequestLocationInformationCriticalExtensions,
        RequestLocationInformationCriticalExtensionsC1,
        RequestLocationInformationR9,
        common_ies_request_location_information,
        group2
    );
    read!(
        ProvideLocationInformation,
        ProvideLocationInformationCriticalExtensions,
        ProvideLocationInformationCriticalExtensionsC1,
        ProvideLocationInformationR9,
        common_ies_provide_location_information,
        group3
    );
    None
}

/// The `segmentationInfo` of a message, if it has one.
pub fn segmentation_info(message: &LPPMessage) -> Option<SegmentationInfo> {
    mark_of(message)?.1
}

/// Set `segmentationInfo` in the messages that together carry one body, in the order they are to be sent:
/// `moreMessagesOnTheWay` in all but the last, `noMoreMessages` in the last. Nothing is changed on an error.
pub fn mark_segments(messages: &mut [LPPMessage]) -> Result<(), SegmentError> {
    let mut marked = messages.to_vec();
    let count = marked.len();
    let mut first = None;
    for (index, message) in marked.iter_mut().enumerate() {
        let (kind, _) = mark_of(message).ok_or(SegmentError::NotSegmentable { index })?;
        if *first.get_or_insert(kind) != kind {
            return Err(SegmentError::OtherType { index });
        }
        let info = if index + 1 == count {
            SegmentationInfo::NoMoreMessages
        } else {
            SegmentationInfo::MoreMessagesOnTheWay
        };
        set(message, info, index)?;
    }
    if first.is_none() {
        return Err(SegmentError::Empty);
    }
    progress(&marked)?;
    messages.clone_from_slice(&marked);
    Ok(())
}

fn set(message: &mut LPPMessage, info: SegmentationInfo, index: usize) -> Result<(), SegmentError> {
    let Some(LPPMessageBody::C1(body)) = &mut message.lpp_message_body else {
        return Err(SegmentError::NotSegmentable { index });
    };
    let info = Some(info);
    if let Some(ies) = ies!(
        &mut *body,
        ProvideCapabilities,
        ProvideCapabilitiesCriticalExtensions,
        ProvideCapabilitiesCriticalExtensionsC1,
        ProvideCapabilitiesR9
    ) {
        let common = ies.common_ies_provide_capabilities.get_or_insert_with(|| {
            CommonIEsProvideCapabilities {
                group1: None,
                group2: None,
                unknown_extensions: Default::default(),
            }
        });
        common
            .group1
            .get_or_insert(CommonIEsProvideCapabilitiesGroup1 {
                segmentation_info_r14: None,
                lpp_message_segmentation_r14: None,
            })
            .segmentation_info_r14 = info;
    } else if let Some(ies) = ies!(
        &mut *body,
        RequestAssistanceData,
        RequestAssistanceDataCriticalExtensions,
        RequestAssistanceDataCriticalExtensionsC1,
        RequestAssistanceDataR9
    ) {
        let common = ies
            .common_ies_request_assistance_data
            .get_or_insert_with(|| CommonIEsRequestAssistanceData {
                primary_cell_id: None,
                group1: None,
                group2: None,
                unknown_extensions: Default::default(),
            });
        common.group1 = Some(CommonIEsRequestAssistanceDataGroup1 {
            segmentation_info_r14: info,
        });
    } else if let Some(ies) = ies!(
        &mut *body,
        ProvideAssistanceData,
        ProvideAssistanceDataCriticalExtensions,
        ProvideAssistanceDataCriticalExtensionsC1,
        ProvideAssistanceDataR9
    ) {
        let common = ies
            .common_ies_provide_assistance_data
            .get_or_insert_with(|| CommonIEsProvideAssistanceData {
                group1: None,
                group2: None,
                unknown_extensions: Default::default(),
            });
        common.group1 = Some(CommonIEsProvideAssistanceDataGroup1 {
            segmentation_info_r14: info,
        });
    } else if let Some(ies) = ies!(
        &mut *body,
        RequestLocationInformation,
        RequestLocationInformationCriticalExtensions,
        RequestLocationInformationCriticalExtensionsC1,
        RequestLocationInformationR9
    ) {
        let common = ies
            .common_ies_request_location_information
            .as_mut()
            .ok_or(SegmentError::NoCommonIes { index })?;
        common.group2 = Some(CommonIEsRequestLocationInformationGroup2 {
            segmentation_info_r14: info,
        });
    } else if let Some(ies) = ies!(
        &mut *body,
        ProvideLocationInformation,
        ProvideLocationInformationCriticalExtensions,
        ProvideLocationInformationCriticalExtensionsC1,
        ProvideLocationInformationR9
    ) {
        let common = ies
            .common_ies_provide_location_information
            .get_or_insert_with(|| CommonIEsProvideLocationInformation {
                location_estimate: None,
                velocity_estimate: None,
                location_error: None,
                group1: None,
                group2: None,
                group3: None,
                group4: None,
                unknown_extensions: Default::default(),
            });
        if common
            .group1
            .as_ref()
            .is_some_and(|g| g.early_fix_report_r12.is_some())
        {
            return Err(SegmentError::EarlyFixReport { index });
        }
        common.group3 = Some(CommonIEsProvideLocationInformationGroup3 {
            segmentation_info_r14: info,
        });
    } else {
        return Err(SegmentError::NotSegmentable { index });
    }
    Ok(())
}

/// Whether the messages received so far for one session and transaction, in order of arrival and without duplicates, are
/// the whole.
pub fn progress(segments: &[LPPMessage]) -> Result<Progress, SegmentError> {
    let Some(first) = segments.first() else {
        return Err(SegmentError::Empty);
    };
    let mut kind = None;
    let mut last = None;
    for (index, message) in segments.iter().enumerate() {
        let (this, mark) = mark_of(message).ok_or(SegmentError::NotSegmentable { index })?;
        if *kind.get_or_insert(this) != this {
            return Err(SegmentError::OtherType { index });
        }
        if message.transaction_id != first.transaction_id {
            return Err(SegmentError::OtherTransaction { index });
        }
        if last == Some(SegmentationInfo::NoMoreMessages) {
            return Err(SegmentError::AfterLast { index });
        }
        last = Some(mark.ok_or(SegmentError::NoMark { index })?);
    }
    Ok(match last {
        Some(SegmentationInfo::NoMoreMessages) => Progress::Complete,
        _ => Progress::MoreOnTheWay,
    })
}
