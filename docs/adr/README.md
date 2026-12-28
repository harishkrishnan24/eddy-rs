# Architecture Decision Records

Each record explains one decision that is expensive to change later: the context, the options, what was decided, and what follows from it.

| ADR | Decision |
|---|---|
| [0001](0001-engine-name-and-toolchain-pin.md) | The engine name "eddy" and a pinned Rust toolchain |
| [0002](0002-record-format-typed-rows-generic-runtime.md) | Typed rows, on a runtime that is generic over the payload |
| [0003](0003-user-code-delivery-job-binary.md) | The job binary: the user's program is also the worker |
| [0004](0004-determinism-seams-traits-and-lints.md) | Determinism seams are our own traits, and clippy enforces them |
| [0005](0005-failure-model-scope-and-labels.md) | Every failure says where it happened, who fixes it, and whether to retry |
| [0006](0006-crate-layout-few-crates-one-direction.md) | A few crates, dependencies in one direction, and a test that guards them |
| [0007](0007-datastream-borrows-its-environment.md) | A stream borrows its environment, and `build` rejects a stream that nobody reads |

## How citations work

Every claim about how Flink or Arroyo works cites a file in their source code at a fixed commit:

- **Flink:** [apache/flink](https://github.com/apache/flink) at `371ba17` (2.4-SNAPSHOT). Paths start at the repository root, for example `flink-core/src/main/java/...`. Long paths are shortened with `...`.
- **Arroyo:** [ArroyoSystems/arroyo](https://github.com/ArroyoSystems/arroyo) at `18c203d` (0.17.0-dev). Paths start at `crates/`.
- **Rust std and tokio:** the installed source of the named version.

"Principle N" and "milestone N" refer to the [README](../../README.md).
