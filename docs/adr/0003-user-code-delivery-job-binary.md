# Rust ADR 0003: The job binary — the user's program is also the worker

**Status:** Accepted, 2026-12-02

## Context

The coordinator can send a graph's shape as data. It cannot send a Rust closure: a closure is machine code at an address inside one binary, and another binary has no such code. So we must decide how the user's functions get into a worker process on another machine.

- **Flink ships the code.** The job is a JAR. Flink runs the user's `main()` by reflection (`flink-clients/.../PackagedProgram.java:328-360`), serializes each user function into the graph config under `serializedUDF` (`StreamConfig.java:85, 224`), and uploads the JAR to the blob server (`JobGraph.java:118, 125`). Each TaskManager downloads the JAR and loads it with a new class loader for each job, child-first by default (`CoreOptions.java:67-70`, `BlobLibraryCacheManager.java:262-273`). One TaskManager can run many jobs (session mode).
- **Arroyo sends only data.** A plan operator is an enum name plus config bytes (`crates/arroyo-datastream/src/logical.rs:158-161`). The worker builds it from a `match` on the name (`crates/arroyo-worker/src/engine.rs:903-935`). Workers are the same binary, started with `current_exe()` and the argument `worker` (`crates/arroyo-controller/src/schedulers/mod.rs:161-181`). Only Rust UDFs ship code: a `cdylib` built by a compiler service, loaded with `dlopen` in `unsafe`, called through `extern "C-unwind"` functions that take Arrow C data (`crates/arroyo-operator/src/operator.rs:1288-1340`, `arroyo-udf-host/src/lib.rs:97-120`).
- **[ADR 0002](0002-record-format-typed-rows-generic-runtime.md) limits our choice.** The runtime is generic over the record type `T`. Rust compiles generic code once for each type, so `Channel<Order>` must be compiled together with the user's `Order`. The engine binary cannot contain it.

## Options

- **A. The job binary.** The user's crate links the eddy library and compiles to one executable. As the client, it builds the graph and sends its shape to the coordinator. As a worker, it is started again with `worker`, builds the same graph, and runs only the subtasks the coordinator gives it, chosen by operator ID.
- **B. The job plugin.** The job compiles to a `cdylib`. A long-running eddy worker loads it with `dlopen`, like a Flink TaskManager loads a JAR.

## Decision

**A, the job binary**, for the DataStream API.

- The coordinator is a separate eddy binary. It never links user code. It handles only graph data, so one coordinator can manage jobs from many different job binaries.
- A worker rebuilds the graph and compares a fingerprint of its shape with the client's. On a mismatch it refuses to start (principle 4: fail loudly).
- The fingerprint compares only the client and the workers of one deployment. It never compares two versions of a job. Across versions, state is matched to operators by stable operator IDs, as in Flink's `uid("...")` (`docs/content/docs/ops/upgrading.md:133-137`). Savepoints build on this.

## Why

- It is the only option where the generic typed runtime of ADR 0002 works without `unsafe` and without a C boundary.
- One build means one set of types. There is no compiler or layout mismatch at run time. The Rust Reference says type layout "can be changed with each compilation".
- Each job runs in its own processes, so a crash in one job cannot harm another job.
- The deterministic simulator runs the graph builder in one process, so it tests the same code path as production.
- The tie-breaker in the README: provable correctness wins.

## Measurement (prototype)

A std-only prototype (Rust 1.97.1) showed the core of A. One binary acted as the client and started itself again once per operator, as `worker <op-id> <fingerprint>`. Each worker rebuilt the graph, checked the fingerprint, and ran only its operator: filter(> 1000) gave `None`, `Some(1200)` and `Some(2599)` for the orders 450, 1200 and 2599, and ×2 gave `Some(900)`, `Some(2400)` and `Some(5198)`. When the graph builder used the process ID in an operator ID, every worker refused to start with exit code 2.

The std docs say `DefaultHasher` hashes "should not be relied upon over releases" (`std/src/hash/random.rs:90-91`). This is safe for the fingerprint, because the client and the workers are always the same build. It is not safe for anything stored across versions.

## Consequences

- **A difference from Flink:** no "many jobs in one worker process". eddy's session mode is Arroyo's cluster model: one shared coordinator, with worker processes for each job. 50 small jobs means at least 50 worker processes.
- Every job ships its whole runtime. Job binaries will be cached by a content hash, as Arroyo caches UDF libraries (`crates/arroyo-compiler-service/src/lib.rs:242-247`).
- The user's graph-building code must be deterministic. The engine builds the fingerprint check in, and the simulator adds an invariant for it.
- SQL jobs (milestone 7) use Arroyo's model: the stock eddy binary runs a plan of built-in operators. SQL UDFs use Arroyo's `cdylib` and Arrow C data interface. Neither depends on this decision.
- The Go implementation, eddy-go, decides this question for Go. Go has a `plugin` package, but it needs exactly the same toolchain and source for the program and every plugin.
