# Design: NeurOWL ontology abduction + BFO SNAP/SPAN separation (#24)

## Architecture

### Pure Functional Core (`src/neurowl_bfo.rs`, `src/neurowl_bfo_fixture.rs`, `src/neurowl_bfo_adapters.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external dependencies, zero filesystem/clock/env/network I/O, zero global mutable state, zero float `.max()`/`.min()` calls.

1. **Default-Off Guard (`NeurowlBfoConfig`):**
   - `NeurowlBfoConfig::default().enabled == false`, `max_abduction_hops = 3`.
   - `evaluate_neurowl_bfo` and `opt_in_arms` fail closed unless `config.enabled == true`.

2. **BFO SNAP/SPAN Continuant vs. Occurrent Model:**
   - **Continuant (SNAP):** Enduring entities (`svc.*`, `node.*`, `verdict.*`) whose states vary over half-open valid-time intervals `[valid_from, valid_to)` and can be legitimately revised/superseded by delayed evidence.
   - **Occurrent (SPAN):** Time-indexed processes/events (`proc.*`) whose historical occurrence records are immutable; silent overwrite attempts via `supersedes` are blocked and flagged, while explicit audit-lineage actions (`AnnotateOccurrent`, `RetractWithErratum`, `WithdrawFact`, `EraseFact`) preserve lineage without mutating history in-place.

3. **NeurOWL-Style Sound Bridge-Axiom Abduction + Premise-Linked Retraction:**
   - Evaluates `CandidateBridgeAxiom` patterns against active ABox/TBox assertions while enforcing BFO category consistency and `owl:disjointWith` value constraints.
   - Tracks conjunctive `antecedent_premises` so superseding, denying (`RetractWithErratum`), truncating (`TruncateValidTime`), withdrawing (`WithdrawFact`), or erasing (`EraseFact`) ANY single supporting premise cleanly retracts the abducted bridge axiom and cascades retraction to downstream `DeriveConclusion` facts.
   - Fresh valid premises arriving later cleanly re-enable valid bridge abductions.

4. **Six Comparison Arms (5 `bounded_contract_harness` + 1 `unavailable_external_runtime`):**
   - `neurowl_bfo_premise_tracked`: BFO SNAP/SPAN separation + sound bridge abduction + transitive premise-retraction cascade.
   - `neurowl_abduction_untracked_sticky`: Negative control materializing abducted bridges without premise-linked retraction tracking, leaking zombie abducted axioms when premises change.
   - `flat_no_bfo_separation`: Negative control conflating immutable Occurrents with mutable Continuants, silently overwriting past event records on delayed evidence.
   - `strict_deductive_no_abduction`: Sound BFO SNAP/SPAN + deductive TBox baseline without bridge abduction (0 zombie leaks, 0 occurrent violations, 0 abducted bridge recall).
   - `active_records_baseline`: Direct active-record store without abduction, cascade, BFO occurrent protection, or `as_of_tx_rev` history (`UnsupportedHistory`).
   - `external_neurowl_llm_abducer_unavailable`: Explicit `unavailable_external_runtime` slot for live external NeurOWL LLM/neural ontology abduction (`arXiv:2607.15776`).

5. **Gold-Label Blindness, Exact Accounting, and Eight Executable Negative Controls:**
   - Adapters receive only visible events/queries; mutating `hidden_label` leaves visible SHA-256 digests and arm outputs bit-identical.
   - Explicit accounting for abducted bridge precision/recall, clean abduction retraction rate, zombie abducted axiom leaks, occurrent immutability violations, delayed-evidence revision accuracy, provenance, and 8 negative controls (`nc_01`..`nc_08`).

### Imperative Shell (`src/render_neurowl_bfo.rs`, `src/main.rs`)

- CLI subcommand: `memory-lab neurowl-bfo-abduction-benchmark --out NEW_DIRECTORY`.
- Writes deterministic `inputs.json`, `results.json`, `summary.md`, and empty 0-byte `COMPLETE` marker last; refuses to overwrite existing directories; emits zero host-local paths.
