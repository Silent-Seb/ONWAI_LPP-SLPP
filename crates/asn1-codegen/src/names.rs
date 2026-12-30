//! ASN.1 names as Rust identifiers.

/// `NR-DL-PRS-Info-r16` -> `NRDLPRSInfoR16`: the hyphens go, each part starts with a capital. A hyphen before a digit stays
/// as an underscore: `ri0-25` -> `Ri0_25`, and `v-1` (minus one) is not `v1`.
pub(crate) fn type_name(asn: &str) -> String {
    let mut out = String::new();
    for part in asn.split('-') {
        if !out.is_empty() && part.starts_with(|c: char| c.is_ascii_digit()) {
            out.push('_');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    out
}

/// `nr-DL-PRS-Info-r16` -> `nr_dl_prs_info_r16`.
pub(crate) fn field_name(asn: &str) -> String {
    // angle and time of arrival and departure are one word each
    let mut asn = asn.to_owned();
    for (from, to) in [("AoA", "Aoa"), ("AoD", "Aod"), ("ToA", "Toa")] {
        asn = asn.replace(from, to);
    }
    let chars: Vec<char> = asn.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == '-' {
            out.push('_');
            continue;
        }
        // a word starts at a capital after a small letter or digit, and at the last capital of an abbreviation
        if c.is_ascii_uppercase() && i > 0 && chars[i - 1] != '-' {
            let before = chars[i - 1];
            let after_small = chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
            // `IDs`, `IEs`: a plural `s` does not start a word
            let plural = chars.get(i + 1) == Some(&'s')
                && chars.get(i + 2).is_none_or(|c| !c.is_ascii_lowercase());
            if before.is_ascii_lowercase()
                || before.is_ascii_digit()
                || (before.is_ascii_uppercase() && after_small && !plural)
            {
                out.push('_');
            }
        }
        out.push(c.to_ascii_lowercase());
    }
    const KEYWORDS: [&str; 12] = [
        "as", "box", "const", "enum", "in", "loop", "match", "mod", "move", "ref", "type", "use",
    ];
    if KEYWORDS.contains(&out.as_str()) {
        out.insert_str(0, "r#");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers() {
        assert_eq!(type_name("NR-DL-PRS-Info-r16"), "NRDLPRSInfoR16");
        assert_eq!(type_name("ri0-25"), "Ri0_25");
        assert_eq!(type_name("v-1"), "V_1");
        assert_eq!(field_name("nr-DL-PRS-Info-r16"), "nr_dl_prs_info_r16");
        assert_eq!(field_name("svID"), "sv_id");
        assert_eq!(field_name("sl-AoA-Request"), "sl_aoa_request");
        assert_eq!(field_name("commonIEsRequest"), "common_ies_request");
        assert_eq!(field_name("GNSSSignal"), "gnss_signal");
        assert_eq!(field_name("type"), "r#type");
    }
}
