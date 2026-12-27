# Rust ADR 0006: A few crates, dependencies in one direction, and a test that guards them

**Status:** Accepted, 2026-12-27

## Context

The engine will grow a runtime, a user API, a coordinator, connectors, and SQL. A crate is the unit that Cargo builds and that other code can depend on. So the crate layout decides which libraries a user's program must compile, and which part of the engine can use which other part.

Cargo rejects a dependency cycle. It accepts every other dependency, also one that points the wrong way.

- **Arroyo** has many crates. Its worker depends on the connectors and the planner (`crates/arroyo-worker/Cargo.toml:15, 17`). It needs them because a plan operator is only a name, and the worker looks the name up (`crates/arroyo-worker/src/engine.rs:903-937`). So each worker carries all 21 connectors (`crates/arroyo-connectors/src/lib.rs:39-65`).
- **Flink** keeps the source and sink contracts in `flink-core`, below the runtime. Its DataStream API is in `flink-runtime`, in the same module as the engine. The runtime depends on one connector, datagen (`flink-runtime/pom.xml:207-211`), for `fromElements` (`StreamExecutionEnvironment.java:833-837`). An architecture test guards the connector rules (`ConnectorRules.java`).
- **eddy** uses the job binary of [ADR 0003](0003-user-code-delivery-job-binary.md). The user's program names `KafkaSource` in its own code and links it. So the engine does not need to know any connector.

## Options

- **A. One crate.**
- **B. One crate with Cargo features** for the heavy parts.
- **C. A few crates**, cut where the heavy libraries or the users are different.
- **D. Many small crates**, as Arroyo has.

## Decision

**C.** The arrow means "uses".

```
user's program ──> eddy ──> eddy-runtime ──> eddy-core
       │                                        ▲
       └────────> eddy-connector-* ─────────────┤
                  eddy-coordinator ─────────────┤
                  eddy-sim ─────────────────────┘
```

| Crate | Holds | May use |
|---|---|---|
| `eddy-core` | records, graph data, errors, and the traits for sources, sinks, and the seams of [ADR 0004](0004-determinism-seams-traits-and-lints.md) | no eddy crate |
| `eddy-runtime` | the engine that runs subtasks | `eddy-core` |
| `eddy` | the DataStream API that users import | `eddy-runtime`, `eddy-core` |
| `eddy-sim` | the simulator's fakes | `eddy-core` |
| `eddy-connector-*` | one external system each | `eddy-core` |
| `eddy-coordinator` | the coordinator, which sees only graph data | `eddy-core` |

1. **A crate enters with its first real code.** There are no empty crates. Today only `eddy-core` exists.
2. **The user API and the engine are separate crates.** `eddy` uses `eddy-runtime`, never the reverse.
3. **The engine never uses a connector.** For SQL, a job has only connector names. The list of connectors then belongs to the top-level `eddy` program, not to the runtime.
4. **Shared traits live in `eddy-core`,** also when only the runtime calls them.
5. **A test guards the direction.** `crates/eddy-core/tests/workspace_rules.rs` holds the list of allowed dependencies and runs with `cargo test`. It also checks that each crate inherits the workspace lints.

## Why

- **Not A:** a job compiles the coordinator's database and every connector's libraries.
- **Not B:** Cargo merges features when it builds a whole workspace. Code that uses a connector then compiles or fails depending on which features are on.
- **Not D:** it passed the same checks as C, with 13 crates and not 7. It adds manifests and public items, and no check needs them.
- **Two crates for the API and the engine:** the reverse dependency becomes a cycle, so Cargo itself rejects it.
- **Traits at the bottom:** a unit test of the runtime that uses `eddy-sim` builds the runtime twice, once as a test and once as a library. If `Clock` lives in the runtime, there are two `Clock` traits, and the fake implements the wrong one.
- **A test, not only review:** a wrong dependency compiles with no warning.

## Measurement (prototype)

All four layouts were built with the same small engine (Rust 1.97.1). Four small crates took the place of the heavy libraries.

| Check | A | B | C | D |
|---|---|---|---|---|
| The workspace compiles | yes | yes | yes | yes |
| A job gets only the libraries it uses | no | yes | yes | yes |
| The coordinator gets only the libraries it uses | no | yes | yes | yes |
| An outside connector gets no heavy library | no | yes | yes | yes |
| After a build of the whole workspace, the job is still small | no | **no** | yes | yes |
| Engine code cannot use a connector unless a manifest allows it | no | **no** | yes | yes |

In layout C:

- `eddy-runtime` using `eddy` failed with a cyclic package dependency (exit 101).
- `Clock` in the runtime failed with E0277, "multiple different versions of crate" (exit 101).
- `eddy-runtime` using `eddy-connector-kafka`, with the line in its manifest, compiled with exit 0. The guard test failed on it: "eddy-runtime may not use eddy-connector-kafka".
- A crate without `[lints] workspace = true` passed clippy with an `.unwrap()` in it. The guard test failed on it.

## Left for later decisions

- Where the code that splits a source runs. Flink runs a connector's split enumerator on the coordinator (`SourceCoordinator.java:252`). eddy's coordinator has no connector code, so this must run inside the job program.
- The crates for formats, RPC, SQL, state backends, and the CLI.

## Consequences

- Each new crate must be added to the list in the guard test. The test fails until it is there.
- The guard reads only `[dependencies]`. It does not see a renamed dependency, a dependency for one target, or a build dependency. It leaves out dev-dependencies on purpose: the runtime's tests use `eddy-sim`.
- Items that `eddy` needs from `eddy-runtime` must be `pub`.
- The guard needs one dev-dependency, `toml`. It is not part of any build that users make.
- `eddy-core` keeps its name.
