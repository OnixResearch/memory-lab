# Evaluate NeurOWL-style ontology abduction (`arXiv:2607.15776`) and BFO continuant/occurrent separation on delayed-evidence revision (#24, default-off)

## Why

Delayed evidence in persistent agent memory (`#12`) creates two distinct failure modes when combining incomplete ontologies with abductive reasoning:
1. **Conflating BFO SNAP Continuants with SPAN Occurrents:** Enduring entities (`Continuant`) undergo mutable state transitions across half-open valid-time intervals `[valid_from, valid_to)`, whereas historical processes and events (`Occurrent`) are immutable world records that must not be silently overwritten in-place by delayed revisions (only annotated or retracted with explicit audit lineage).
2. **Zombie Abducted Bridge Axioms:** NeurOWL-style ontology abduction (`arXiv:2607.15776`) fills gaps in incomplete ontologies by abducing bridge axioms, but without premise-linked justification tracking, superseding or denying a supporting premise leaves stale abducted bridge axioms and downstream derived conclusions active as zombie knowledge.

Issue `#24` evaluates BFO SNAP/SPAN continuant/occurrent separation combined with sound bridge-axiom abduction and transitive premise-retraction cascades under correction-retraction and delayed-evidence bitemporal revision (`#12`).

## Honest Execution Boundary

- Offline runs execute pure dependency-free Rust **bounded contract harnesses** (`execution_boundary = "bounded_contract_harness"`) implementing BFO SNAP/SPAN continuant vs. occurrent separation, sound NeurOWL-style bridge abduction, premise-linked justification tracking, and transitive retraction/bitemporal re-evaluation.
- `arXiv:2607.15776` and BFO SNAP/SPAN are logged in `docs/source-review.md` strictly as related work beside `#12` with `claim_status = "unverified_non_gating"`. No upstream code was copied, no commit SHA is fabricated, and no live external NeurOWL LLM/neural abducer is executed offline (`external_neurowl_llm_abducer_unavailable`, `unavailable_external_runtime`).
- Physical timing, memory, and hardware telemetry remain explicitly `unavailable`.
- `NeurowlBfoConfig::default()` sets `enabled = false`. All prior suites, `Cargo.toml`, `Cargo.lock`, `flake.nix`, `flake.lock`, and all prior `evidence/` directories remain completely untouched.

## What changes

- Log `arXiv:2607.15776` and BFO SNAP/SPAN in `docs/source-review.md` strictly as `unverified_non_gating` related work beside `#12`.
- Add pure deterministic domain, BFO SNAP/SPAN category separation, `DeductiveRule` + `CandidateBridgeAxiom` abduction schema, default-off `NeurowlBfoConfig`, independent correction-abduction and bitemporal replay oracles, visible-input SHA-256 digests, and accounting in `src/neurowl_bfo.rs`.
- Add deterministic correction-abduction and delayed-evidence bitemporal (`#12`) suites in `src/neurowl_bfo_fixture.rs`.
- Add 6 comparison arms (`neurowl_bfo_premise_tracked`, `neurowl_abduction_untracked_sticky`, `flat_no_bfo_separation`, `strict_deductive_no_abduction`, `active_records_baseline`, `external_neurowl_llm_abducer_unavailable`) and 8 executable negative controls in `src/neurowl_bfo_adapters.rs`.
- Add deterministic JSON/Markdown renderer in `src/render_neurowl_bfo.rs` and wire `memory-lab neurowl-bfo-abduction-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
- Add integration & CLI determinism tests (`tests/neurowl_bfo.rs`, `tests/cli.rs`), update `README.md` and `openspec/README.md`, and retain 2-run byte-identical evidence under `evidence/neurowl-bfo-abduction-comparison/`.
