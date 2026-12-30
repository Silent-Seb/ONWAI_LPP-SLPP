#![no_main]
use libfuzzer_sys::fuzz_target;

// two octets choose the type, the rest is its encoding: what decodes encodes to octets that are a fixed point
fuzz_target!(|data: &[u8]| {
    let [a, b, data @ ..] = data else { return };
    let index = usize::from(u16::from_be_bytes([*a, *b]));
    let index = index % (lpp_types::TYPE_NAMES.len() + slpp_types::TYPE_NAMES.len());
    let (name, again): (_, fn(&str, &[u8]) -> _) = match lpp_types::TYPE_NAMES.get(index) {
        Some(name) => (name, lpp_types::reencode),
        None => (
            &slpp_types::TYPE_NAMES[index - lpp_types::TYPE_NAMES.len()],
            slpp_types::reencode,
        ),
    };
    if let Some(Ok(octets)) = again(name, data) {
        assert_eq!(again(name, &octets), Some(Ok(octets.clone())), "{name}");
    }
});
