# Contributing

Please read [`README.md`](README.md) (scope, layout, checklist) and [`CLAUDE.md`](CLAUDE.md) (the rules of the repo, for any
contributor) first. Open an issue before growing the scope.

## Before you open a pull request
```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
cargo deny check
```
