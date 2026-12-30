//! Every definition of both specifications parses and resolves.

use std::path::PathBuf;

use asn1_codegen::Family;
use asn1_codegen::spec::SpecSource;

#[test]
fn every_definition_of_both_specifications_parses() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let pins = std::fs::read_to_string(root.join("codegen/spec-source.toml")).unwrap();
    for source in SpecSource::parse_all(&pins).unwrap() {
        let texts: Vec<String> = source
            .modules
            .iter()
            .map(|(n, _)| {
                std::fs::read_to_string(root.join(format!("specs/asn1/{n}.asn"))).unwrap()
            })
            .collect();
        let family = Family::parse(&texts).unwrap_or_else(|e| panic!("{}: {e:?}", source.key));
        let parsed: usize = family.modules.iter().map(|m| m.assignments.len()).sum();
        assert_eq!(parsed, source.definitions, "{}", source.key);
    }
}
