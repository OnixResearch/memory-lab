# Phoenix semantic-ID retrieval comparison under changing evidence (#8)

## Why

Residual-quantization semantic IDs (referenced against `xai-org/x-algorithm@30647a85a20cbdd114169beb9973680c4dc4f401`: `sid_codebook.py`, `sid_assign.py`, `mm_encoder.py`) assign hierarchical discrete centroid codes stage by stage. Under persistent memory with changing evidence, a semantic code is strictly an approximate retrieval feature—never a canonical identity, independent corroboration, or truth label. Collisions must never merge distinct records, stale codes must never resurrect withdrawn/erased/wrong-scope evidence, and code bytes alone must not be reported as total index size.

This change implements Memory Lab issue #8: a deterministic, offline-qualified semantic-ID retrieval benchmark (`semantic-id-retrieval-v1`) built under #4's answer-blind retrieval/reader boundary and #5's exact cost accounting, comparing lexical retrieval, exact vector scan, residual-quantization semantic-ID discovery with exact shortlist reranking, an eligibility-blind stale-index negative control, and a mismatched encoder/codebook invalidation control.

## What changes

- Add pure deterministic residual-quantization K-means codebook fitting (frozen strictly on the declared development population), stage-by-stage assignment/reconstruction, collision-safe indexing, producer-owned eligibility rechecking, derived-state revision binding, decoupled retrieval/reader metrics, and full storage/compute cost accounting (`src/semantic_id.rs`), canonical fixture (`src/semantic_id_fixture.rs`), and 5 arms (`src/semantic_id_adapters.rs`).
- Add CLI subcommand `memory-lab semantic-id-benchmark --out NEW_DIR` writing deterministic `inputs.json`, `results.json`, `summary.md`, and empty `COMPLETE` last.
- Add unit tests for independently calculated residual/code mechanics, collision-non-aliasing, gold-label blindness, withdrawn/erased/wrong-scope filtering, codebook/encoder invalidation, storage breakdown, and CLI 2-run determinism.
- Retain deterministic evidence under `evidence/semantic-id-retrieval/`.
