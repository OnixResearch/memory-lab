# Phoenix Semantic-ID Retrieval Comparison Report (#8)

Suite: `semantic-id-retrieval-v1`; encoder `frozen-fixed-point-enc.v1`; Phoenix reference `xai-org/x-algorithm@30647a85a20c`; codebook levels=2; collision buckets=2.
Codebook digest: `6c278ecb17d9ead53f44d027a0e0e5b21593088517ffe1b667646ac6a760b8a6`.
Verdict: `inconclusive_bounded_offline_qualification_no_default_policy_change`.

| Arm | Neighbor Recall@k | Evidence Recall | Citation Valid | Correction | Stale Leakage | Reader Acc | Invalidated | Code B | Total Index B | Search Ops |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| lexical-retrieval | 5/10 | 6/6 | 6/6 | 2/2 | 0/6 | 6/6 | 0 | 0 | 618 | 60 |
| exact-vector-scan | 8/10 | 5/6 | 6/6 | 1/2 | 0/6 | 4/6 | 0 | 0 | 410 | 30 |
| semantic-id-rq-rerank | 8/10 | 5/6 | 6/6 | 1/2 | 0/6 | 4/6 | 0 | 18 | 789 | 60 |
| semantic-id-stale-no-recheck | 7/10 | 5/6 | 4/6 | 1/2 | 3/6 | 3/6 | 0 | 18 | 789 | 65 |
| semantic-id-mismatched-codebook | 0/10 | 0/6 | n/a (0 eligible) | 0/2 | 0/6 | 0/6 | 6 | 18 | 789 | 0 |

Code bytes alone are never reported as total index size; `total_index_bytes` sums codes, codebook, ID/source map, and original vectors retained for exact reranking.
