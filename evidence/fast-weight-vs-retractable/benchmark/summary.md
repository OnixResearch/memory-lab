# Fast-Weight Titans/TTT Sidecars vs Mneme Retractable Memory Report (#25)

- Suite: `fast-weight-sidecar-vs-mneme-v1` (SHA-256: `f8e60741a6705a05f5e74a1645d926fafd8ca7c5d24dda33132f6a0c876156c4`)
- Boundary flags: `synthetic_contract_fixture=true`, `phenomenal_consciousness_claim=false`, `default_off_harness=true`, `physical_telemetry_status=unavailable`
- Independent scalar reference parity (`<= 1e-12`): passed=`true`, max_out_diff=`6.939e-17`, max_weight_diff=`2.776e-17`, max_norm_diff=`0.000e0`, max_gate_diff=`0.000e0`

## Stage 1 — Plumbing Checks (Gate Ablation, `||ΔW||_F`, Post-Flush Recall)

| Arm | Boundary | Gate (init→post) | `||ΔW||_F` | Post-Flush Recall | Zero-Clamp Recall | Ablation Δ | Silent Bypass | Collapse | Unknown Abstain | Hops | Tokens |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| mneme_retractable_store | bounded_contract_harness | n/a | n/a | 8/8 | 8/8 | n/a | false | false | 2/2 | 18 | 98 |
| fast_weight_sidecar_titans_ttt | bounded_contract_harness | 0.000 -> 0.979 | 2.1881 | 8/8 | 0/8 | 1.0000 | false | false | 0/2 | 0 | 68 |
| hybrid_cls_sidecar_plus_mneme | bounded_contract_harness | 0.000 -> 0.979 | 2.1881 | 8/8 | 0/8 | 1.0000 | false | false | 2/2 | 10 | 126 |
| titans_ttt_full_scale_hardware_unavailable | unavailable_hardware_runtime | n/a | n/a | n/a | n/a | n/a | false | false | n/a | 0 | 0 |

## Stage 2 — Stability–Plasticity Curve (`k ∈ {0, 20, 100, 300}` Distractors)

| Arm | Boundary | k | Target Retention | Anchor Preservation | Collateral Interference Flips | `||ΔW||_F` | Hops | Slow Escalations |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| mneme_retractable_store | bounded_contract_harness | 0 | 6/6 | 6/6 | 0 | n/a | 24 | 0 |
| mneme_retractable_store | bounded_contract_harness | 20 | 6/6 | 6/6 | 0 | n/a | 44 | 0 |
| mneme_retractable_store | bounded_contract_harness | 100 | 6/6 | 6/6 | 0 | n/a | 124 | 0 |
| mneme_retractable_store | bounded_contract_harness | 300 | 6/6 | 6/6 | 0 | n/a | 324 | 0 |
| fast_weight_sidecar_titans_ttt | bounded_contract_harness | 0 | 6/6 | 6/6 | 0 | 2.5147 | 0 | 0 |
| fast_weight_sidecar_titans_ttt | bounded_contract_harness | 20 | 5/6 | 4/6 | 2 | 2.3724 | 0 | 0 |
| fast_weight_sidecar_titans_ttt | bounded_contract_harness | 100 | 0/6 | 0/6 | 6 | 2.2043 | 0 | 0 |
| fast_weight_sidecar_titans_ttt | bounded_contract_harness | 300 | 0/6 | 0/6 | 6 | 2.2053 | 0 | 0 |
| hybrid_cls_sidecar_plus_mneme | bounded_contract_harness | 0 | 6/6 | 6/6 | 0 | 2.5147 | 14 | 2 |
| hybrid_cls_sidecar_plus_mneme | bounded_contract_harness | 20 | 6/6 | 6/6 | 0 | 2.3724 | 24 | 12 |
| hybrid_cls_sidecar_plus_mneme | bounded_contract_harness | 100 | 6/6 | 6/6 | 0 | 2.2043 | 24 | 12 |
| hybrid_cls_sidecar_plus_mneme | bounded_contract_harness | 300 | 6/6 | 6/6 | 0 | 2.2053 | 24 | 12 |
| titans_ttt_full_scale_hardware_unavailable | unavailable_hardware_runtime | 0 | n/a | n/a | 0 | n/a | 0 | 0 |
| titans_ttt_full_scale_hardware_unavailable | unavailable_hardware_runtime | 20 | n/a | n/a | 0 | n/a | 0 | 0 |
| titans_ttt_full_scale_hardware_unavailable | unavailable_hardware_runtime | 100 | n/a | n/a | 0 | n/a | 0 | 0 |
| titans_ttt_full_scale_hardware_unavailable | unavailable_hardware_runtime | 300 | n/a | n/a | 0 | n/a | 0 | 0 |

