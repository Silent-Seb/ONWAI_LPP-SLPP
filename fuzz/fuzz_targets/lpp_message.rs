#![no_main]
use libfuzzer_sys::fuzz_target;
use onwai_lpp_slpp::lpp;

// what is encoded once is encoded the same again; check, the textual form and error_reply hold for whatever comes
fuzz_target!(|data: &[u8]| {
    match lpp::decode(data) {
        Ok(message) => {
            let octets = lpp::encode(&message).expect("what decodes encodes");
            // the input may be a form a sender does not use (X.691 16.3, 19.5); its re-encoding may not
            let again = lpp::decode(&octets).expect("and decodes");
            assert_eq!(lpp::encode(&again).as_ref(), Ok(&octets));
            lpp::check(&message).expect("can be checked");
            let json = serde_json::to_string(&message).expect("serialises");
            let back = serde_json::from_str(&json).expect("parses");
            assert_eq!(message, back);
        }
        Err(_) => {
            if let Some(reply) = lpp::error_reply(data) {
                let octets = lpp::encode(&reply).expect("a reply encodes");
                assert_eq!(lpp::decode(&octets), Ok(reply));
            }
        }
    }
});
