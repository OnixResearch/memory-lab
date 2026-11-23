# Memory Lab Compaction Regimes Comparison Report (Issue #15)

Suite: `compaction-regimes-v1` | Budget: max 1024B, threshold 512B, 8 records | 5 checkpoints

| Arm | Overall | Corrected | Retraction | Stale Ret | Unaffected | Missing | Conflict | RetCov | Peak B | CompRuns | CompOps | Overflow |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| full-history-budgeted | 5/17 | 1/4 | 0/3 | 0/7 | 3/6 | 1/3 | 0/1 | 5/17 | 1024 | 0 | 0 | 6 |
| single-action-lossy-reset | 11/17 | 4/4 | 1/3 | 2/7 | 3/6 | 3/3 | 0/1 | 11/17 | 161 | 18 | 36 | 0 |
| single-action-semantic-reset | 17/17 | 4/4 | 3/3 | 0/7 | 6/6 | 3/3 | 1/1 | 17/17 | 265 | 18 | 54 | 0 |
| periodic-threshold-compaction | 17/17 | 4/4 | 3/3 | 0/7 | 6/6 | 3/3 | 1/1 | 17/17 | 748 | 4 | 12 | 0 |
| unavailable-model-compactor | 0/17 | 0/4 | 0/3 | 0/7 | 0/6 | 0/3 | 0/1 | 0/17 | 0 | 0 | 0 | 0 |

Retrieval coverage and fixed-reader accuracy remain decoupled. Deterministic controls evaluate reset-every-action versus periodic-threshold and full-history regimes without claiming external LLM benchmark results.
