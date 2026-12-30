# Coverage-guided fuzzing

Needs a nightly toolchain and `cargo-fuzz`, neither part of the pinned toolchain:

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked --version 0.13.2
```

Seed the corpus from the committed vectors (the corpus is git-ignored), then run a target. The first build takes about ten
minutes: the generated types are large.

```sh
python3 -I tools/fuzz_seeds.py
cargo +nightly fuzz run lpp_message -- -max_total_time=300 -max_len=4096
```

| Target | Input | Properties |
|---|---|---|
| `lpp_message`, `slpp_message` | an encoded message | nothing panics; what decodes encodes, and that encoding is a fixed point; it can be checked and survives JSON; the error reply to what does not decode encodes and decodes |
| `types` | 2 octets choosing a generated type, then its encoding | what decodes encodes to octets that are a fixed point |
| `json` | text | parsing and encoding never panic; what encodes decodes |

A crash is saved in `fuzz/artifacts/`; reproduce it with `cargo +nightly fuzz run <target> fuzz/artifacts/<target>/<file>`,
fix the code and add the input as a test.
