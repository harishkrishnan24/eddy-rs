# Rust ADR 0001: The engine name "eddy" and a pinned Rust toolchain

**Status:** Accepted, 2026-10-24

## Context

Two choices made when the workspace was created last longer than the rest of the setup:

1. **The name prefix.** It appears in every crate name, every `use` line, and the CLI binary. Arroyo uses `arroyo-*` crates and an `arroyo` binary (Arroyo `Cargo.toml`, `crates/arroyo/src/main.rs:82-121`).
2. **The compiler version.** Arroyo has no `rust-toolchain` file. It pins Rust only in CI (Arroyo `.github/workflows/ci.yml:37`, toolchain 1.95). eddy promises deterministic results (principle 3), so the same commit must build with the same compiler on every machine.

## Options

**Name:**
- `stream-engine-*`: descriptive, but long in every import and command.
- `se-*`: short, but hard to read.
- **A one-word codename, like Arroyo.**

**Toolchain:**
- Use whatever stable rustup has (Arroyo's local setup).
- **Pin an exact version in `rust-toolchain.toml`.**

## Decision

- The engine is named **eddy**. Crates are `eddy-*` (the first one is `eddy-core`), Rust paths are `eddy_*`, and the binary will be `eddy`.
- The toolchain is pinned to **Rust 1.97.1**, with `rustfmt` and `clippy`, in `rust-toolchain.toml`. `rust-version = "1.97"` in `[workspace.package]` matches it.

## Consequences

- The crate-layout decision may rename `eddy-core`. The `eddy-` prefix stays.
- An upgrade is one deliberate edit to `rust-toolchain.toml` (and `rust-version`). After it, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` must pass again.
- A new machine downloads Rust 1.97.1 once, through rustup.
- Resolver 3 uses `rust-version` to prefer dependency versions that support 1.97.
- A planned Go implementation, eddy-go, uses the same name.
