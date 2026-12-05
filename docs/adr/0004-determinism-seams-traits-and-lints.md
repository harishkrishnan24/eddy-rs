# Rust ADR 0004: Determinism seams are our own traits, and clippy enforces them

**Status:** Accepted, 2026-12-05

## Context

Principle 3 says every distributed bug must reproduce from a seed. So the same seed must give the same run. Four things make two runs with the same input different: the clock, scheduling order, randomness, and I/O.

A std-only demo showed how easily this happens. A 10-line program that sums orders per customer and fires the results with `SystemTime::now()` gave three different outputs in three runs. The cause was the clock, plus `HashMap` iteration order: `RandomState` is "initialized with random keys" (`std/src/hash/random.rs:15-19, 41`).

- **Flink** has seams, but each one is for unit-testing one component: `Clock`/`SystemClock`/`ManualClock` (`flink-core/.../util/clock/Clock.java:40-49`, `SystemClock.java:43-54`, `ManualClock.java:60, 68`); `ProcessingTimeService`, which reads time from its `Clock` (`flink-runtime/.../tasks/ProcessingTimeService.java:34-44`), with `TestProcessingTimeService.setCurrentTime` in tests; `ScheduledExecutor` with `ManuallyTriggeredScheduledExecutor.triggerAll()` (`ScheduledExecutor.java:30`, test `:31, 46`); and `FileSystem` (`FileSystem.java:205, 500`). Randomness has no seam: `RebalancePartitioner.java:42` (`ThreadLocalRandom`) and `ShufflePartitioner.java:36` (unseeded `new Random()`). There is no whole-job simulator.
- **Arroyo** has almost no seams. It calls `SystemTime::now()` directly (`crates/arroyo-operator/src/operator.rs:180, 691, 960`, `context.rs:452`) and `tokio::spawn` directly (`context.rs:900`, `crates/arroyo-worker/src/network_manager.rs:259, 364`). Some randomness is seeded (`crates/arroyo-connectors/src/nexmark/operator.rs:261, 841`, `crates/arroyo-datastream/src/logical.rs:349`) and some is not (`crates/arroyo-operator/src/context.rs:545`, `crates/arroyo-rpc/src/lib.rs:1001`). No `select!` in `crates/` uses `biased;`. Storage goes through `StorageProvider` with `Arc<dyn ObjectStore>` (`crates/arroyo-storage/src/lib.rs:58`).
- **Tokio (1.54.1):** `select!` "randomly picks a branch to check first" unless it starts with `biased;` (`src/macros/select.rs:63-67`). `Builder::rng_seed` exists only with `--cfg tokio_unstable` (`src/runtime/builder.rs:1318-1466`, method at `:1462`). Paused time affects only tokio's `Instant`. "The `Instant` in std continues to work as normal" (`src/time/clock.rs:96-125`).

## Options

- **A. Our own trait seams, enforced by lints.** Flink's seams, for the whole system. We write the simulator and its fakes.
- **B. Compile-time swap with [madsim](https://github.com/madsim-rs/madsim).** Code calls tokio and tonic normally, and `RUSTFLAGS="--cfg madsim"` swaps in simulated crates. Reading the madsim crates showed that in sim mode, madsim-rdkafka is madsim's own client and simulated broker. It "roughly follows the rdkafka API but is NOT exactly the same" and mirrors rdkafka 0.34.0. madsim-aws-sdk-s3 has its own client and server. madsim-tonic has its own transport. madsim-tokio re-exports real tokio for `sync`, `fs`, and `select!`. So B gives ready-made fakes, not real library code under simulation.
- **C. Tokio's test tools only** (current-thread runtime, paused time). Its randomness cannot be seeded on stable, and I/O stays real. This fails principle 3.

## Decision

**A.**

1. **The rule.** Engine crates never read the clock, spawn tasks or threads, make random numbers, or do I/O directly. They never let `HashMap` order or `select!` order reach an output.
2. **How a seam is passed.** As a `dyn` trait in a context object, the way Flink gives an operator its `ProcessingTimeService`. It is not a second generic parameter next to [ADR 0002](0002-record-format-typed-rows-generic-runtime.md)'s `T`. The ADR 0002 prototype measured a predicted `dyn` call at ≈0.7 ns, and clock reads are rare next to records.
3. **Enforcement:**
   - `clippy.toml` sets `disallowed-methods`: `std::time::SystemTime::now`, `std::time::Instant::now`, `std::thread::spawn`. Each has a reason that names this ADR.
   - The workspace `Cargo.toml` sets `[workspace.lints.clippy]` with `disallowed_methods = "deny"` and `iter_over_hash_type = "deny"`.
   - Every crate opts in with `[lints] workspace = true`.

## Proof

With the guard in place, a temporary `SystemTime::now()` (imported with `use`, called by its short name) and a `for` loop over a `HashMap` in `eddy-core` made plain `cargo clippy`, without `-D warnings`, fail with exit 101. Both errors were reported, with this ADR's reason. After the file was restored, clippy exited 0.

## Left for later decisions

- Where the seam traits live: the crate-layout decision. The traits enter the code with their first caller, in the local runtime.
- The scheduler seam: decided with the local runtime (thread or task per subtask) and the deterministic scheduler.
- Bans for `tokio::spawn`, `tokio::select!` (through a wrapper that always starts with `biased;`; `disallowed-macros` can ban a macro but cannot see inside it), and `rand::rng`: added with those crates. A `clippy.toml` path to a crate we do not depend on is an error.
- The storage seam: with checkpoint storage. The network seam: with the network shuffle.

## Consequences

- We write every simulator fake: a Kafka broker, an object store with faults, and a network that drops and delays messages. Each fake is built together with the real connector.
- The lints cover only our crates. Libraries such as rdkafka, object_store, and tonic are never run in the simulator. Each one is replaced whole at our trait boundary.
- `iter_over_hash_type` sees only `for` loops, not iterator chains. The simulator's "same seed, same bytes" check catches the rest.
- Every new crate must add `[lints] workspace = true`.
- Only our production trait implementations touch tokio. So trying a madsim fake behind one trait later stays possible without rewriting the engine. This has not been tested.
