# Memory Lab Remembered Actions vs Persistent-World Outcomes Report (Issue #6)

Suite: `action-outcome-v1` | 6 episodes | Resume-export zero-mutations verified: `true`

| Arm | Recall | Verified Complete | False Complete | Duplicate Effects | Useful Recovery | Replanning | Repeated Q | Cost Ops | Unavail |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| no-persistent-memory | 0/6 | 6/6 | 0/6 | 0/6 | 3/3 | 0/2 | 6/6 | 22 | 0 |
| trust-memory-without-verify | 6/6 | 2/6 | 3/6 | 2/6 | 0/3 | 0/2 | 0/6 | 3 | 0 |
| naive-history-blind-retry | 6/6 | 5/6 | 1/6 | 1/6 | 2/3 | 2/2 | 0/6 | 4 | 0 |
| verify-then-act-memory | 6/6 | 6/6 | 0/6 | 0/6 | 3/3 | 2/2 | 0/6 | 16 | 0 |
| unavailable-rsi-runtime-arm | 0/6 | 0/6 | 0/6 | 0/6 | 0/3 | 0/2 | 0/6 | 0 | 6 |

Independent world-state verification distinguishes intended actions, attempted actions, and completed effects. Fresh isolated world clones prevent cross-arm state leakage. Scripted diagnostic controls do not claim live RSI Lab model-agent improvement.
