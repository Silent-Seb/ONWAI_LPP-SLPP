use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_onwai-lpp"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("starts");
    child
        .stdin
        .take()
        .expect("piped")
        .write_all(stdin.as_bytes())
        .expect("writes");
    child.wait_with_output().expect("ends")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn what_decode_prints_encode_reads() {
    let json = stdout(&run(&["decode", "--lpp", "90:02 00 00"], ""));
    assert!(json.contains("\"requestCapabilities\""), "{json}");
    let hex = run(&["encode", "--lpp", "-"], &json);
    assert_eq!(stdout(&hex).trim(), "90020000");
}

#[test]
fn check_gives_status_and_reply() {
    let good = run(&["check", "--lpp", "90020000"], "");
    assert_eq!(
        (good.status.code(), stdout(&good).trim()),
        (Some(0), "no findings")
    );
    let bad = run(&["check", "--lpp", "900200"], "");
    assert_eq!(bad.status.code(), Some(1));
    assert!(
        stdout(&bad).contains("reply of 5.4.3: "),
        "{}",
        stdout(&bad)
    );
}

#[test]
fn bad_input_is_refused() {
    for args in [
        &["decode", "--lpp", "9"][..],
        &["decode", "--lpp", "zz"],
        &["decode", "90020000"],
        &["encode", "--slpp", "-"],
    ] {
        let output = run(args, "{}");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
    }
}

/// Every message of the committed vectors comes back from its JSON.
#[test]
fn the_vectors_survive_the_textual_form() {
    use onwai_lpp_slpp::{lpp, slpp};

    let vectors = include_str!("../../../testdata/vectors.txt");
    let mut count = 0;
    for line in vectors.lines() {
        let mut words = line.split(' ');
        let (protocol, name, hex) = (words.next(), words.next(), words.next().unwrap_or(""));
        let data: Vec<u8> = (0..hex.len() / 2)
            .filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
            .collect();
        match (protocol, name) {
            (Some("lpp"), Some("LPP-Message")) => {
                let message = lpp::decode(&data).expect("decodes");
                let json = serde_json::to_string(&message).expect("serialises");
                let back: lpp::LPPMessage = serde_json::from_str(&json).expect("parses");
                assert_eq!(back, message, "{hex}");
            }
            (Some("slpp"), Some("SLPP-Message")) => {
                let message = slpp::decode(&data).expect("decodes");
                let json = serde_json::to_string(&message).expect("serialises");
                let back: slpp::SLPPMessage = serde_json::from_str(&json).expect("parses");
                assert_eq!(back, message, "{hex}");
            }
            _ => continue,
        }
        count += 1;
    }
    assert!(count > 500, "{count}");
}
