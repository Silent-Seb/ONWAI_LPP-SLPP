//! Spec ingestion: pull the ASN.1 modules out of the 3GPP Word documents.
//!
//! The ASN.1 sits between `-- ASN1START` and `-- ASN1STOP` paragraphs. A module is spread over many such blocks: it runs from
//! the line naming it (`X DEFINITIONS ... ::=`, or `X` with `DEFINITIONS` on the next line) to its `END`. Every paragraph inside
//! a block is taken whatever its style: some lines of TS 37.355 do not have the code style `PL`.
//!
//! Extraction never drops text silently: anything between modules that is not a comment, and any element of the document that
//! has no plain-text form, is an error.

use std::fmt::Write as _;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};

/// Stands for a `<w:sym>` element (a character from a symbol font); not allowed in ASN.1.
const SYMBOL: char = '\u{fffd}';

/// One extracted ASN.1 module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsnModule {
    /// Module name, e.g. `LPP-PDU-Definitions`.
    pub name: String,
    /// From the module header to `END`: `\n`-terminated lines without trailing whitespace.
    pub text: String,
}

impl AsnModule {
    /// File name used on disk: `<name>.asn`.
    pub fn file_name(&self) -> String {
        format!("{}.asn", self.name)
    }

    /// Number of assignments (types and values) in the module.
    pub fn definition_count(&self) -> usize {
        // in this ASN.1 `::=` only starts an assignment, apart from the one in the module header
        strip_comments(&self.text)
            .matches("::=")
            .count()
            .saturating_sub(1)
    }
}

/// Remove ASN.1 comments: from `--` to the next `--` or the end of the line. (The modules have no `/* */` comments and no
/// character strings containing `--`.)
pub fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        for (i, part) in line.split("--").enumerate() {
            if i % 2 == 0 {
                out.push_str(part);
                out.push(' ');
            }
        }
        out.push('\n');
    }
    out
}

/// One specification as pinned in `codegen/spec-source.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecSource {
    /// Table name, e.g. `lpp`.
    pub key: String,
    /// File name of the Word document.
    pub file: String,
    /// SHA-256 of the Word document.
    pub sha256: String,
    /// Number of assignments in all its modules together.
    pub definitions: usize,
    /// `(module name, SHA-256 of the extracted file)`.
    pub modules: Vec<(String, String)>,
}

impl SpecSource {
    /// Parse the contents of `codegen/spec-source.toml`: one table per specification.
    pub fn parse_all(toml_text: &str) -> Result<Vec<Self>> {
        let v: toml::Table = toml_text.parse().context("spec-source.toml: not TOML")?;
        v.into_iter()
            .map(|(key, value)| {
                let string = |k: &str| {
                    value
                        .get(k)
                        .and_then(|x| x.as_str())
                        .map(str::to_owned)
                        .with_context(|| format!("[{key}]: missing string `{k}`"))
                };
                let definitions = value
                    .get("definitions")
                    .and_then(|x| x.as_integer())
                    .and_then(|x| usize::try_from(x).ok())
                    .with_context(|| format!("[{key}]: missing count `definitions`"))?;
                let modules = value
                    .get("modules")
                    .and_then(|x| x.as_table())
                    .with_context(|| format!("[{key}]: missing table `modules`"))?
                    .iter()
                    .map(|(name, hash)| {
                        let hash = hash.as_str().context("a module hash is not a string")?;
                        Ok((name.clone(), hash.to_owned()))
                    })
                    .collect::<Result<_>>()?;
                Ok(Self {
                    file: string("file")?,
                    sha256: string("sha256")?,
                    definitions,
                    modules,
                    key,
                })
            })
            .collect()
    }

