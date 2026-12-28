# Rust ADR 0007: A stream borrows its environment, and `build` rejects a stream that nobody reads

**Status:** Accepted, 2026-12-28

## Context

A user writes a job as a chain: make an environment, read a source, send the stream to a sink. This code must only write a plan. With the job binary of [ADR 0003](0003-user-code-delivery-job-binary.md), the client and every worker run the same user code. If `from_source` opened a file, each of these processes would open it, and only one of them needs it.

So the environment holds a list of nodes, and each call adds one node to the list. Two questions follow:

1. A stream adds its own sink. How does the stream reach the list?
2. What happens to a stream that nobody reads?

How the references do it:

- **Flink** gives each stream the environment and its own part of the plan (`DataStream.java:113, 115`). Operators and sinks add themselves to the environment's list (`DataStream.java:844`, `DataStreamSink.java:94`). A source does not (`StreamExecutionEnvironment.java:1796-1811`). The graph generator starts from the list and walks back to the inputs (`StreamGraphGenerator.java:262-263, 637-638`). So a source that nobody reads is left out with no message. Only an empty list is an error (`StreamExecutionEnvironment.java:2076-2078`).
- **Arroyo** has no typed API for user programs. Its SQL planner builds the graph (`crates/arroyo-planner/src/builder.rs:337, 341`). A query with no sink gets a preview sink (`crates/arroyo-planner/src/lib.rs:954-962`).

## Options

How a stream reaches the list:

- **A. Borrow the environment.** The stream holds `&'env Environment`.
- **B. Share the list.** The environment and each stream hold an `Rc` to it. A check at run time finds a call that comes too late.
- **C. As Flink.** Each stream holds its own part of the plan, and only sinks and operators join the list.
- **D. Pass the environment to each call.** The stream is only an id.

What `build` does with a stream that nobody reads: return an error, leave it out, or add a preview sink.

## Decision

**A, and `build` returns an error with the name of the stream.**

```rust
let env = Environment::new();
let orders = env.from_source("orders", source);
orders.sink_to("print", sink);
let graph = env.build()?;
```

1. **`Environment` owns the list of nodes.** A `DataStream<'env, T>` holds a reference to the environment, the id of its node, and the item type `T`.
2. **`build(self)` consumes the environment.** No stream can be used after it.
3. **The id of a node is its position in the list.** There is no global counter. The same program gives the same ids in every process.
4. **`from_source` adds the source to the list immediately,** so `build` can see a source that nobody reads.
5. **A source and a sink are descriptions.** Building a graph never opens one.
6. **The graph is plain data in `eddy-core`.** `Environment` and `DataStream` are in the new crate `eddy`, as [ADR 0006](0006-crate-layout-few-crates-one-direction.md) says.

## Why

- **Not B:** a sink that is added after `build` compiles. The user sees the mistake only when the program runs.
- **Not C:** a forgotten source and a late sink are both lost with no message. This breaks principle 4.
- **Not D:** a stream that is used with the wrong environment connects to the wrong node with no message.
- **A has one failure, and the compiler reports it:** one struct cannot own both an environment and its stream. The struct can borrow the environment.
- **An error for an unread stream:** a forgotten sink looks the same as a source that is not needed. Only the user knows which one it is. A sink that discards its records says it clearly.
- **Not a preview sink:** the engine would add a node that the user did not write, and a forgotten sink would look like a working job.

## Measurement (prototype)

Each design was built and run against the same cases (Rust 1.97.1).

| Case | A | B | C | D |
|---|---|---|---|---|
| `build` opens nothing | yes | yes | yes | yes |
| One stream can have two sinks | yes | yes | yes | yes |
| Two streams can be alive at the same time | yes | yes | yes | yes |
| A helper function can take and return a stream | yes | yes | yes | yes |
| A sink of the wrong type does not compile | yes | yes | yes | yes |
| Ids are the same in each build and on each thread | yes | yes | yes | yes |
| A source that nobody reads is found | yes | yes | **no** | yes |
| A sink after `build` does not compile | yes | **no** | **no** | yes |
| A sink cannot join the wrong environment | yes | yes | yes | **no** |
| One struct can own the environment and a stream | **no** | yes | yes | yes |

- In A, the late sink and the struct that owns both fail with E0505.
- In B, the late sink panics with "this graph is already built" (exit 101).
- A form of A with `&mut Environment` was also tried. It fails with E0499 when two streams are alive, so the environment uses a `RefCell` and the stream holds a shared reference.

## Left for later decisions

- How the plan holds the user's code. Today a node has only a name, a kind, and its inputs.
- How a job starts to run.
- The `open` step of a source and a sink. It enters with the runtime, which is its first caller.

## Consequences

- User code shows a lifetime when it names the type of a stream, for example `DataStream<'_, Order>`.
- An `Environment` stays on one thread while the graph is built, because of the `RefCell`.
- A call that joins two streams must check that both come from the same environment.
- A user who wants to drop records on purpose needs a sink that discards them.
- `eddy` gets its first library dependency, `thiserror`, for the typed error that [ADR 0005](0005-failure-model-scope-and-labels.md) asks for.
