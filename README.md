# eddy

A distributed stream processor written in Rust, built from scratch.

eddy is a personal project to understand how production stream processors work by building one. Its design follows two real engines, [Apache Flink](https://github.com/apache/flink) and [Arroyo](https://github.com/ArroyoSystems/arroyo). For each mechanism (watermarks, keyed state, checkpoint barriers, shuffles, recovery), the project reads how both engines do it in their source code, compares the tradeoffs, and records the choice as a decision record in [`docs/adr/`](docs/adr/).

> **Status: early.** The workspace, the toolchain pin, and the determinism guard are in place, and the first design decisions are recorded. The engine itself is not usable yet.

## What it aims to be

- **The DataStream model from Flink:** typed records, keyed state, timers, event-time windows, joins, and exactly-once checkpoints.
- **The operational model from Arroyo:** a Rust engine, a simple cluster, Arrow and DataFusion for SQL, and state on object storage.
- **A deterministic simulator from the start.** A whole job runs on one thread from a seed, with injected faults. The same seed always gives the same run, so a rare bug can be replayed until it is fixed. Neither Flink nor Arroyo ships one.

## Principles

1. **Exactly-once results.** After a crash and recovery, results equal a run with no crash: no lost records, no double counts.
2. **Event-time correctness.** Results depend on when events happened, not when they arrived. Late and out-of-order data follow explicit rules.
3. **Deterministic testing.** Every distributed bug must reproduce from a seed.
4. **Never silently drop data.** Late data, bad records, and overflow go to a visible place: a side output, a dead-letter path, or an error.
5. **Faithful to Flink and Arroyo.** Every engine mechanism maps to one of them. Only the test harness borrows from other systems.
6. **Cited decisions.** Every claim about how Flink or Arroyo works cites their source code.

When goals conflict, **provable correctness wins** over simplicity, raw performance, and easy state evolution.

## Milestones

Each milestone ends with a working engine.

| # | Milestone | Ships when |
|---|---|---|
| 1 | Core | A windowed event-time job on one machine, killed and restored, gives identical results, proven by the simulator. |
| 2 | Distributed | A job runs across several workers. Kill one mid-stream, and the results equal the run with no failure. |
| 3 | Connectors | Kafka, files and lakehouse, and web and messaging connectors run on one framework. |
| 4 | DataStream-complete | Flink's DataStream feature set: process functions, joins, windows, state backends, CEP. |
| 5 | Operations | Config, CLI, REST, observability, security, deployment, and a monitoring UI. |
| 6 | Batch | The same programs run over bounded data. |
| 7 | SQL | Streaming and batch SQL, UDFs, and the Table API. |
| 8 | Ecosystem | Postgres CDC, a CDC pipeline framework, and more connectors. |

## Decisions so far

| ADR | Decision |
|---|---|
| [0001](docs/adr/0001-engine-name-and-toolchain-pin.md) | The name "eddy" and a pinned Rust toolchain (1.97.1) |
| [0002](docs/adr/0002-record-format-typed-rows-generic-runtime.md) | Typed rows on a runtime that is generic over the payload, chosen by measurement |
| [0003](docs/adr/0003-user-code-delivery-job-binary.md) | The job binary: the user's program is also the worker |
| [0004](docs/adr/0004-determinism-seams-traits-and-lints.md) | Determinism seams as our own traits, enforced by clippy |
| [0005](docs/adr/0005-failure-model-scope-and-labels.md) | Failures have a scope and two labels: who fixes it, and whether to retry |
| [0006](docs/adr/0006-crate-layout-few-crates-one-direction.md) | A few crates with dependencies in one direction, guarded by a test |
| [0007](docs/adr/0007-datastream-borrows-its-environment.md) | A stream borrows its environment, and a stream that nobody reads is an error |

## Building

eddy needs [rustup](https://rustup.rs). The toolchain version comes from `rust-toolchain.toml`, so rustup installs Rust 1.97.1 on the first build.

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Engine code may not read the clock, start threads, or loop over a `HashMap` directly. Clippy fails the build if it does (see [ADR 0004](docs/adr/0004-determinism-seams-traits-and-lints.md)). It also may not call `.unwrap()` outside tests (see [ADR 0005](docs/adr/0005-failure-model-scope-and-labels.md)).

## Layout

```
Cargo.toml            workspace, shared lints
clippy.toml           banned calls and lint settings
rust-toolchain.toml   pinned compiler
crates/eddy/          the API that a user program imports to describe a job
crates/eddy-core/     what every eddy crate shares, and the workspace rules test
docs/adr/             architecture decision records
```

A sibling implementation in Go, **eddy-go**, is planned. It shares the principles and milestones, and makes its own design decisions in Go.
