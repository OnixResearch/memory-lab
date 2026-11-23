# Memory Lab adapter transcript qualification report

Suite: `rsi-parity-erratum-v1`
Adapter: `mneme-adapter-unexecuted` (backend: `mneme`, adapter_revision: `unexecuted-contract-check`, backend_revision: `unexecuted-contract-check`)
Availability: `unavailable`
Qualification verdict: **`unavailable`**

## Execution outcomes

- Answered: `0`
- Unsupported: `0`
- Error: `0`
- Timeout: `0`

## Metrics

| Accuracy | Stale leakage | Transitive retraction | Erratum citation | Abstention | Post-fix adoption | Resurrection | Preservation |
| --- | --- | --- | --- | --- | --- | --- | --- |
| n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) |

## Qualification gates

| Gate | Passed | Detail |
| --- | --- | --- |
| availability_and_execution | false | adapter is unavailable: live mneme execution not performed in synthetic qualification check |

This report validates an input transcript against the independent `rsi-parity-erratum-v1` replay oracle. It does not execute an external memory backend in-process and is evidence of live Mneme execution only when the pinned Mneme revision actually produced the submitted transcript. A run is complete only when `COMPLETE` is present.
