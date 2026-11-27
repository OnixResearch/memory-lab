# Evaluate adversarial intake grounding and probabilistic provenance bridging over SHACL/OWL/BFO retraction (#proposed, default-off)

## Why

Closed issues `#23` (`ontology_shacl.rs`) and `#24` (`neurowl_bfo.rs`) verified `100%` correction-retraction and bitemporal zero-leak guarantees on clean, pre-canonicalized synthetic inputs (`17/17`, `13/13`, `29/29`, `17/17`). As highlighted in `onix-insights-mneme/19-external-review-onix-architecture-and-blind-spots-2026-11-26.adoc`, real neuro-symbolic agent deployments fail overwhelmingly at two boundaries outside the clean inner engine:

1. **The intake membrane (symbol-grounding / entity-splitting leaks):** When noisy logs, paraphrased observations, or coreference ambiguity map two mentions of the same underlying entity onto *two distinct BFO continuant IDs*, retracting Entity A leaves Entity B silently leaking the retracted fact — bypassing every inner SHACL/OWL/BFO retraction check. Similarly, silent schema drift at ingestion can pass syntactically valid triples that carry stale semantics.
2. **Continuous-to-symbolic cliff (missing probabilistic provenance bridge):** Continuous `rsi-lab` reflex logits / confidence scores currently hit a hard binary wall at `memory-lab` ingestion (assert hard fact vs. abstain/escalate). While `mneme-core` already implements Provenance Semirings ($K$-relations) and DBSP Z-sets (`onix-insights-mneme/14`), `memory-lab` has no evaluation harness testing whether carrying calibrated provenance/trust bounds alongside exact dependency lineage preserves zero-leak retraction while avoiding premature binary discretization under noisy conflicting evidence.

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`), deterministically simulating noisy intake perturbations (coreference splits, paraphrases, silent schema drift, partial observations) and provenance-semiring tagged assertions/retractions.
- External neural/LLM intake extractors and external probabilistic Datalog engines (e.g., `Scallop`, hosted LLMs) remain strictly separated as `unavailable_external_runtime`, and external references are logged strictly as `unverified_non_gating`.
- Physical timing, memory, token cost, and hardware telemetry stay explicitly `unavailable`.
- `AdversarialGroundingConfig::default()` sets `enabled = false`. All prior suites, `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What Changes

- Add pure deterministic domain, perturbation taxonomy (coreference split, paraphrase alias, silent schema drift, partial observation, conflicting weighted observations), provenance-semiring tag (`lineage` + calibrated confidence/trust bound), default-off `AdversarialGroundingConfig`, and independent replay oracles in `src/adversarial_grounding.rs`.
- Add deterministic adversarial grounding & provenance-bridge fixture suites in `src/adversarial_grounding_fixture.rs`, explicitly testing:
  - Entity-splitting retraction leak detection & canonical alias resolution (preventing Entity B from leaking after Entity A is retracted or erased).
  - Silent schema-drift quarantine (detecting unit/field-meaning shifts that still satisfy static types).
  - Provenance-semiring confidence propagation and exact dependency retraction (retracting one supporting source lowers/removes derived weight without leaking retracted lineage or discarding independent corroborating support).
- Add pure-Rust comparison arms in `src/adversarial_grounding_adapters.rs` (canonicalizing + provenance-tracked guarded intake vs. naive string-ID intake vs. binary-threshold-only intake vs. `external_llm_grounder_unavailable`) plus executable negative controls.
- Add deterministic JSON/Markdown renderer in `src/render_adversarial_grounding.rs`, wire `memory-lab adversarial-grounding-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`, and retain 2-run byte-identical evidence under `evidence/adversarial-grounding-and-provenance-bridge/`.
