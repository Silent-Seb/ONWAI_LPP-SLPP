//! Tokens of the ASN.1 modules, with the comments kept by line (they carry the presence conditions).

use std::collections::BTreeMap;

use anyhow::{Result, bail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Tok {
    /// Identifier or keyword.
    Word(String),
    Number(i64),
    /// `::=`, `...`, `..`, `[[`, `]]` or a single punctuation character.
    Punct(&'static str),
}

#[derive(Debug, Default)]
pub(crate) struct Lexed {
    /// `(token, line)`.
    pub tokens: Vec<(Tok, usize)>,
    pub comments: BTreeMap<usize, String>,
}

const PUNCT: [&str; 12] = [
    "::=", "...", "..", "[[", "]]", "{", "}", "(", ")", ",", ";", "|",
];

pub(crate) fn lex(text: &str) -> Result<Lexed> {
    let mut out = Lexed::default();
    for (line_no, line) in text.lines().enumerate() {
        let mut rest = line.trim_start();
        while let Some(c) = rest.chars().next() {
            if let Some(comment) = rest.strip_prefix("--") {
                let end = comment.find("--").unwrap_or(comment.len());
                let entry = out.comments.entry(line_no).or_default();
                if !entry.is_empty() {
                    entry.push(' ');
                }
                entry.push_str(comment[..end].trim());
                rest = comment.get(end + 2..).unwrap_or("");
            } else if c.is_ascii_alphabetic() {
                // hyphens are part of a name, but `--` starts a comment
                let mut end = 1;
                let b = rest.as_bytes();
                while end < b.len()
                    && (b[end].is_ascii_alphanumeric()
                        || b[end] == b'-' && b.get(end + 1).is_some_and(u8::is_ascii_alphanumeric))
                {
                    end += 1;
                }
                out.tokens
                    .push((Tok::Word(rest[..end].to_owned()), line_no));
                rest = &rest[end..];
            } else if c.is_ascii_digit()
                || c == '-' && rest[1..].starts_with(|c: char| c.is_ascii_digit())
            {
                let end = rest[1..]
                    .find(|c: char| !c.is_ascii_digit())
                    .map_or(rest.len(), |i| i + 1);
                out.tokens
                    .push((Tok::Number(rest[..end].parse()?), line_no));
                rest = &rest[end..];
            } else if let Some(p) = PUNCT.iter().find(|p| rest.starts_with(**p)) {
                out.tokens.push((Tok::Punct(p), line_no));
                rest = &rest[p.len()..];
            } else {
                bail!("line {}: unexpected character {c:?}", line_no + 1);
            }
            rest = rest.trim_start();
        }
    }
    Ok(out)
}
