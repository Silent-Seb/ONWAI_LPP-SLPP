//! Every constructed type: random valid encodings, written from the ASN.1, decode and encode back to the same octets.

use std::path::PathBuf;

use asn1_codegen::Family;
use asn1_codegen::model::{Definition, Type};
use asn1_codegen::sample::{Options, sample};
use asn1_codegen::spec::SpecSource;

fn family(key: &str) -> Family {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pins = std::fs::read_to_string(root.join("codegen/spec-source.toml")).unwrap();
    let source = SpecSource::parse_all(&pins)
        .unwrap()
        .into_iter()
        .find(|s| s.key == key)
        .unwrap();
    let texts: Vec<String> = source
        .modules
        .iter()
        .map(|(n, _)| std::fs::read_to_string(root.join(format!("specs/asn1/{n}.asn"))).unwrap())
        .collect();
    Family::parse(&texts).unwrap()
}

#[test]
fn every_type_decodes_and_encodes_samples() {
    let family = family("slpp");
    let names: Vec<&String> = family
        .modules
        .iter()
        .flat_map(|m| &m.assignments)
        .filter(|(_, d)| {
            matches!(
                d,
                Definition::Type(Type::Sequence(_) | Type::Choice(_) | Type::Enumerated { .. })
            )
        })
        .map(|(n, _)| n)
        .collect();
    assert!(names.len() > 50);
    let mut failures = Vec::new();
    for name in names {
        for seed in 0..60 {
            let options = Options {
                unknown: seed % 2 == 1,
            };
            let bytes = sample(&family, name, seed, options).unwrap();
            match slpp_types::reencode(name, &bytes).expect("a generated type") {
                Ok(out) if out == bytes => continue,
                Ok(out) => failures.push(format!("{name} seed {seed}: {bytes:02x?} -> {out:02x?}")),
                Err(e) => failures.push(format!("{name} seed {seed}: {e}")),
            }
            break;
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn truncated_and_random_input_is_an_error_or_a_value() {
    let family = family("slpp");
    for seed in 0..400 {
        let bytes = sample(&family, "SLPP-Message", seed, Options { unknown: true }).unwrap();
        for cut in 0..bytes.len().min(40) {
            let _ = slpp_types::reencode("SLPP-Message", &bytes[..cut]);
        }
        let mut flipped = bytes.clone();
        let at = seed as usize % flipped.len();
        flipped[at] ^= 1 << (seed % 8);
        let _ = slpp_types::reencode("SLPP-Message", &flipped);
    }
}

/// The committed encodings, which `tools/compare_asn1tools.py` also checks with an independent implementation.
#[test]
fn committed_vectors_decode_and_encode() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/vectors.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let ["slpp", name, hex] = fields[..] else {
            continue;
        };
        let bytes: Vec<u8> = (0..hex.len() / 2)
            .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
            .collect();
        assert_eq!(
            slpp_types::reencode(name, &bytes),
            Some(Ok(bytes.clone())),
            "{line}"
        );
        count += 1;
    }
    assert!(count > 300);
}