    /// The extraction must give exactly the pinned modules, contents and number of definitions.
    pub fn verify(&self, modules: &[AsnModule]) -> Result<()> {
        let mut names: Vec<&str> = modules.iter().map(|m| m.name.as_str()).collect();
        names.sort_unstable();
        let mut pinned: Vec<&str> = self.modules.iter().map(|(n, _)| n.as_str()).collect();
        pinned.sort_unstable();
        ensure!(
            names == pinned,
            "[{}]: modules {names:?}, pinned {pinned:?}",
            self.key
        );
        for m in modules {
            let actual = sha256_hex(m.text.as_bytes());
            let pin = self.modules.iter().find(|(n, _)| n == &m.name);
            ensure!(
                pin.is_some_and(|(_, h)| h == &actual),
                "[{}]: {} has SHA-256 {actual}, not the pinned one",
                self.key,
                m.name
            );
        }
        let count: usize = modules.iter().map(AsnModule::definition_count).sum();
        ensure!(
            count == self.definitions,
            "[{}]: {count} definitions, pinned {}",
            self.key,
            self.definitions
        );
        Ok(())
    }
}

/// Hex SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// The text of every paragraph of `word/document.xml`, in document order.
fn paragraphs(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    let mut in_text = false;
    let mut pieces = xml.split('<');
    let _before_first_tag = pieces.next();
    for piece in pieces {
        let Some((tag, following)) = piece.split_once('>') else {
            continue;
        };
        let empty = tag.ends_with('/');
        let name = tag.trim_end_matches('/').split(' ').next().unwrap_or("");
        match name {
            "w:p" if !empty => current = Some(String::new()),
            "/w:p" => out.extend(current.take()),
            "w:t" => in_text = !empty,
            "/w:t" => in_text = false,
            _ => {}
        }
        let Some(text) = current.as_mut() else {
            continue;
        };
        match name {
            // `<w:tab w:val=".." w:pos=".."/>` is a tab stop, only the bare element is a character
            "w:tab" if tag == "w:tab/" => text.push('\t'),
            "w:br" | "w:cr" => text.push('\n'),
            "w:noBreakHyphen" => text.push('-'),
            "w:sym" => text.push(SYMBOL),
            _ => {}
        }
        if in_text {
            text.push_str(&unescape(following));
        }
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The lines between the `ASN1START` / `ASN1STOP` markers, all blocks joined.
fn asn_lines(paragraphs: &[String]) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    let mut inside = false;
    for p in paragraphs {
        // Word leaves non-breaking spaces in a few code lines
        let p = p.replace('\u{a0}', " ");
        match p.trim() {
            "-- ASN1START" => {
                ensure!(!inside, "nested -- ASN1START");
                inside = true;
            }
            "-- ASN1STOP" => {
                ensure!(inside, "-- ASN1STOP without -- ASN1START");
                inside = false;
            }
            _ if inside => {
                ensure!(!p.contains(SYMBOL), "symbol character in ASN.1: {p:?}");
                lines.extend(p.split('\n').map(|l| l.trim_end().to_owned()));
            }
            _ => {}
        }
    }
    ensure!(!inside, "unterminated -- ASN1START block");
    Ok(lines)
}

/// The module name if `lines[i]` is the first line of a module header.
fn header_name(lines: &[String], i: usize) -> Option<String> {
    let this = strip_comments(&lines[i]);
    let mut words = this.split_whitespace();
    let name = words.next()?;
    let next_word = match words.next() {
        Some(w) => w.to_owned(),
        // on a following line, after any blank or comment lines
        None => lines[i + 1..].iter().find_map(|l| {
            strip_comments(l)
                .split_whitespace()
                .next()
                .map(str::to_owned)
        })?,
    };
    let is_name = name.starts_with(|c: char| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    (is_name && next_word == "DEFINITIONS").then(|| name.to_owned())
}

/// Cut the joined lines of the blocks into modules.
fn split_modules(lines: &[String]) -> Result<Vec<AsnModule>> {
    let mut modules = Vec::new();
    let mut open: Option<AsnModule> = None;
    for (i, line) in lines.iter().enumerate() {
        match open.as_mut() {
            None => {
                if let Some(name) = header_name(lines, i) {
                    let text = format!("{line}\n");
                    open = Some(AsnModule { name, text });
                } else if !strip_comments(line).trim().is_empty() {
                    bail!("ASN.1 outside a module: {line:?}");
                }
            }
            Some(m) => {
                m.text.push_str(line);
                m.text.push('\n');
                if strip_comments(line).trim() == "END" {
                    modules.extend(open.take());
                }
            }
        }
    }
    if let Some(m) = open {
        bail!("module {} has no END", m.name);
    }
    ensure!(!modules.is_empty(), "no ASN.1 modules");
    Ok(modules)
}

/// Extract the modules from `word/document.xml`.
pub fn extract_from_xml(xml: &str) -> Result<Vec<AsnModule>> {
    split_modules(&asn_lines(&paragraphs(xml))?)
}

/// Extract the modules of a docx file, after checking its pinned SHA-256 if one is given.
pub fn extract_from_docx(docx: &Path, expected_sha256: Option<&str>) -> Result<Vec<AsnModule>> {
    let bytes = std::fs::read(docx).with_context(|| format!("read {}", docx.display()))?;
    if let Some(expected) = expected_sha256 {
        let actual = sha256_hex(&bytes);
        ensure!(
            actual == expected,
            "{} has SHA-256 {actual}, but codegen/spec-source.toml pins {expected}",
            docx.display()
        );
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("not a docx file")?;
    let mut xml = String::new();
    zip.by_name("word/document.xml")
        .context("docx has no word/document.xml")?
        .read_to_string(&mut xml)
        .context("word/document.xml is not UTF-8")?;
    extract_from_xml(&xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(paras: &[&str]) -> String {
        paras
            .iter()
            .map(|p| {
                format!("<w:p w:x=\"1\"><w:r><w:t xml:space=\"preserve\">{p}</w:t></w:r></w:p>")
            })
            .collect()
    }

    #[test]
    fn elements_become_characters() {
        let xml = "<w:p><w:pPr><w:tabs><w:tab w:val=\"left\"/></w:tabs></w:pPr><w:r><w:t>a &lt; b</w:t><w:tab/><w:noBreakHyphen/>\
                   <w:br/><w:instrText>not text</w:instrText><w:t>c</w:t></w:r></w:p><w:p/>";
        assert_eq!(paragraphs(xml), ["a < b\t-\nc"]);
    }

    #[test]
    fn a_module_spans_blocks_and_both_header_forms_are_found() {
        let xml = doc(&[
            "-- ASN1START",
            "-- banner",
            "A-Defs",
            "",
            "DEFINITIONS AUTOMATIC TAGS ::=",
            "BEGIN",
            "-- ASN1STOP",
            "prose between the blocks",
            "-- ASN1START",
            "X ::= INTEGER (0..1) -- ::= in a comment",
            "END",
            "B-Defs DEFINITIONS AUTOMATIC TAGS ::=",
            "BEGIN",
            "END",
            "-- ASN1STOP",
        ]);
        let m = extract_from_xml(&xml).unwrap();
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].name, "A-Defs");
        assert!(m[0].text.starts_with("A-Defs\n\nDEFINITIONS"));
        assert!(!m[0].text.contains("prose"));
        assert_eq!(m[0].definition_count(), 1);
        assert_eq!((m[1].name.as_str(), m[1].definition_count()), ("B-Defs", 0));
    }

    #[test]
    fn nothing_is_dropped_silently() {
        for bad in [
            &["-- ASN1START", "X ::= NULL", "-- ASN1STOP"][..],
            &["-- ASN1START", "A DEFINITIONS ::=", "BEGIN", "-- ASN1STOP"],
            &["-- ASN1START"],
            &["-- ASN1STOP"],
        ] {
            assert!(extract_from_xml(&doc(bad)).is_err(), "{bad:?}");
        }
        let symbol = "<w:p><w:r><w:t>-- ASN1START</w:t></w:r></w:p><w:p><w:r><w:sym w:char=\"F0\"/></w:r></w:p>";
        assert!(asn_lines(&paragraphs(symbol)).is_err());
    }

    #[test]
    fn comments_are_stripped() {
        assert_eq!(
            strip_comments("a -- b -- c -- d")
                .split_whitespace()
                .count(),
            2
        );
    }
}
