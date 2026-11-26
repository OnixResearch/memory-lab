# Memory Lab RWKV Retrievability & Decay Comparison Report (Issue #22)

- Suite: `rwkv-retrievability-decay-v1` (`seed=2316539207763230721`, disjoint `training_seed=5871781006564002453`)
- Suite SHA-256: `f55bc46181dd315e8cc5de5f6d1c775256d4b39d972954a90ab9d702a76f866a`
- Training Split SHA-256: `0f0f2139f2fb2232b5a09f49114424180f6828c4a24ba0634a4fc27a5fbaa7f8`
- Boundary flags: `default_off_harness=true`, `opt_in_enabled=true`, `physical_telemetry_status=unavailable`, `matched_budgets_verified=true`
- Matched Retention Budget: max 6 items / 512 B | lookahead 10 ticks | max 512 ops/decision | 5 ECE bins | 5 checkpoints

## Retrievability Calibration (Non-Markovian / Bursty / Multi-Lapse Probes)

| Arm | Boundary | Probes | Brier (bps) | LogLoss (milli) | ECE (bps) | Mean Pred | Empirical |
| --- | --- | --- | --- | --- | --- | --- | --- |
| rwkv_retrievability_predictor | bounded_contract_harness | 62 | 0.2048 (2048) | 0.5859 (586) | 0.0676 (676) | 0.3847 | 0.4194 |
| fsrs_power_law | bounded_contract_harness | 62 | 0.4430 (4430) | 1.5335 (1534) | 0.4783 (4783) | 0.8976 | 0.4194 |
| recency_lru | bounded_contract_harness | 62 | 0.2588 (2588) | 0.7169 (717) | 0.2060 (2060) | 0.4097 | 0.4194 |
| frequency_lfu | bounded_contract_harness | 62 | 0.2507 (2507) | 0.6924 (692) | 0.1196 (1196) | 0.5389 | 0.4194 |
| rwkv_retrievability_untrained | bounded_contract_harness | 62 | 0.2500 (2500) | 0.6931 (693) | 0.0806 (806) | 0.5000 | 0.4194 |
| rwkv_retrievability_no_retraction_guard | bounded_contract_harness | 62 | 0.2048 (2048) | 0.5859 (586) | 0.0676 (676) | 0.3847 | 0.4194 |
| rwkv_external_anki_checkpoint_unavailable | unavailable_external_runtime | 0 | n/a (n/a) | n/a (n/a) | n/a (n/a) | n/a | n/a |

## Retained-Memory Recall & Retraction Safety Under Matched Budget

| Arm | Overall | Spaced Long-Horizon | Corrected | Retracted | Resurrected | Conflict | Missing | RetCov | Unavail / Overflow |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| rwkv_retrievability_predictor | 20/20 | 10/10 | 3/3 | 3/3 | 0 | 2/2 | 2/2 | 20/20 | 0 / 0 |
| fsrs_power_law | 20/20 | 10/10 | 3/3 | 3/3 | 0 | 2/2 | 2/2 | 20/20 | 0 / 0 |
| recency_lru | 11/20 | 3/10 | 3/3 | 3/3 | 0 | 0/2 | 2/2 | 11/20 | 0 / 0 |
| frequency_lfu | 16/20 | 9/10 | 0/3 | 3/3 | 0 | 2/2 | 2/2 | 16/20 | 0 / 0 |
| rwkv_retrievability_untrained | 9/20 | 3/10 | 1/3 | 3/3 | 0 | 0/2 | 2/2 | 9/20 | 0 / 0 |
| rwkv_retrievability_no_retraction_guard | 19/20 | 10/10 | 3/3 | 2/3 | 1 | 2/2 | 2/2 | 19/20 | 0 / 0 |
| rwkv_external_anki_checkpoint_unavailable | 0/20 | 0/10 | 0/3 | 0/3 | 0 | 0/2 | 0/2 | 0/20 | 20 / 0 |

## Observed Compute & Per-Item State Accounting (Deterministic Logical Units)

| Arm | State B/item | Peak State B | Peak Items / B | Evictions | Evict Decisions | Evict Ops/Dec (milli) | Total Ops | Tombstones |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| rwkv_retrievability_predictor | 168 | 3304 | 6 / 292 | 13 | 13 | 112000 | 3568 | 2 |
| fsrs_power_law | 24 | 712 | 6 / 292 | 13 | 13 | 28000 | 990 | 2 |
| recency_lru | 16 | 584 | 6 / 300 | 13 | 13 | 7000 | 280 | 2 |
| frequency_lfu | 16 | 576 | 6 / 292 | 13 | 13 | 7000 | 342 | 2 |
| rwkv_retrievability_untrained | 168 | 3332 | 6 / 308 | 13 | 13 | 112000 | 2886 | 2 |
| rwkv_retrievability_no_retraction_guard | 168 | 3640 | 6 / 288 | 14 | 14 | 112000 | 3680 | 0 |
| rwkv_external_anki_checkpoint_unavailable | 0 | 0 | 0 / 0 | 0 | 0 | 0 | 0 | 0 |

## Negative Controls

| Control | Expected Failure Triggered | Detail |
| --- | --- | --- |
| nc_01_default_off_guard | true | default.enabled=false, constructors_blocked=true |
| nc_02_retraction_resurrection_without_guard | true | retraction_resurrection_count=1 |
| nc_03_untrained_zero_history_rwkv | true | trained_brier=0.2048, untrained_brier=0.2500 |
| nc_04_matched_capacity_overflow_rejection | true | bad_budget_rejected=true, overflow_caught=true |
| nc_05_non_monotonic_tick_or_unknown_retract_rejected | true | invalid_suite_rejected=true |
| nc_06_disjoint_split_zero_overlap | true | id_overlap=0, seed_disjoint=true |

Bounded deterministic contract harness; external Anki RWKV checkpoint (`PantsuThief` X post 2026-11-19, non-gating related work) and physical telemetry remain explicitly `unavailable` offline.
