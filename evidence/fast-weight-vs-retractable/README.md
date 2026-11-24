# Fast-Weight Titans/TTT Sidecars vs Mneme Retractable Memory Evidence (Issue #25)

This directory retains deterministic local verification outputs for
`fast-weight-sidecar-vs-mneme-v1` (preserving all prior suites, lockfiles, and
retained evidence bundles untouched).

- Primary literature references: Sun et al. (`arXiv:2407.04620`, TTT),
  Behrouz, Zhong, & Mirrokni (`arXiv:2501.00663`, Titans; `arXiv:2504.13173`,
  MIRAS; NeurIPS 2025, Nested Learning), `OnixResearch/mneme@f689b71623809f65f255727e4cf2557fda043a17`,
  and `OnixResearch/rsi-lab#163`.
- Honest execution boundary:
  - `synthetic_contract_fixture = true`
  - `phenomenal_consciousness_claim = false`
  - `default_off_harness = true`
  - Offline runs execute `bounded_contract_harness` arms with real pure-Rust
    Titans/TTT linear+MLP fast-weight residual algebra (`Gate = 0.0` init,
    momentum-based surprise gradients, adaptive forgetting, `||ΔW||_F`, verified
    against an independent scalar reference within `<= 1e-12`), matched against
    `mneme_retractable_store` and `hybrid_cls_sidecar_plus_mneme` across Stage 1
    plumbing, Stage 2 `k ∈ {0, 20, 100, 300}` stability–plasticity, Stage 3
    selective retraction & collateral damage, and 8 executable negative controls.
  - Full-scale hardware LLM/neural-memory execution and physical latency/VRAM/energy
    telemetry remain explicitly separated as `unavailable_hardware_runtime`.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab benchmark-fast-weight-sidecars --out <dir>`.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical and prior-suite preservation results.
- `COMPLETE`: empty 0-byte completion marker written last.
