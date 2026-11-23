# Meta RAM Self-Improving Memory Attribution Report (#14)

Suite: `meta-ram-comparison-v1`; 3 episodes, 10 queries.

Live runtime executed: `false`.
Physical telemetry: `unavailable`.
Disclosure: Grounded in Meta RAM proposal (https://facebookresearch.github.io/RAM/blogs/self_improving_memory; https://github.com/facebookresearch/RAM; https://x.com/jaseweston/status/2122691693543817397) paired with OnixResearch/rsi-lab#104. Author claims are unverified; training/distillation stays in RSI Lab and live model weights are unavailable offline.

| Arm | Mode | Opt Harness | Distilled | Overall Grounded | Dev | Sel | Final | Discovery Ops | Distill Ops | Unavailable |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| base-model-unoptimized-harness | bounded_contract_harness | false | false | 7/10 | 2/2 | 1/2 | 4/6 | 0 | 0 | 0 |
| ram-discovered-harness-base-reader | bounded_contract_harness | true | false | 10/10 | 2/2 | 2/2 | 6/6 | 48 | 0 | 0 |
| ram-distilled-model-unoptimized-harness | bounded_contract_harness | false | true | 9/10 | 2/2 | 2/2 | 5/6 | 48 | 120 | 0 |
| ram-combined-harness-plus-distilled-contract | bounded_contract_harness | true | true | 10/10 | 2/2 | 2/2 | 6/6 | 48 | 120 | 0 |
| active-records-synthetic | synthetic_baseline | false | false | 10/10 | 2/2 | 2/2 | 6/6 | 0 | 0 | 0 |
| latest-assertion-synthetic | synthetic_baseline | false | false | 7/10 | 2/2 | 1/2 | 4/6 | 0 | 0 | 0 |
| ram-live-distilled-weights-unavailable | unavailable_external_runtime | true | true | 0/10 | 0/2 | 0/2 | 0/6 | 0 | 0 | 10 |

## Final-split 2x2 attribution decomposition

- Base hits: 4/6
- Harness-only delta: +2
- Distilled-only delta: +1
- Combined delta: +2
- Interaction delta: -1

