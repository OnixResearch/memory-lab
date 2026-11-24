# Fast-weight Titans/TTT sidecars vs Mneme-backed retractable memory requirements (#25)

## ADDED Requirements

### Requirement: Default-off matched-budget comparison of fast-weight sidecars, Mneme retractable store, and CLS hybrid

The harness SHALL execute three independently computed pure-Rust `bounded_contract_harness` arms (`mneme_retractable_store`, `fast_weight_sidecar_titans_ttt`, `hybrid_cls_sidecar_plus_mneme`) under matched step/token budgets alongside an explicitly separated `unavailable_hardware_runtime` arm, pinning primary literature references (Sun et al. TTT; Behrouz, Zhong, & Mirrokni Titans / MIRAS / Nested Learning), setting `synthetic_contract_fixture = true` and `phenomenal_consciousness_claim = false`, and leaving all prior benchmark suites and retained evidence untouched.

#### Scenario: Stage 1 plumbing verifies gate activation, bounded plasticity, post-flush recall, and scalar reference parity

- **GIVEN** the built-in `fast-weight-sidecar-vs-mneme-v1` benchmark suite
- **WHEN** `memory-lab benchmark-fast-weight-sidecars --out NEW_DIR` runs Stage 1
- **THEN** `fast_weight_sidecar_titans_ttt` and `hybrid_cls_sidecar_plus_mneme` SHALL initialize at `Gate = 0.0`, open the gate on surprise updates, achieve post-flush recall after complete short-term context flush (`short_term_buffer_len_after_flush == 0`), and show a positive recall drop under `Gate = 0.0` zero-clamp ablation
- **AND** `||ΔW||_F` SHALL remain finite and within declared bounds
- **AND** the independently implemented scalar reference SHALL match forward outputs, weights, gate, and `||ΔW||_F` within `<= 1e-12`

#### Scenario: Stage 2 measures real stability–plasticity retention and collateral interference across distractor depths

- **GIVEN** 6 anchor facts, 6 target facts, and `k ∈ {0, 20, 100, 300}` high-surprise distractors
- **WHEN** Stage 2 runs across fresh arm instances for each `k`
- **THEN** `fast_weight_sidecar_titans_ttt` SHALL expose real retention decay and rising collateral interference on anchor facts as `k` increases
- **AND** `mneme_retractable_store` and `hybrid_cls_sidecar_plus_mneme` SHALL preserve anchor facts with zero collateral interference while honestly reporting workspace hops and slow-store escalations

#### Scenario: Stage 3 exposes selective retraction compliance and collateral damage tradeoffs

- **GIVEN** primary claims, transitive derived verdicts, and correlated non-retracted neighbors following the `memory-lab` parity-bug erratum pattern
- **WHEN** specific primary claims are retracted and one claim is superseded
- **THEN** `mneme_retractable_store` and `hybrid_cls_sidecar_plus_mneme` SHALL achieve full retraction compliance (including transitive derived verdicts) with zero collateral damage to non-retracted neighbors
- **AND** `fast_weight_sidecar_titans_ttt` SHALL honestly expose incomplete retraction compliance and/or collateral damage on correlated non-retracted neighbors under dense fast-weight unlearning

#### Scenario: Eight executable negative controls fail closed

- **GIVEN** injected faults for Silent Bypass (forced `Gate = 0.0`), Plasticity Collapse (exploding LR / NaN), skipped context flush, leaked retracted claim, unattributed claim auto-promotion, mismatched arm budgets, NaN threshold bypass, and broken scalar reference parity
- **WHEN** the negative control suite runs
- **THEN** every negative control SHALL be explicitly detected and rejected/flagged without silently passing or panicking
