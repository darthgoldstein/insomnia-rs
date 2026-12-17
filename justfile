# Local equivalents of the CI jobs. Install `just` (https://just.systems) and run `just ci`.
toolchain := "nightly-2026-12-16"

default: ci

fmt:
    cargo fmt --all -- --check

lint:
    cargo clippy --all-targets -- -D warnings

test:
    cargo test --locked

deny:
    cargo deny check

cov:
    cargo llvm-cov --summary-only

screenshots:
    cargo build --features screenshots

ci: fmt lint test deny
