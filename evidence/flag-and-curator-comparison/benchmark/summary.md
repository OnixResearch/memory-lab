# Memory Lab Flag-and-Curator vs Direct Working-Agent Writes Report (Issue #18)

Suite: `flag-curator-vs-direct-write-v1` | 4 checkpoints (opt-in suite; `correction-retraction-v1` unchanged)

| Arm | Overall | Corrected | Retracted | Unaffected | Missing | Contradictions | False Consensus | Conflict Surfacing | Curator Latency (cp) | Curator Ops | Unavail |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| direct-write-overwrite | 13/16 | 3/3 | 2/2 | 5/5 | 3/3 | 0 | 3 | 0/3 | 0 | 0 | 0 |
| direct-write-append | 13/16 | 0/3 | 2/2 | 5/5 | 3/3 | 7 | 0 | 3/3 | 0 | 0 | 0 |
| flag-and-curator | 13/16 | 2/3 | 1/2 | 5/5 | 3/3 | 0 | 0 | 3/3 | 4 | 14 | 0 |
| unavailable-model-curator | 0/16 | 0/3 | 0/2 | 0/5 | 0/3 | 0 | 0 | 0/3 | 0 | 0 | 16 |

No LangSmith, Notion, Slack, or paid model accounts are required. Unavailable optional model curators remain explicit and never count as a pass. External blog claims are not restated as general lab findings.
