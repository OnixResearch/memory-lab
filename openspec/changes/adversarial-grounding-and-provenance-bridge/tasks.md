# Tasks

## Phase 1 — Domain, Perturbation Taxonomy & Provenance Tag
- [ ] Add `src/adversarial_grounding.rs` with default-off `AdversarialGroundingConfig` (`enabled = false`), fixed-point provenance-semiring tags (`BTreeSet<SourceId>` + `u16` basis points), intake perturbation vocabulary, visible-input SHA-256 digests, and independent replay oracles.
- [ ] Add deterministic adversarial grounding & provenance-bridge suites in `src/adversarial_grounding_fixture.rs` covering coreference/entity-split retraction leaks, paraphrase noise, silent schema drift, and conflicting continuous-confidence corroboration/retraction.

## Phase 2 — Arms, Negative Controls & CLI Wiring
- [ ] Implement pure-Rust comparison arms (`guarded_canonical_provenance_intake`, `naive_surface_id_intake`, `binary_threshold_only_intake`, `no_schema_drift_guard_intake`, `external_llm_grounder_unavailable`) and executable negative controls in `src/adversarial_grounding_adapters.rs`.
- [ ] Add deterministic JSON/Markdown renderer in `src/render_adversarial_grounding.rs` and wire `memory-lab adversarial-grounding-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.

## Phase 3 — Verification & Retained Evidence
- [ ] Add unit/integration/CLI tests (`tests/adversarial_grounding.rs`, `tests/cli.rs`) asserting default-off fail-closed behavior, zero entity-split retraction leaks, silent-drift quarantine, provenance-retraction exactness, and 2-run byte-identical CLI output.
- [ ] Run `cargo test` and `nix flake check`, update `README.md` and `openspec/README.md`, and retain verified evidence under `evidence/adversarial-grounding-and-provenance-bridge/`.
