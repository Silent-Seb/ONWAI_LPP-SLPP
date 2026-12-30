//! Errors name the field, what a later version adds is kept, and SLPP contents decode.

use onwai_lpp_slpp::{Codec, Error, Segment, lpp, slpp};

fn request_capabilities() -> Vec<u8> {
    vec![0x90, 0x02, 0x00, 0x00]
}

#[test]
fn an_error_names_the_field() {
    let fault = lpp::decode(&request_capabilities()[..1]).unwrap_err();
    assert_eq!(fault.error, Error::UnexpectedEnd);
    assert_eq!(fault.path.first(), Some(&Segment::Field("transactionID")));
    let text = fault.to_string();
    assert!(
        text.starts_with("unexpected end of input at transactionID"),
        "{text}"
    );
}

#[test]
fn extension_additions_of_a_later_version_are_kept() {
    let (mut message, unknown) = lpp::decode_noting(&request_capabilities()).unwrap();
    assert!(unknown.is_empty());

    // as a later version would: an addition this one does not know, deep in the message
    let Some(lpp::LPPMessageBody::C1(lpp::LPPMessageBodyC1::RequestCapabilities(request))) =
        &mut message.lpp_message_body
    else {
        panic!("a RequestCapabilities");
    };
    let lpp::RequestCapabilitiesCriticalExtensions::C1(
        lpp::RequestCapabilitiesCriticalExtensionsC1::RequestCapabilitiesR9(ies),
    ) = &mut request.critical_extensions
    else {
        panic!("the r9 IEs");
    };
    ies.unknown_extensions.unknown = vec![(40, vec![0xab, 0xcd])];
    let bytes = lpp::encode(&message).unwrap();

    let (again, unknown) = lpp::decode_noting(&bytes).unwrap();
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].first(), Some(&Segment::Field("lpp-MessageBody")));
    assert_eq!(lpp::encode(&again).unwrap(), bytes);
}

#[test]
fn slpp_contents_decode() {
    // an SL-RTT-RequestCapabilities without extension additions is a single 0 bit
    let ies = slpp::RequestCapabilitiesIEs {
        common_ies_request_capabilities: None,
        common_sl_prs_methods_ies_request_capabilities: None,
        sl_aoa_request_capabilities: None,
        sl_rtt_request_capabilities: Some(vec![0x00]),
        sl_tdoa_request_capabilities: None,
        sl_toa_request_capabilities: Some(vec![]),
        late_non_critical_extension: None,
        non_critical_extension: None,
    };
    let contents = ies.sl_rtt_request_capabilities_contents().unwrap().unwrap();
    assert_eq!(contents.to_uper().unwrap(), [0x00]);
    assert!(ies.sl_toa_request_capabilities_contents().unwrap().is_err());
    assert!(ies.common_ies_request_capabilities_contents().is_none());
}
