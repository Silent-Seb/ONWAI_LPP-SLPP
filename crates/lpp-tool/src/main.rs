//! `onwai-lpp`: decode, encode and check LPP (TS 37.355) and SLPP (TS 38.355) messages.
#![forbid(unsafe_code)]

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use onwai_lpp_slpp::{Finding, Severity, lpp, slpp};

#[derive(Parser)]
#[command(name = "onwai-lpp", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print a message as JSON.
    Decode {
        #[command(flatten)]
        protocol: Protocol,
        /// The encoded message; spaces and colons are ignored.
        hex: Vec<String>,
    },
    /// Report what is wrong in a message. The exit status is 1 if there is an error.
    Check {
        #[command(flatten)]
        protocol: Protocol,
        /// The encoded message; spaces and colons are ignored.
        hex: Vec<String>,
    },
    /// Encode a message written as `decode` prints it, and print it as hex.
    Encode {
        #[command(flatten)]
        protocol: Protocol,
        /// The JSON file; `-` for standard input.
        file: PathBuf,
    },
}

#[derive(Args, Clone, Copy)]
#[group(required = true, multiple = false)]
struct Protocol {
    /// LPP, TS 37.355
    #[arg(long)]
    lpp: bool,
    /// SLPP, TS 38.355
    #[arg(long)]
    slpp: bool,
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("onwai-lpp: {error:#}");
            ExitCode::from(2)
        }
    }
}

fn run(command: Command) -> Result<ExitCode> {
    match command {
        Command::Decode { protocol, hex } => {
            let data = from_hex(&hex)?;
            let json = if protocol.lpp {
                serde_json::to_string_pretty(&lpp::decode(&data)?)?
            } else {
                serde_json::to_string_pretty(&slpp::decode(&data)?)?
            };
            println!("{json}");
        }
        Command::Check { protocol, hex } => return check(protocol, &from_hex(&hex)?),
        Command::Encode { protocol, file } => {
            let text = read(&file)?;
            let octets = if protocol.lpp {
                lpp::encode(&serde_json::from_str::<lpp::LPPMessage>(&text)?)?
            } else {
                slpp::encode(&serde_json::from_str::<slpp::SLPPMessage>(&text)?)?
            };
            println!("{}", to_hex(&octets));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn check(protocol: Protocol, data: &[u8]) -> Result<ExitCode> {
    let (decoded, reply) = if protocol.lpp {
        match lpp::decode(data) {
            Ok(message) => (Ok(lpp::check(&message)?), None),
            Err(fault) => (
                Err(fault),
                lpp::error_reply(data)
                    .map(|m| lpp::encode(&m))
                    .transpose()?,
            ),
        }
    } else {
        match slpp::decode(data) {
            Ok(message) => (Ok(slpp::check(&message)?), None),
            Err(fault) => (
                Err(fault),
                slpp::error_reply(data)
                    .map(|m| slpp::encode(&m))
                    .transpose()?,
            ),
        }
    };
    Ok(match decoded {
        Ok(findings) => report(&findings),
        Err(fault) => {
            println!("error: does not decode: {fault}");
            match reply {
                Some(octets) => println!("reply of 5.4.3: {}", to_hex(&octets)),
                None => println!("no reply: an Error or Abort message is discarded"),
            }
            ExitCode::FAILURE
        }
    })
}

fn report(findings: &[Finding]) -> ExitCode {
    for finding in findings {
        println!("{finding}");
    }
    if findings.is_empty() {
        println!("no findings");
    }
    if findings.iter().any(|f| f.severity == Severity::Error) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn read(file: &Path) -> Result<String> {
    if file == Path::new("-") {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        return Ok(text);
    }
    std::fs::read_to_string(file).with_context(|| format!("cannot read {}", file.display()))
}

fn from_hex(words: &[String]) -> Result<Vec<u8>> {
    let digits: Vec<char> = words
        .iter()
        .flat_map(|w| w.chars())
        .filter(|c| !c.is_whitespace() && *c != ':')
        .collect();
    if digits.is_empty() {
        bail!("no message: give it as hex");
    }
    if !digits.len().is_multiple_of(2) {
        bail!("an odd number of hex digits");
    }
    digits
        .chunks(2)
        .map(|pair| u8::from_str_radix(&pair.iter().collect::<String>(), 16).context("not hex"))
        .collect()
}

fn to_hex(octets: &[u8]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}
