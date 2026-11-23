# Memory Lab bitemporal valid-time and knowledge-revision report

Suite: `bitemporal-valid-time-revision-v1`; Oracle: `bitemporal-replay-oracle.v1`; 5 checkpoints; 32 queries per arm.

| Arm | Kind | Query mode | Native history | Overall | Current state | World-time history | Historical knowledge | Delayed correction | Anti-forgery | Future leakage | Policy erasure | Boundary/Unknown | Unsupported |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| single-timestamp-recency | synthetic-baseline | current-revision-only | false | 12/32 | 8/14 | 2/11 | 2/7 | 4/15 | 1/6 | 0/6 | 2/2 | 3/14 | 0 |
| overwrite-in-place-valid-time | synthetic-baseline | current-revision-only | false | 26/32 | 14/14 | 11/11 | 1/7 | 10/15 | 0/6 | 6/6 | 2/2 | 13/14 | 0 |
| valid-time-unsupported-history | synthetic-baseline | current-revision-only | false | 25/32 | 14/14 | 11/11 | 0/7 | 10/15 | 0/6 | 0/6 | 1/2 | 13/14 | 7 |
| fresh-prefix-replay-control | prefix-replay-control | fresh-prefix-replay | false | 32/32 | 14/14 | 11/11 | 7/7 | 15/15 | 6/6 | 0/6 | 2/2 | 14/14 | 0 |
| bitemporal-valid-and-revision | synthetic-baseline | native-historical-query | true | 32/32 | 14/14 | 11/11 | 7/7 | 15/15 | 6/6 | 0/6 | 2/2 | 14/14 | 0 |

Lower is better for Future leakage (`0/N` required). Higher is better for all accuracy, anti-forgery, policy-erasure, and boundary/unknown dimensions. Zero denominators are reported as `n/a (0 eligible)`, never 100%. `Unsupported` counts explicit `UnsupportedHistory` capability outcomes, which are never collapsed into semantic `Unknown` and never dropped from denominators.

`fresh-prefix-replay-control` reconstructs a fresh store from commits `1..=as_of_revision` plus current-store retention erasures; it is explicitly labeled `prefix-replay-control` (`supports_native_historical_revision = false`) and does not establish native historical-query support.

These are synthetic development controls over the authored `bitemporal-valid-time-revision-v1` fixture, not live Mneme, Memory IR, or Graphiti executions. No physical latency, memory, storage, token, energy, or agent-task performance is measured. Effectiveness claims require separately frozen evaluation families. `inputs.json` contains the exact adapter-visible fixture; `results.json` retains every observation, timestamp, revision cutoff, provenance ID, and backend revision. A run is complete only when `COMPLETE` is present.
