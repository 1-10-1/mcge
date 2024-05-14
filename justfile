set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

alias c := check

fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

check:
    cargo check --workspace --all-features

unused:
    cargo --config 'build.rustflags = ["-Wdead_code", "-Wunused_variables", "-Wunused_imports", "-Wunused_mut", "-Wunreachable_pub"]' --config 'target.x86_64-unknown-linux-gnu.rustflags = ["-Wdead_code", "-Wunused_variables", "-Wunused_imports", "-Wunused_mut", "-Wunreachable_pub"]' check --workspace --all-targets --all-features

clippy:
    cargo clippy --workspace --all-features -- -D warnings

deny:
    cargo deny check

machete:
    cargo machete

ci: fmt-check check clippy deny
