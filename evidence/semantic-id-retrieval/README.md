# Phoenix Semantic-ID Retrieval Comparison Evidence (Issue #8)

This directory retains deterministic local verification outputs for the bounded
`semantic-id-retrieval-v1` suite referencing
`xai-org/x-algorithm@30647a85a20cbdd114169beb9973680c4dc4f401` (preserving
`correction-retraction-v1` and all prior suites unchanged). It compares lexical
retrieval, exact vector scan, development-frozen residual K-means semantic-ID
discovery with exact shortlist reranking, an eligibility-blind stale-index
negative control, and a mismatched-codebook invalidation control while reporting
total index storage bytes (not code bytes alone).

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab semantic-id-benchmark --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty completion marker written last.
