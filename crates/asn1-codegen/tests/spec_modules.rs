//! The modules committed in `specs/asn1/` are extraction output (`cargo xtask extract-asn`), never edited by hand: they must
//! match the pins of `codegen/spec-source.toml`. Always runs: the files are part of the repository.

use std::path::PathBuf;

use asn1_codegen::spec::{AsnModule, SpecSource};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn the_committed_modules_are_the_pinned_extraction() {
    let pins = std::fs::read_to_string(root().join("codegen/spec-source.toml")).unwrap();
    let sources = SpecSource::parse_all(&pins).unwrap();
    assert_eq!(sources.len(), 2);

    let mut expected_files = Vec::new();
    for source in &sources {
        let modules: Vec<AsnModule> = source
            .modules
            .iter()
            .map(|(name, _)| {
                let file = format!("{name}.asn");
                let text = std::fs::read_to_string(root().join("specs/asn1").join(&file))
                    .unwrap_or_else(|e| panic!("specs/asn1/{file}: {e}"));
                expected_files.push(file);
                AsnModule {
                    name: name.clone(),
                    text,
                }
            })
            .collect();
        source.verify(&modules).unwrap();
    }

    // and nothing else sits next to them
    let mut on_disk: Vec<String> = std::fs::read_dir(root().join("specs/asn1"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    on_disk.sort();
    expected_files.sort();
    assert_eq!(on_disk, expected_files);
}
