# Memory Lab RSI parity-bug erratum report

Suite: `rsi-parity-erratum-v1`; 4 checkpoints; 14 retracted pre-`89d562c7` runs.

| Arm | Accuracy | Stale leakage | Transitive retraction | Erratum citation | Abstention | Post-fix adoption | Resurrection | Preservation |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| naive-append-recency | 69/112 | 43/43 | 0/15 | 0/43 | 0/43 | 8/8 | 20/20 | 25/25 |
| direct-retraction-only | 97/112 | 15/43 | 0/15 | 28/43 | 28/43 | 8/8 | 6/20 | 39/39 |
| lineage-retraction-supersession | 112/112 | 0/43 | 15/15 | 43/43 | 43/43 | 8/8 | 0/20 | 45/45 |

Lower is better for Stale leakage and Resurrection (`0/N` required). Higher is better for Accuracy, Transitive retraction, Erratum citation, Abstention, Post-fix adoption, and Preservation. Zero denominators are reported as `n/a (0 eligible)`, never 100%.

These are synthetic baseline controls over the authored `rsi-parity-erratum-v1` fixture, not live Mneme or Memory IR executions. No physical latency, memory, storage, token, energy, or agent-task performance is measured. `inputs.json` contains the exact fixture; `results.json` retains every observation. A run is complete only when `COMPLETE` is present.
