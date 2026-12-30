//! `cargo xtask <command>` — developer tasks for ONWAI_LPP-SLPP.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use asn1_codegen::spec::{self, SpecSource};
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
    }
}

fn extract_asn(specs: Option<PathBuf>, no_verify: bool) -> Result<()> {
    let root = repo_root();
    let pins = root.join("codegen/spec-source.toml");
    let sources = SpecSource::parse_all(
        &std::fs::read_to_string(&pins).with_context(|| format!("read {}", pins.display()))?,
    )?;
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
