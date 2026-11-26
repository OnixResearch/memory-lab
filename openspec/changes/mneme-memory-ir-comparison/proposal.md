# Pinned Mneme and Memory IR adapter boundaries and matched comparison (#1, #2, #3)

## Why

Memory Lab's seed (`correction-retraction-v1`) runs synthetic baselines only. Issues #1, #2, and #3 establish:

1. **#1 (Pinned Mneme adapter boundary):** An isolated adapter contract bound to the inspected `OnixResearch/mneme` commit (`b274a31eb0776e5415e9aebb52a237c236a577d6`, consuming `OnixResearch/mneme-core@f3b2653be721c1fe182ff957a9d39dad73e7928c`), aligned with `docs/evaluation-schema.md` (`mneme.backend-adapter.v1`, `mneme.run-manifest.v1`) and `mneme-eval` (`execution.rs` / `reader.rs`), recording `upstream-observed:*` capability metadata (BLAKE3 default, `bao-tree` verified range reads, DBSP IVM, epistemic provenance semiring, read-only `workspace verify`, and Global-Workspace `#83` read/propose port), explicitly using authored structured ingestion and deterministic answer-blind reading (never relying on `Question.pattern` known-pattern shortcuts), keeping isolated workspaces per run, and separating unavailable/failed/unsupported execution states from semantic `Unknown`.
2. **#2 (Pinned Memory IR adapter boundary):** An isolated adapter contract bound to the inspected `OnixResearch/memory-ir` commit (`5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`), preserving Memory IR's distinct representation (occurrence IDs, checkpoint epochs, `MaintenancePolicy`: `Unplanned`, `Withhold`, `Rebuild`, `RebuildEveryChange`, and epoch-bound queries) without collapsing it into Mneme's model and without ever invoking Memory IR's native `gold.rs` or lab oracle to produce candidate answers.
3. **#3 (First matched Mneme–Memory IR comparison + Mneme #20 decision-impact slice):** A frozen common semantic fragment (`mneme-memory-ir-comparison-v1`) evaluated identically across the pinned Mneme contract arm, separately named Memory IR maintenance-policy arms, simple synthetic baselines, a stale-wrapper negative control, and an unavailable native-binary arm, plus a bounded decision-impact consumer slice (independent surviving justification, final-support withdrawal, conflict, shared-source copies, unaffected decision, and explicit unsupported derived-rule / impact-enumeration boundaries).

## Honest Execution Boundary

Memory Lab has zero external crate dependencies and does not fork Mneme or Memory IR source trees. Consequently, offline seed runs execute **bounded contract harnesses** (`execution_mode = "bounded_contract_harness"`) pinned to exact inspected upstream commits alongside an explicitly `Unavailable` live-binary arm (`execution_mode = "executed_native_binary"`, `availability = "unavailable"`). Reports explicitly distinguish bounded contract harnesses from live executed native binaries and make zero physical latency, memory, or efficiency claims from synthetic logical counters.

## What changes

- Add pure deterministic domain, independent replay oracle, visible-input SHA-256 leakage guards, workspace/epoch isolation checks, and decision-impact qualification (`src/mneme_memory_ir.rs`), frozen common corpus (`src/mneme_memory_ir_fixture.rs`), and pinned adapter harnesses + controls (`src/mneme_memory_ir_adapters.rs`).
- Add CLI subcommand `memory-lab mneme-memory-ir-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add unit, leakage-control, reorder-invariance, stale-epoch/stale-wrapper detection, workspace-isolation, citation-validity, decision-impact, and CLI 2-run determinism tests.
- Retain deterministic evidence under `evidence/mneme-memory-ir-comparison/`.
