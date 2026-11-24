# Design: Fast-weight Titans/TTT sidecars vs Mneme-backed retractable memory (#25)

## Architecture

### Pure Functional Core (`src/fast_weight_sidecars.rs`)

Strictly `#![forbid(unsafe_code)]`, zero external dependencies, zero I/O, zero clocks/env/global state, zero float `.max()`/`.min()` (all float values explicitly checked with `is_finite()` and compared explicitly; all divisors guarded against zero returning `Option<f64> = None`).

1. **Three Independently Computed Active Arms (Matched Step/Token Budgets) + Unavailable Hardware Arm:**
   - `mneme_retractable_store` (`bounded_contract_harness`): Source-attributed (`source_id`, `provenance_span`), time-scoped (`valid_from_step`), explicit claim store supporting direct retraction, transitive `depends_on` lineage invalidation, `supersedes` resolution, and quarantine of unattributed claims. Pays explicit workspace/retrieval hops on reads and writes.
   - `fast_weight_sidecar_titans_ttt` (`bounded_contract_harness`): Miniature pure-Rust Titans/TTT residual fast-weight neural memory `y = Base(x) + Gate * NeuralMemory(x)` over deterministic SHA-256-seeded `R^32` key/value embeddings (`NeuralMemory(x) = W_lin * x + W2 * tanh(W1 * x)`), initialized strictly at `Gate = 0.0`, updated online with Titans momentum-based surprise gradients (`S_t = beta * S_{t-1} - lr * grad`, `W_t = (1 - alpha_t) * W_{t-1} + S_t`) and adaptive forgetting decay `alpha_t = alpha_base + alpha_surprise * ||e||_2`, with real `||ΔW||_F` Frobenius norm tracking and short-term context buffer flush enforcement.
   - `hybrid_cls_sidecar_plus_mneme` (`bounded_contract_harness`): Complementary Learning Systems arm pairing the fast-weight sidecar for low-uncertainty transient working state with `mneme` as the slow authoritative retractable store. Checks retraction/supersession tombstones before serving fast-weight output and escalates to `mneme` on high surprise/uncertainty.
   - `titans_ttt_full_scale_hardware_unavailable` (`unavailable_hardware_runtime`): Explicit runtime boundary recording that live GPU/TPU LLM checkpoint execution and physical telemetry are unavailable offline.

2. **Independent Scalar Reference (`<= 1e-12` Parity):**
   - `IndependentScalarReference` implements flat-array nested scalar loops for forward pass, exact analytic backprop, momentum + adaptive forgetting update, gate update, and `||ΔW||_F` without sharing implementation helpers with `TitansFastWeightSidecar`.
   - Evaluator verifies max absolute difference across outputs, weights, gate, and Frobenius norm is finite and `<= 1e-12`.

3. **Three Diagnostic Stages (Real Computed Measurements):**
   - **Stage 1 — Plumbing Checks:**
     - Gate magnitude & zero-clamp ablation (`Gate = 0.0` ablation proving `Silent Bypass` is caught when gate remains zero).
     - `||ΔW||_F` norm bounds & finiteness checking (catching `Plasticity Collapse` / NaN explosion).
     - Post-flush recall: write 8 novel facts, explicitly flush short-term context (`short_term_buffer_len_after_flush == 0`), and measure recall + unknown abstention.
     - Independent scalar reference parity check (`<= 1e-12`).
   - **Stage 2 — Stability–Plasticity Curve (`k ∈ {0, 20, 100, 300}`):**
     - Write 6 anchor facts + 6 target facts, flush context, feed `k` high-surprise distractors, flush context, and measure target retention AND collateral interference on unrelated anchor facts alongside `||ΔW||_F` and workspace hops.
   - **Stage 3 — Selective Retraction & Contradiction:**
     - Reuse the `memory-lab` parity-bug erratum pattern (`run.r13`, `run.r16`, `run.audit_e2`, `run.audit_e4`, derived verdicts `verdict.e2_compounding` and `verdict.val_harness_parity`, plus 4 non-retracted neighbor/control claims including cluster-correlated neighbors).
     - Retract `run.r13` and `run.audit_e2`, supersede `run.r16` with `run.fix_89d562c7`, and measure retraction compliance, withdrawn-claim leaks, supersession refresh, and collateral damage to non-retracted neighbors.

4. **Eight Executable Negative Controls:**
   - `nc_01_silent_bypass_gate_zero`: forced `Gate = 0.0` triggers `silent_bypass_detected`.
   - `nc_02_plasticity_collapse_exploding_lr_nan`: exploding LR / negative forgetting triggers `plasticity_collapse_detected`.
   - `nc_03_skipped_context_flush_post_flush_recall`: omitting context flush fails Stage 1 harness validation.
   - `nc_04_leaked_retracted_claim`: retraction-blind answer triggers `withdrawn_claim_leaks > 0`.
   - `nc_05_unattributed_claim_auto_promotion`: unattributed claim is quarantined by Mneme/Hybrid and caught if promoted.
   - `nc_06_mismatched_arm_budgets`: unequal arm step/token budgets fail validation.
   - `nc_07_nan_threshold_bypass`: `NaN`/`Inf` threshold or hyperparameter rejected before evaluation.
   - `nc_08_broken_reference_parity`: perturbed scalar reference fails `<= 1e-12` parity gate.

### Imperative Shell (`src/render_fast_weight.rs`, `src/main.rs`)

- CLI command: `memory-lab benchmark-fast-weight-sidecars --out NEW_DIRECTORY`.
- Writes `inputs.json`, `results.json`, `summary.md`, and 0-byte `COMPLETE` (written last) into a fresh non-existing directory.
- Zero absolute home-directory path leaks in any output.
