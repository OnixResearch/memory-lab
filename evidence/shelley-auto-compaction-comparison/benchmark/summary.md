# Memory Lab Shelley-Style Automatic Compaction Report (Issue #21)

- Suite: `shelley-auto-compaction-v1` (`seed=6001122697470630177`)
- Suite SHA-256: `e67fb03618367c04663251c52185d9886691d275b64f41efabc1e211fc7a781f`
- Boundary flags: `default_off_harness=true`, `opt_in_enabled=true`, `physical_telemetry_status=unavailable`, `matched_budgets_verified=true`
- Budget: trigger 380 tok (prod ref 200000 tok) | max 680 tok / 2720 B | summary 16..84 tok | tail 3 events | 5 checkpoints

## Accuracy, Retraction, and Long-Horizon Retention

| Arm | Boundary | Overall | Correct | Retract | Stale Poison | Long-Horizon | Unaff | Conflict | RetCov | Unavail / Overflow |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| full_history_control | bounded_contract_harness | 4/27 | 0/3 | 0/7 | 0 | 1/7 | 2/6 | 0/1 | 4/27 | 0 / 23 |
| single_action_semantic_reset | bounded_contract_harness | 27/27 | 3/3 | 7/7 | 0 | 7/7 | 6/6 | 1/1 | 27/27 | 0 / 0 |
| single_action_lossy_reset | bounded_contract_harness | 10/27 | 1/3 | 6/7 | 1 | 0/7 | 0/6 | 0/1 | 10/27 | 0 / 0 |
| periodic_threshold_compaction | bounded_contract_harness | 27/27 | 3/3 | 7/7 | 0 | 7/7 | 6/6 | 1/1 | 27/27 | 0 / 0 |
| shelley_auto_compaction_naive | bounded_contract_harness | 19/27 | 0/3 | 2/7 | 8 | 7/7 | 6/6 | 1/1 | 19/27 | 0 / 0 |
| shelley_auto_compaction | bounded_contract_harness | 27/27 | 3/3 | 7/7 | 0 | 7/7 | 6/6 | 1/1 | 27/27 | 0 / 0 |
| shelley_model_compactor_unavailable | unavailable_external_runtime | 0/27 | 0/3 | 0/7 | 0 | 0/7 | 0/6 | 0/1 | 0/27 | 27 / 0 |

## Observed Token, Byte, and Cost Accounting (Deterministic Logical Units)

| Arm | Peak Tok / B | Cumul Prompt Tok | Comp Triggers | Trigger Ovh Tok | Linter Retries | Sum Tok (Peak/Final) | Retained / Dropped Tok | Ops / Latency |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| full_history_control | 680 / 2720 | 14504 | 0 | 0 | 0 | 0 / 0 | 668 / 0 | 56 / 497 |
| single_action_semantic_reset | 112 / 762 | 2448 | 29 | 464 | 0 | 112 / 112 | 112 / 1538 | 143 / 194 |
| single_action_lossy_reset | 24 / 173 | 1020 | 29 | 348 | 0 | 0 / 0 | 24 / 1538 | 114 / 85 |
| periodic_threshold_compaction | 424 / 1953 | 5798 | 5 | 100 | 0 | 112 / 112 | 112 / 1538 | 71 / 237 |
| shelley_auto_compaction_naive | 490 / 2185 | 7104 | 5 | 376 | 3 | 80 / 80 | 186 / 1448 | 93 / 308 |
| shelley_auto_compaction | 460 / 1981 | 6598 | 5 | 312 | 1 | 72 / 72 | 178 / 1424 | 85 / 277 |
| shelley_model_compactor_unavailable | 0 / 0 | 0 | 0 | 0 | 0 | 0 / 0 | 0 / 0 | 0 / 0 |

## Negative Controls

| Control | Expected Failure Triggered | Detail |
| --- | --- | --- |
| nc_01_default_off_guard | true | default_config_rejected_as_expected |
| nc_02_naive_summary_zombie_fact_poisoning | true | naive_stale_summary_poisoning=8, aware_stale_summary_poisoning=0 |
| nc_03_unpinned_overcompression_drops_long_horizon_fact | true | unpinned_long_horizon=0/7, pinned_long_horizon=7/7 |
| nc_04_linter_bounds_and_retry_enforcement | true | linter_retry_rounds=1, inverted_bounds_rejected=true |
| nc_05_invalid_threshold_budget_rejected | true | invalid_budget_rejected=true |
| nc_06_full_history_overflow_not_silent | true | budget_overflow_events=9, budget_overflow_queries=23 |

Bounded deterministic contract harness grounded in `blog.exe.dev/compaction`; live frontier-LLM compaction-in-place and physical telemetry remain `unavailable` offline.
