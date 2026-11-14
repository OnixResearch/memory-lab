# Memory Lab synthetic baseline report

Suite: `correction-retraction-v1`; 8 checkpoints.

| Arm | Accuracy | Refresh | Preservation | Stale answers |
| --- | --- | --- | --- | --- |
| latest-assertion | 22/24 | 1/3 | 16/16 | 1/5 |
| active-records | 24/24 | 5/5 | 16/16 | 0/5 |

Accuracy counts every query. Refresh counts changed answers whose previous answer was correct. Preservation counts unchanged answers whose previous answer was correct. Stale counts a returned previous expected answer among all changed-query transitions. A zero denominator is undefined, never 100%. Transitions compare successive observations of the same query.

These are synthetic baseline controls, not measurements of Mneme or Memory IR. No physical latency, memory, storage, token, energy, or agent-task performance is measured. The initial runner records suite/package versions but not the source revision; retain the checkout revision separately. `inputs.json` contains the exact fixture. `results.json` retains every query observation. A run is complete only when `COMPLETE` is present.