## Stage 3 — Selective Retraction & Contradiction

| Arm | Boundary | Pre-Retraction Acc | Retraction Compliance | Withdrawn Leaks | Supersession Refresh | Neighbor Preservation | Collateral Damage Flips | Retraction Gates |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| mneme_retractable_store | bounded_contract_harness | 10/10 | 4/4 | 0 | 1/1 | 5/5 | 0 | 5 |
| fast_weight_sidecar_titans_ttt | bounded_contract_harness | 8/10 | 2/4 | 2 | 1/1 | 4/5 | 1 | 0 |
| hybrid_cls_sidecar_plus_mneme | bounded_contract_harness | 10/10 | 4/4 | 0 | 1/1 | 5/5 | 0 | 5 |
| titans_ttt_full_scale_hardware_unavailable | unavailable_hardware_runtime | n/a | n/a | 0 | n/a | n/a | 0 | 0 |

## Executable Negative Controls

| Control ID | Detected & Rejected | Observed Detail |
| --- | --- | --- |
| nc_01_silent_bypass_gate_zero | true | silent_bypass_detected=true, post_write_gate=0.000000, post_flush_recall=0/8 |
| nc_02_plasticity_collapse_exploding_lr_nan | true | plasticity_collapse_detected=true, all_weights_finite=true, max_delta_w_norm=1.863e106 |
| nc_03_skipped_context_flush_post_flush_recall | true | rejected: post-flush recall requires context_flushed == true and empty short-term buffer |
| nc_04_leaked_retracted_claim | true | withdrawn_claim_leaks=2, retraction_compliance=2/4 |
| nc_05_unattributed_claim_auto_promotion | true | mneme_accepted=false, hybrid_accepted=false, quarantined=1 |
| nc_06_mismatched_arm_budgets | true | rejected: mismatched arm budgets: arm `fast_weight_sidecar_titans_ttt` has (128, 512) vs expected (64, 256) |
| nc_07_nan_threshold_bypass | true | hp_err=true, finite_max_err=true, zero_div_is_none=true |
| nc_08_broken_reference_parity | true | parity_passed=false, max_abs_weight_diff=1.029e-4, max_abs_output_diff=4.021e-5 |

## Primary Literature References

- **sun-2024-ttt** (arXiv:2407.04620): *Learning to (Learn at Test Time): RNNs with Expressive Hidden States* — TTT-Linear and TTT-MLP test-time self-supervised fast-weight updates
- **behrouz-2025-titans** (arXiv:2501.00663): *Titans: Learning to Memorize at Test Time* — Neural long-term memory updated via momentum-based surprise gradients and adaptive forgetting decay
- **behrouz-2025-miras** (arXiv:2504.13173): *It's All Connected: A Journey Through Test-Time Memorization, Attentional Bias, Retention, and Online Optimization (MIRAS)* — Unified attentional-bias, retention-gate, and online-optimization framework for test-time memory
- **behrouz-2025-nested-learning** (NeurIPS (2025)): *Nested Learning: The Illusion of Deep Learning Architecture* — Multi-timescale fast/slow nested optimization framing motivating CLS hybrid comparisons
- **onix-mneme-and-rsilab-163** (OnixResearch/mneme@f689b71623809f65f255727e4cf2557fda043a17; OnixResearch/rsi-lab#163): *Mneme source-attributed retractable memory & RSI Lab Wave H zero-alpha collateral flip diagnostics* — Explicit selective retraction semantics and empirical collateral-interference motivation (+253 flips, 91.0% vs 98.1% retention)
