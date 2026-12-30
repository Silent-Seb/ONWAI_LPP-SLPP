#![no_main]
use libfuzzer_sys::fuzz_target;
use onwai_lpp_slpp::{lpp, slpp};

// JSON from outside: parsing and encoding never panic, and what encodes decodes
fuzz_target!(|text: &str| {
    if let Ok(message) = serde_json::from_str::<lpp::LPPMessage>(text) {
        if let Ok(octets) = lpp::encode(&message) {
            lpp::decode(&octets).expect("what was encoded decodes");
        }
    }
    if let Ok(message) = serde_json::from_str::<slpp::SLPPMessage>(text) {
        if let Ok(octets) = slpp::encode(&message) {
            slpp::decode(&octets).expect("what was encoded decodes");
        }
    }
});
