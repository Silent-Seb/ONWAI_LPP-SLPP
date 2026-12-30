use onwai_lpp_slpp::lpp::{self, Progress, SegmentError, SegmentationInfo};

/// Provide Capabilities of transaction 1 with no content.
fn provide_capabilities() -> lpp::LPPMessage {
    let mut msg = lpp::decode(&[0x90, 0x02, 0x00, 0x00]).expect("decodes");
    let ies = lpp::ProvideCapabilitiesR9IEs {
        common_ies_provide_capabilities: None,
        a_gnss_provide_capabilities: None,
        otdoa_provide_capabilities: None,
        ecid_provide_capabilities: None,
        epdu_provide_capabilities: None,
        group1: None,
        group2: None,
        group3: None,
        unknown_extensions: Default::default(),
    };
    msg.lpp_message_body = Some(lpp::LPPMessageBody::C1(
        lpp::LPPMessageBodyC1::ProvideCapabilities(lpp::ProvideCapabilities {
            critical_extensions: lpp::ProvideCapabilitiesCriticalExtensions::C1(
                lpp::ProvideCapabilitiesCriticalExtensionsC1::ProvideCapabilitiesR9(ies),
            ),
        }),
    ));
    msg
}

#[test]
fn marked_segments_are_complete_with_the_last() {
    let mut segments = vec![provide_capabilities(); 3];
    lpp::mark_segments(&mut segments).expect("can be marked");
    let marks: Vec<_> = segments
        .iter()
        .map(|m| {
            let octets = lpp::encode(m).expect("encodes");
            lpp::segmentation_info(&lpp::decode(&octets).expect("decodes"))
        })
        .collect();
    let more = Some(SegmentationInfo::MoreMessagesOnTheWay);
    assert_eq!(marks, [more, more, Some(SegmentationInfo::NoMoreMessages)]);
    assert_eq!(lpp::progress(&segments[..2]), Ok(Progress::MoreOnTheWay));
    assert_eq!(lpp::progress(&segments), Ok(Progress::Complete));
}

#[test]
fn what_is_not_a_segmented_message() {
    let mut segments = vec![provide_capabilities(); 2];
    assert_eq!(lpp::progress(&[]), Err(SegmentError::Empty));
    assert_eq!(
        lpp::progress(&segments),
        Err(SegmentError::NoMark { index: 0 })
    );
    lpp::mark_segments(&mut segments).expect("can be marked");
    segments.swap(0, 1);
    assert_eq!(
        lpp::progress(&segments),
        Err(SegmentError::AfterLast { index: 1 })
    );
    segments.swap(0, 1);
    segments[1].transaction_id = None;
    assert_eq!(
        lpp::progress(&segments),
        Err(SegmentError::OtherTransaction { index: 1 })
    );
}

#[test]
fn nothing_is_changed_on_an_error() {
    let request = lpp::decode(&[0x90, 0x02, 0x00, 0x00]).expect("decodes");
    let mut segments = vec![provide_capabilities(), request];
    let before = segments.clone();
    assert_eq!(
        lpp::mark_segments(&mut segments),
        Err(SegmentError::NotSegmentable { index: 1 })
    );
    assert_eq!(segments, before);
}
