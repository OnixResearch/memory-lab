# Memory Lab adapter transcript qualification report

Suite: `rsi-parity-erratum-v1`
Adapter: `synthetic-direct-only-control` (backend: `synthetic-qualification-control`, adapter_revision: `memory-lab-0.1.0-synthetic`, backend_revision: `synthetic-control-v1`)
Availability: `available`
Qualification verdict: **`failed`**

## Execution outcomes

- Answered: `112`
- Unsupported: `0`
- Error: `0`
- Timeout: `0`

## Metrics

| Accuracy | Stale leakage | Transitive retraction | Erratum citation | Abstention | Post-fix adoption | Resurrection | Preservation |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 97/112 | 15/43 | 0/15 | 28/43 | 28/43 | 8/8 | 6/20 | 39/39 |

## Qualification gates

| Gate | Passed | Detail |
| --- | --- | --- |
| availability_and_execution | true | answered=112/112, unsupported=0, error=0, timeout=0 |
| zero_stale_verdict_leakage | false | leaked=15/43 |
| zero_retracted_resurrection | false | resurrected=6/20 |
| full_transitive_invalidation | false | transitive=0/15 |
| exact_erratum_and_provenance | false | erratum_citation=28/43, exact_accuracy=97/112 |
| postfix_supersession_and_preservation | true | postfix_adoption=8/8, preservation=39/39 |

This report validates an input transcript against the independent `rsi-parity-erratum-v1` replay oracle. It does not execute an external memory backend in-process and is evidence of live Mneme execution only when the pinned Mneme revision actually produced the submitted transcript. A run is complete only when `COMPLETE` is present.
