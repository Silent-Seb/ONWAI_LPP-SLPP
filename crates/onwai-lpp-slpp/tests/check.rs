use onwai_lpp_slpp::{BitString, Finding, lpp, slpp};

/// `severity clause path`, without the text.
fn brief(findings: &[Finding]) -> Vec<String> {
    findings
        .iter()
        .map(|f| {
            f.to_string()
                .split(": ")
                .next()
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

fn request_capabilities() -> lpp::LPPMessage {
    lpp::decode(&[0x90, 0x02, 0x00, 0x00]).expect("decodes")
}

#[test]
fn a_correct_message_has_no_findings() {
    assert_eq!(lpp::check(&request_capabilities()), Ok(Vec::new()));
}

#[test]
fn header_rules() {
    let mut msg = request_capabilities();
    msg.lpp_message_body = None;
    msg.sequence_number = Some(3);
    msg.acknowledgement = Some(lpp::Acknowledgement {
        ack_requested: true,
        ack_indicator: None,
    });
    assert_eq!(
        brief(&lpp::check(&msg).expect("encodes")),
        [
            "warning 6.2 at transactionID",
            "error 6.2 at sequenceNumber",
            "error 4.3.3.1 at acknowledgement",
        ]
    );
}

#[test]
fn a_presence_condition_is_found_where_it_is() {
    let system_time = lpp::GNSSSystemTime {
        gnss_time_id: lpp::GNSSID {
            gnss_id: lpp::GNSSIDGnssId::Gps,
            unknown_extensions: Default::default(),
        },
        gnss_day_number: 1,
        gnss_time_of_day: 2,
        gnss_time_of_day_frac_msec: None,
        notification_of_leap_second: BitString::new(vec![0], 2).ok(),
        gps_tow_assist: None,
        unknown_extensions: Default::default(),
    };
    let findings = lpp::check_value(&system_time).expect("encodes");
    assert_eq!(brief(&findings), ["error 6.5 at notificationOfLeapSecond"]);
}

#[test]
fn a_content_that_does_not_decode() {
    let ies = slpp::RequestCapabilitiesIEs {
        common_ies_request_capabilities: None,
        common_sl_prs_methods_ies_request_capabilities: None,
        sl_aoa_request_capabilities: None,
        sl_rtt_request_capabilities: Some(Vec::new()),
        sl_tdoa_request_capabilities: None,
        sl_toa_request_capabilities: None,
        late_non_critical_extension: None,
        non_critical_extension: None,
    };
    let findings = slpp::check_value(&ies).expect("encodes");
    assert_eq!(
        brief(&findings),
        ["error 5.4.3 at sl-RTT-RequestCapabilities"]
    );
}

#[test]
fn error_reply_for_a_body_that_does_not_decode() {
    let good = [0x90, 0x02, 0x00, 0x00];
    assert_eq!(lpp::error_reply(&good), None);
    let reply = lpp::error_reply(&good[..3]).expect("a reply");
    assert_eq!(reply.transaction_id, request_capabilities().transaction_id);
    let octets = lpp::encode(&reply).expect("encodes");
    assert_eq!(
        lpp::check(&lpp::decode(&octets).expect("decodes")),
        Ok(Vec::new())
    );
}

#[test]
fn no_error_reply_to_an_error() {
    let reply = lpp::error_reply(&[]).expect("a reply");
    assert_eq!(reply.transaction_id, None);
    let octets = lpp::encode(&reply).expect("encodes");
    assert_eq!(lpp::error_reply(&octets[..octets.len() - 1]), None);
}

/// Every random message of the committed vectors, whole and cut short, goes through without a failure.
#[test]
fn the_vectors_can_be_checked() {
    let vectors = include_str!("../../../testdata/vectors.txt");
    let mut checked = 0;
    for line in vectors.lines() {
        let mut words = line.split(' ');
        let (protocol, name, hex) = (words.next(), words.next(), words.next().unwrap_or(""));
        let data: Vec<u8> = (0..hex.len() / 2)
            .filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
            .collect();
        match (protocol, name) {
            (Some("lpp"), Some("LPP-Message")) => {
                lpp::check(&lpp::decode(&data).expect("decodes")).expect("encodes");
                let _ = lpp::error_reply(&data[..data.len() / 2]);
            }
            (Some("slpp"), Some("SLPP-Message")) => {
                slpp::check(&slpp::decode(&data).expect("decodes")).expect("encodes");
                let _ = slpp::error_reply(&data[..data.len() / 2]);
            }
            _ => continue,
        }
        checked += 1;
    }
    assert!(checked > 0);
}
