#![no_main]
use libfuzzer_sys::fuzz_target;
use onwai_lpp_slpp::slpp;

// what is encoded once is encoded the same again; check, the textual form and error_reply hold for whatever comes
fuzz_target!(|data: &[u8]| {
    match slpp::decode(data) {
        Ok(message) => {
            let octets = slpp::encode(&message).expect("what decodes encodes");
            // the input may be a form a sender does not use (X.691 16.3, 19.5); its re-encoding may not
            let again = slpp::decode(&octets).expect("and decodes");
            assert_eq!(slpp::encode(&again).as_ref(), Ok(&octets));
            slpp::check(&message).expect("can be checked");
            let json = serde_json::to_string(&message).expect("serialises");
            let back = serde_json::from_str(&json).expect("parses");
            assert_eq!(message, back);
        }
        Err(_) => {
            if let Some(reply) = slpp::error_reply(data) {
                let octets = slpp::encode(&reply).expect("a reply encodes");
                assert_eq!(slpp::decode(&octets), Ok(reply));
            }
        }
    }
});
