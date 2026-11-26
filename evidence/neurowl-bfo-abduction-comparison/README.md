# NeurOWL Ontology Abduction + BFO SNAP/SPAN Separation Evidence (Issue #24)

This directory retains deterministic local verification outputs for the default-off `neurowl-bfo-abduction-comparison-v1` suite (preserving all prior suites, lockfiles, and retained evidence bundles untouched).

- Related work reference beside `#12`: `arXiv:2607.15776` (`https://arxiv.org/abs/2607.15776`) and BFO SNAP/SPAN (continuant vs. occurrent), logged strictly as **`unverified_non_gating`** (no upstream code copied, no upstream commit SHA fabricated, and no author claims promoted as gating targets).
- Honest execution boundary:
  - `default_off_harness = true` (`NeurowlBfoConfig::default().enabled == false`, `max_abduction_hops = 3`)
  - `physical_telemetry_status = "unavailable"`
  - Offline runs execute pure-Rust `bounded_contract_harness` arms evaluating BFO SNAP/SPAN continuant/occurrent immutability and NeurOWL-style sound bridge-axiom abduction with premise-linked retraction cascades across 5 active arms (`neurowl_bfo_premise_tracked`, `neurowl_abduction_untracked_sticky`, `flat_no_bfo_separation`, `strict_deductive_no_abduction`, `active_records_baseline`) plus 8 executable negative controls.
  - Live external NeurOWL LLM/neural ontology abducers remain explicitly separated as `unavailable_external_runtime` (`external_neurowl_llm_abducer_unavailable`).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of `memory-lab neurowl-bfo-abduction-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every retained artifact, exact toolchain versions, check commands, exit codes, and 2-run byte-identical determinism results.
- `COMPLETE`: empty 0-byte completion marker written last.
