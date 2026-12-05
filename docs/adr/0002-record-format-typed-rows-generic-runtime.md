# Rust ADR 0002: Typed rows, on a runtime that is generic over the payload

**Status:** Accepted, 2026-11-09

## Context

The record format is what travels along each edge of the dataflow graph. Every operator, channel, state backend, and the SQL layer depend on it. It is expensive to change later.

- **Flink** sends `StreamRecord<T>`: one user value plus a timestamp (`flink-runtime/.../streamrecord/StreamRecord.java:28-37`). Operators get one record per call (`Input.java:42`, `processElement`). In a chain, records pass by direct call (`CopyingChainingOutput.java:65-74`). On the network, records are serialized and packed into 32 KB buffers (`TaskManagerOptions.java:200-203`), flushed at the latest every 100 ms (`ExecutionOptions.java:107-110`). The runtime is generic over `T`. Flink SQL uses the same runtime with `T = RowData` (`BinaryRowData.java`).
- **Arroyo** sends `ArrowMessage::Data(RecordBatch)` (`crates/arroyo-types/src/lib.rs:182-193`). Operators get one batch per call (`crates/arroyo-operator/src/operator.rs:1191`, `process_batch`). Event time is a column (`crates/arroyo-rpc/src/lib.rs:341`). Sources flush at 512 rows or 100 ms (`crates/arroyo-formats/src/lib.rs:12-21`, `default.toml:3-4`). Arroyo has no typed user API. All of its operators are SQL-shaped (`crates/arroyo-datastream/src/logical.rs:28-44`).

eddy needs both a typed DataStream API (milestone 4) and DataFusion SQL (milestone 7).

## Measurement

A prototype ran filter(amount > 1000) → map(amount × 2) → sum over 10 million 24-byte `Copy` orders. It was a `--release` build on an Apple M3 Pro, run 3 times, on one thread, with no channels and no network. Both formats gave the same sum, 47,988,000,000, in every run.

| Variant | Chain, ns per order | Conversion from structs, ns per order |
|---|---|---|
| Typed rows, 3 `dyn` calls per order (indirect calls checked in the assembly) | ≈2.1 | — |
| Arrow, batch of 1 | ≈700–1100 | ≈240 |
| Arrow, batch of 64 | ≈19 | ≈9.5–14 |
| Arrow, batch of 512 | ≈5.5–6.3 | ≈2.7–6.5 |
| Arrow, batch of 4096 | ≈4.5 | ≈3.8–4.9 |

Typed rows were about 2–3 times faster. The row chain makes one pass and allocates nothing. The batch chain writes a new array at each step: the mask, all three filtered columns, and the doubled amounts.

The benchmark does not measure channel cost, wire cost, wide schemas, or SQL operators.

## Options

- **A. Typed rows everywhere.** Flink's DataStream model.
- **B. Arrow batches everywhere.** Arroyo's model.
- **C. A generic runtime with two payloads.** Rows for the DataStream API, `RecordBatch` for SQL.

## Decision

**A, with the runtime generic over the payload `T`.**

- The DataStream API and its operators use typed Rust values. An operator gets one record per call.
- The runtime (channels, watermarks, barriers, checkpoints, the operator chain) moves a `StreamRecord<T>`-like element for any `T`. No runtime code may name a concrete record type.
- The payload for SQL is not decided here. The SQL milestone decides it with SQL benchmarks: typed rows (strict A, Flink's `RowData` model) or `RecordBatch` (which makes the engine option C).

## Consequences

- Milestones 1–6 are the same under A and C. The choice for SQL stays open at low cost.
- Generic code (traits with type parameters) starts with the DataStream API.
- Each channel must not pay a per-message cost for every record. Like Flink, a channel batches records into buffers below the operator level.
- Event time is a field on the element wrapper, not a column.
- Parquet state must convert rows to columns when it writes. This happens at checkpoint time, not per record.
- Overflow: the prototypes used wrapping arithmetic so that the comparison was fair. Engine aggregates must make overflow visible (principle 4).
- If the SQL milestone picks `RecordBatch`, the Table ↔ DataStream seam converts between the two payloads, as Flink's does.
