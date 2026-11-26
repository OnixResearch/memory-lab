# Design: Pinned Mneme & Memory IR adapters and matched comparison (#1, #2, #3)

## Architecture

- **`src/mneme_memory_ir.rs` (pure functional core):**
  - `PinnedBackendPin`: binds `backend_name`, `repository`, `pinned_commit`, `inspected_surfaces`, `execution_mode` (`ExecutedNativeBinary | BoundedContractHarness`), `adapter_revision`, `maintenance_policy` (optional, explicit for Memory IR), and `workspace_scope_id` (unique per arm).
  - `SharedEvent`: `Assert { id, key, value, scope, source_id, provenance_span, epoch }` | `Retract { id, epoch }` | `DeclareDecision { decision_id, key, required_value, justification_ids, is_derived_rule }`.
  - `SharedQuery`: `FactQuery` (core correction/retraction/conflict/independent-support/unaffected/unknown/scope) or `DecisionImpactQuery` (Mneme #20 consumer slice: surviving justification, final-support withdrawal, conflict, shared-source copies, unaffected decision, unsupported derived-rule / impact-enumeration).
  - `AdapterVisibleInput`: strictly permitted events up to current checkpoint, current query, target scope, requested epoch, and resource bounds. Computes `visible_input_digest_sha256()` — invariant to evaluator-only hidden expected labels and future checkpoints.
  - `AdapterOutcome`: `Answered { answer, citations, surviving_justifications, state_revision, query_epoch, translation_ops, backend_ops }` | `UnsupportedCapability { capability, detail }` | `UnavailableDependency { reason }` | `Timeout { limit_ms }` | `ExecutionFailure { detail }` | `StaleEpochRefused { requested_epoch, current_epoch }`. None of the execution/capability outcomes ever collapse into semantic `Answer::Unknown`.
  - Independent lab replay oracle: computes exact ground truth, active citations, surviving justifications, and transition eligibility denominators (`refresh`, `preservation`, `stale`) strictly from raw history without calling any adapter or native gold module.
  - Leakage & workspace controls: validates gold-label blindness (perturbing private expected labels yields identical visible digests and deterministic outputs), future-event isolation, wrong-scope rejection, and per-arm fresh workspace isolation (`workspace_id` never shared across arms).
  - Decision verdict: computes explicit `keep` / `revise` / `stop` / `inconclusive_pilot` conclusion with explicit development-pilot disclosure (no held-out/generalization claim).
- **`src/mneme_memory_ir_fixture.rs` (`mneme-memory-ir-comparison-v1`):**
  - Disjoint `development`, `selection`, and `final` query tags (labeled explicitly as development pilot).
  - Covers initial evidence, correction, independent same-value support, final-support withdrawal, conflict & resolution by withdrawal, unaffected facts, unknown facts, cross-scope rejection, stale-epoch query, and all Mneme #20 decision-impact cases (including an explicit unsupported derived-rule impact enumeration case).
- **`src/mneme_memory_ir_adapters.rs`:**
  - `mneme-pinned-contract` (pinned to `OnixResearch/mneme@b274a31eb0776e5415e9aebb52a237c236a577d6` / `OnixResearch/mneme-core@f3b2653be721c1fe182ff957a9d39dad73e7928c`, recording `upstream-observed:*` capability metadata, authored structured ingestion + deterministic answer-blind reading, explicit unsupported derived-rule impact enumeration).
  - `memory-ir-rebuild-contract` (pinned to `OnixResearch/memory-ir@5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`, `MaintenancePolicy::Rebuild`, preserves occurrence IDs, epochs, and conflict sets without collapsing into Mneme semantics).
  - `memory-ir-withhold-contract` (same pin, `MaintenancePolicy::Withhold`, separately named condition).
  - `memory-ir-unplanned-contract` (same pin, `MaintenancePolicy::Unplanned`, raw-retrieval baseline).
  - `latest-assertion-baseline` & `active-records-baseline` (simple baselines on identical admitted histories).
  - `stale-wrapper-negative-control` (intentionally stale native wrapper detected by lab oracle).
  - `mneme-native-binary-unavailable` (`ExecutedNativeBinary` explicitly reporting `UnavailableDependency` offline).
- **Imperative CLI shell:** `mneme-memory-ir-benchmark --out NEW_DIR`.
