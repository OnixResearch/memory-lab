# Mneme & Memory IR Matched Comparison Report (#1, #2, #3)

Suite: `mneme-memory-ir-comparison-v1`; 4 checkpoints, 18 queries.

Pilot disclosure: `development_pilot_bounded_contract_comparison: not a held-out generalization benchmark and not a live native binary execution`.
Live native binary coverage complete: `false`.
Conclusion: `inconclusive_pilot_bounded_contract_only_live_native_binaries_unavailable`.
Physical telemetry: `unavailable_in_deterministic_offline_contract_harness`.

| Arm | Mode | Pinned Commit | Maintenance Policy | Grounded Acc | Refresh | Preservation | Stale | Decision Impact | Unsupported | Unavailable | Trans Ops | Backend Ops |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| mneme-pinned-contract | bounded_contract_harness | `f689b7162380` | n/a | 18/18 | 3/3 | 3/3 | 0/3 | 6/6 | 1 | 0 | 37 | 205 |
| memory-ir-rebuild-contract | bounded_contract_harness | `5c1ee96c47aa` | rebuild | 18/18 | 3/3 | 3/3 | 0/3 | 6/6 | 1 | 0 | 37 | 262 |
| memory-ir-withhold-contract | bounded_contract_harness | `5c1ee96c47aa` | withhold | 14/18 | 1/2 | 2/3 | 0/3 | 4/6 | 1 | 0 | 37 | 246 |
| memory-ir-unplanned-contract | bounded_contract_harness | `5c1ee96c47aa` | unplanned | 11/18 | 0/2 | 2/2 | 1/3 | 3/6 | 1 | 0 | 37 | 214 |
| latest-assertion-baseline | synthetic_baseline | `local-synthe` | n/a | 2/18 | n/a (0 eligible) | n/a (0 eligible) | 1/3 | 1/6 | 6 | 0 | 12 | 12 |
| stale-wrapper-negative-control | synthetic_baseline | `5c1ee96c47aa` | unplanned | 6/18 | 0/1 | 2/2 | 1/3 | 0/6 | 0 | 0 | 18 | 18 |
| mneme-native-binary-unavailable | executed_native_binary | `f689b7162380` | n/a | 0/18 | n/a (0 eligible) | n/a (0 eligible) | 0/3 | 0/6 | 0 | 18 | 0 | 0 |

Bounded contract harnesses pin exact inspected upstream commits without executing live private binaries offline; `mneme-native-binary-unavailable` stays explicitly unavailable and never collapses into semantic `Unknown`. No physical latency, memory, or efficiency claim is made from logical operation counts.
