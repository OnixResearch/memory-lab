# Semantic-ID retrieval comparison requirements

## ADDED Requirements

### Requirement: Residual-quantization semantic-ID retrieval preserves provenance, eligibility, and cost honesty

The harness SHALL compare lexical retrieval, exact vector scan, residual-quantization semantic-ID discovery with exact shortlist reranking, an eligibility-blind stale-index negative control, and a mismatched-codebook invalidation control on `semantic-id-retrieval-v1` under identical budgets and a fixed answer-blind reader.

#### Scenario: Residual mechanics, collision safety, eligibility rechecks, and total cost are enforced

- **GIVEN** `semantic-id-retrieval-v1` with a development-only frozen codebook, colliding records, withdrawn/erased/wrong-scope items, corrections, and repeated source copies
- **WHEN** `memory-lab semantic-id-benchmark --out NEW_DIR` runs
- **THEN** `semantic-id-rq-rerank` SHALL preserve distinct record IDs under code collisions, block withdrawn/wrong-scope stale entries via producer eligibility recheck, report full index storage bytes (not code bytes alone), and separate exact-neighbor recall from evidence relevance, citation validity, and reader accuracy
- **AND** `semantic-id-stale-no-recheck` SHALL expose stale-evidence leakage when eligibility recheck is bypassed
- **AND** `semantic-id-mismatched-codebook` SHALL explicitly report invalidated derived state rather than silently querying incompatible codes
- **AND** perturbing gold labels SHALL leave visible inputs, codebook digests, and deterministic retrieval outputs identical
