# Rust ADR 0005: Every failure says where it happened, who fixes it, and whether to retry

**Status:** Accepted, 2026-12-26

## Context

A stream job runs for months, so parts of it will fail. Before the engine can react, it must know what a failure is. This record defines that. It does not decide how often to restart or which component makes that choice.

- **Flink** has two sizes of failure. A task failure names the failed task, and the failover strategy picks what to restart (`flink-runtime/.../scheduler/DefaultScheduler.java:278-300`, `.../failover/ExecutionFailureHandler.java:183-222`). A global failure restarts every task (`ExecutionFailureHandler.java:135-145`). A lost TaskManager is reported through its connection loss (`.../jobmaster/JobMaster.java:1658-1681`). The label is one bit in practice: an exception class can be marked `NonRecoverableError`, and a class with no mark is recoverable (`.../throwable/ThrowableClassifier.java:34-38`, `ExecutionFailureHandler.java:224-229`).
- **Arroyo** always restarts the whole job (`crates/arroyo-controller/src/states/recovering.rs:186-226`). Its label has two parts: `ErrorDomain` (`User`, `External`, `Internal`) and `RetryHint` (`NoRetry`, `WithBackoff`, `WithBackoffLimited`) (`crates/arroyo-rpc/src/errors.rs:95-102, 147-151`). Every `DataflowError` is turned into one such pair (`errors.rs:253-296`). A panic becomes `InternalOperatorError`, so it is retried until the restart limit (`crates/arroyo-worker/src/engine.rs:787-803`).
- **Rust** can fail with a returned `Err` or with a panic. An `Err` has a type, so code can label it. A panic carries only a message. By default a panic unwinds and can be caught. With `panic = "abort"` it ends the process. Cargo reads this setting only from the root workspace and ignores it in dependencies. With the job binary of [ADR 0003](0003-user-code-delivery-job-binary.md), the root is the user's project, so eddy cannot choose.

## Decision

1. **Two scopes, from Flink.** A failure is either a *task failure*, which names the failed subtasks, or a *global failure*, which belongs to the whole job. At first, both restart the whole job from the last checkpoint. Partial restarts can come later without a change to the error types.
2. **Two labels, from Arroyo.** *Who fixes it*: the user, an external system, or the engine. *Retry*: yes or no.
3. **A failed subtask never continues.** Its state in memory is thrown away, and it restarts from a checkpoint.
4. **A panic is a task failure.** It has no label, so it gets the default: the engine, retry yes.
5. **`panic = "abort"` is allowed.** The dead process is handled as a lost worker.
6. **Engine errors are typed enums**, written with `thiserror`. A `match` on the enum gives the labels. Errors from user functions are kept as the source of the engine error. `anyhow` is not part of the library's API.
7. **`.unwrap()` is banned in engine code.** The workspace sets `unwrap_used = "deny"`, and `clippy.toml` sets `allow-unwrap-in-tests = true`. `.expect("reason")` stays allowed for cases that cannot fail, with the reason as the message.
8. **No error is only logged.** Until there is a policy for bad records, a bad record fails its subtask (principle 4).

## Why

- **Two scopes:** one scope is simpler now, but partial restarts would then change every error type and its callers.
- **Two labels:** one "fatal" bit does not say whose problem it is. No label at all makes a wrong setting use up every retry before the job stops.
- **Never continue:** see the measurement. Continuing after a panic gives wrong results with no error, which breaks principle 1.
- **Allow abort:** the engine must survive a lost process anyway, and the checkpoint keeps the results correct.
- **Typed enums and the lint:** a panic loses its label. Each `.unwrap()` that becomes an `Err` is one failure less to guess about.

## Measurement (prototype)

A std-only prototype (Rust 1.97.1) kept a `count` and a `sum`, and divided by a quantity between the two writes.

- After orders 1200/4 and 450/0, the caught panic left `count: 2, sum: 300`. After one more order, 900/3, the average was 200. The correct average of the two good orders is 300.
- Restarted from a snapshot with a limit of 5 attempts, a failure that went away worked on attempt 3. The divide by zero failed all 5 times.
- Built with `-C panic=abort`, the process ended at the first panic with exit code 134.

The lint was tried on a copy of the workspace. `cargo clippy` failed with exit 101 on `.unwrap()` in `eddy-core` and accepted it in a `#[test]` function.

## Left for later decisions

- How many restarts, how long to wait, and when the count goes back to zero. A count that resets can hide a bug that repeats: Arroyo sets it to 0 after 2 healthy minutes (`crates/arroyo-controller/src/states/leader_running.rs:152-164`), and Flink's default has no limit when checkpoints are on (`RestartStrategyOptions.java:301-305`).
- Restarting only the affected part of a job.
- Which component handles failures, how a lost worker is noticed, and how many failed checkpoints are allowed.
- How a panic is caught at the edge of a subtask: decided with the local runtime.
- Where bad records go.

## Consequences

- The error enum and `thiserror` enter the code with the first code that can fail. The two lint lines are in place now.
- Each new kind of error needs both labels.
- The lint does not find every panic. Indexing, division, and overflow checks can still panic.
- A bug in a user function that panics is retried until the restart limit stops it.
- With one process and `panic = "abort"`, something outside eddy must start the job again.
- The simulator must be able to create each kind of failure: an `Err` with each label, a panic, a lost worker, and a global failure. `cargo test` ignores the `panic` setting, so simulator tests can always catch a panic.
