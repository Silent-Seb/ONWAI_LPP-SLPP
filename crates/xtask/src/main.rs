//! `cargo xtask <command>` — developer tasks for ONWAI_LPP-SLPP.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};

use anyhow::{Context, Result, anyhow, ensure};
use asn1_codegen::model::{Definition, Type};
use asn1_codegen::sample::{Options, sample};
use asn1_codegen::spec::{self, SpecSource};
use asn1_codegen::{Family, emit};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "xtask", about = "ONWAI_LPP-SLPP developer tasks")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Extract the ASN.1 modules of TS 37.355 and TS 38.355 into `specs/asn1/`.
    ExtractAsn {
        /// Directory with the two Word documents (default: $LPP_SPEC_DIR, else `specs/`).
        #[arg(long)]
        specs: Option<PathBuf>,
        /// Skip the pins of `codegen/spec-source.toml` and print the new values (for a newer release).
        #[arg(long)]
        no_verify: bool,
    },
    /// Regenerate the types crates from `specs/asn1/`.
    Gen,
    /// Regenerate in memory and compare with what is committed; fails on any difference.
    Check,
    /// Regenerate the sampled encodings of `testdata/vectors.txt`.
    Vectors,
}

/// Repository root: the directory holding the workspace `Cargo.toml`.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("xtask lives in <root>/crates/xtask")
        .to_owned()
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::ExtractAsn { specs, no_verify } => extract_asn(specs, no_verify),
        Cmd::Gen => generate(false),
        Cmd::Check => generate(true),
        Cmd::Vectors => {
            let path = repo_root().join("testdata/vectors.txt");
            std::fs::write(&path, vectors(&repo_root())?)
                .with_context(|| format!("write {}", path.display()))
        }
    }
}

fn extract_asn(specs: Option<PathBuf>, no_verify: bool) -> Result<()> {
    let root = repo_root();
    let sources = sources(&root)?;
    let specs = specs
        .or_else(|| std::env::var_os("LPP_SPEC_DIR").map(PathBuf::from))
        .unwrap_or_else(|| root.join("specs"));
    let out = root.join("specs/asn1");

    // extract and check everything before writing anything
    let mut all = Vec::new();
    for source in &sources {
        let pin = (!no_verify).then_some(source.sha256.as_str());
        let modules = spec::extract_from_docx(&specs.join(&source.file), pin)?;
        if !no_verify {
            source.verify(&modules)?;
        }
        all.extend(modules);
    }
    std::fs::create_dir_all(&out)?;
    for m in &all {
        let path = out.join(m.file_name());
        std::fs::write(&path, &m.text).with_context(|| format!("write {}", path.display()))?;
        println!(
            "{:>4} definitions  {}  {}",
            m.definition_count(),
            spec::sha256_hex(m.text.as_bytes()),
            m.file_name()
        );
    }
    Ok(())
}

/// Specification key in `spec-source.toml`, types crate, and name in the documentation.
const TARGETS: [(&str, &str, &str); 2] = [
    ("lpp", "lpp-types", "TS 37.355 (LPP)"),
    ("slpp", "slpp-types", "TS 38.355 (SLPP)"),
];

fn sources(root: &Path) -> Result<Vec<SpecSource>> {
    let pins = root.join("codegen/spec-source.toml");
    SpecSource::parse_all(
        &std::fs::read_to_string(&pins).with_context(|| format!("read {}", pins.display()))?,
    )
}

fn family(root: &Path, source: &SpecSource) -> Result<Family> {
    let texts = source
        .modules
        .iter()
        .map(|(name, _)| {
            let path = root.join(format!("specs/asn1/{name}.asn"));
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    Family::parse(&texts)
}

/// Format with the toolchain's rustfmt, so that `cargo fmt --check` holds for generated code too.
fn rustfmt(root: &Path, code: &str) -> Result<String> {
    let mut child = Process::new("rustfmt")
        .current_dir(root)
        .args(["--edition", "2024", "--emit", "stdout", "--quiet"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("cannot run rustfmt")?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    let input = code.to_owned();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output()?;
    writer.join().map_err(|_| anyhow!("writer thread"))??;
    ensure!(out.status.success(), "rustfmt failed on generated code");
    Ok(String::from_utf8(out.stdout)?)
}

/// Sampled encodings, one `specification type hex` per line: a few of every constructed type, and many whole messages.
fn vectors(root: &Path) -> Result<String> {
    let sources = sources(root)?;
    let mut out = String::from(
        "# @generated by `cargo xtask vectors`: random values written from specs/asn1, without unknown extensions.\n",
    );
    for (key, message) in [("lpp", "LPP-Message"), ("slpp", "SLPP-Message")] {
        let source = sources
            .iter()
            .find(|s| s.key == key)
            .with_context(|| format!("no [{key}] in spec-source.toml"))?;
        let family = family(root, source)?;
        let options = Options { unknown: false };
        for (name, definition) in family.modules.iter().flat_map(|m| &m.assignments) {
            let constructed = matches!(
                definition,
                Definition::Type(Type::Sequence(_) | Type::Choice(_) | Type::Enumerated { .. })
            );
            if !constructed {
                continue;
            }
            let seeds = if name == message { 0..300 } else { 0..3 };
            let mut seen = BTreeSet::new();
            for seed in seeds {
                let bytes = sample(&family, name, seed, options)?;
                // large values are left to the random tests, to keep the file small
                if bytes.len() <= 2000 && seen.insert(bytes.clone()) {
                    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
                    writeln!(out, "{key} {name} {hex}")?;
                }
            }
        }
    }
    Ok(out)
}

fn generate(check: bool) -> Result<()> {
    let root = repo_root();
    let sources = sources(&root)?;
    let mut problems = Vec::new();
    for (key, krate, spec) in TARGETS {
        let source = sources
            .iter()
            .find(|s| s.key == key)
            .with_context(|| format!("no [{key}] in spec-source.toml"))?;
        let dir = root.join("crates").join(krate).join("src");
        let files = emit::emit(&family(&root, source)?, spec)?;
        std::fs::create_dir_all(&dir)?;
        for f in &files {
            let path = dir.join(&f.path);
            // `lib.rs` declares the other files as modules: rustfmt must not follow them from stdin, which it does not
            let content = rustfmt(&root, &f.content)?;
            if !check {
                std::fs::write(&path, content)?;
                println!("wrote {}", path.display());
            } else if std::fs::read_to_string(&path).ok() != Some(content) {
                problems.push(format!("differs: {}", path.display()));
            }
        }
        // files of an earlier generation that are no longer produced
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            let generated =
                std::fs::read_to_string(&path).is_ok_and(|t| t.starts_with(emit::GENERATED_MARKER));
            if generated && !files.iter().any(|f| dir.join(&f.path) == path) {
                if check {
                    problems.push(format!("stale: {}", path.display()));
                } else {
                    std::fs::remove_file(&path)?;
                }
            }
        }
    }
    if check
        && std::fs::read_to_string(root.join("testdata/vectors.txt")).ok() != Some(vectors(&root)?)
    {
        problems.push("differs: testdata/vectors.txt (`cargo xtask vectors`)".to_owned());
    }
    ensure!(
        problems.is_empty(),
        "generated code is out of date, run `cargo xtask gen`: {}",
        problems.join(", ")
    );
    Ok(())
}
