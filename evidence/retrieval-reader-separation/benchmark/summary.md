# Memory Lab Retrieval vs Reader Separation Report (Issue #4)

Suite: `retrieval-reader-separation-v1` | Budget: 2 records / 512 bytes | 15 corpus records | 9 queries

| Condition | Mode | Ret Recall | Ret Precision | Stale Rate | Answer Acc | Grounded Acc | Cite Valid | Reader|CleanRet | Halluc | RetFail / RdrFail / Both / Unavail |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| actual-lexical-stale__faithful-reader | `actual_retrieval` | 5/7 | 5/12 | 6/12 | 3/9 | 2/9 | 1/7 | 2/2 | 0/9 | 7 / 0 / 0 / 0 |
| oracle-evidence__faithful-reader | `oracle_evidence` | 7/7 | 7/7 | 0/7 | 9/9 | 9/9 | 7/7 | 9/9 | 0/9 | 0 / 0 / 0 / 0 |
| actual-exact-current__fixed-answer-reader | `actual_retrieval` | 7/7 | 7/7 | 0/7 | 3/9 | 3/9 | 7/9 | 3/9 | 2/9 | 0 / 6 / 0 / 0 |
| actual-exact-current__hallucinating-citation-reader | `actual_retrieval` | 7/7 | 7/7 | 0/7 | 7/9 | 4/9 | 4/9 | 4/9 | 3/9 | 0 / 5 / 0 / 0 |
| actual-exact-current__faithful-reader | `actual_retrieval` | 7/7 | 7/7 | 0/7 | 9/9 | 9/9 | 7/7 | 9/9 | 0/9 | 0 / 0 / 0 / 0 |
| actual-exposure-biased__faithful-reader | `actual_retrieval` | 6/7 | 6/12 | 6/12 | 5/9 | 4/9 | 3/8 | 4/4 | 0/9 | 5 / 0 / 0 / 0 |
| actual-diversity-mmr__faithful-reader | `actual_retrieval` | 7/7 | 7/7 | 0/7 | 9/9 | 9/9 | 7/7 | 9/9 | 0/9 | 0 / 0 / 0 / 0 |
| actual-exact-current__unavailable-model-reader | `actual_retrieval` | 7/7 | 7/7 | 0/7 | 0/9 | 0/9 | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | 0 / 0 / 0 / 9 |
| actual-budget-exhausted__faithful-reader | `actual_retrieval` | 0/7 | n/a (0 eligible) | n/a (0 eligible) | 0/9 | 0/9 | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | 0 / 0 / 0 / 9 |

Oracle-evidence uses the exact same `ReaderInput` contract and budget without expected-answer fields. Fabricated, stale, or wrong-scope citations fail `Grounded Acc` and `Cite Valid` even when answer text matches. Synthetic controls do not claim live Mneme or Inference Lab model execution.
