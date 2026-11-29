# Sleep-Replay Precedence-Aware Natural Syntax & `rsi-lab` Vault `00..40` CLS Evidence

This directory retains deterministic local verification outputs for the strictly default-off (`--enable-experiment`) `sleep-replay-syntax-and-rsi-vault-00-40-cls-v1` suite (preserving all prior suites, lockfiles, and retained evidence bundles untouched).

- **Track 1 — Precedence-Aware Natural-Syntax Sleep-Replay Serialization:**
  - Codifies `OnixResearch/rsi-lab` Wave E2 (`docs/vault/40-wave-e1-e2-live-egglog-formal-equiv-and-skill-compression.adoc`, recorded strictly as `pinned_upstream_reference_unverified_offline`), where fully-parenthesized AST replay inflated base NLL `3.57x` (`0.3933` vs `0.1103`).
  - `precedence_aware_natural_replay` preserved `6/6` cases (`18/18 = 100%` VM test vectors) while cutting parens **`-75.86%`** (`14` vs `58`), lexical tokens **`-25.00%`** (`132` vs `176`), and bytes **`-10.02%`** (`395` vs `439`) vs `fully_parenthesized_ast_replay`.
  - `naive_paren_stripper_negative_control` collapsed to `2/6` (`8/18` vectors), proving precedence/associativity traps (`a - (b - c)`, `(a + b) * c`, `a * (b / c)`, `a / (b * c)`) are actively enforced.
- **Track 2 — Real `rsi-lab` Vault `00..40` Supersession & Transitive-Retraction CLS Fixtures:**
  - Encodes verified empirical claim updates from `rsi-lab` Vault `00..40`: Wave Z7 retracting Wave Z6 zero-shot text & Hop-2 quantization claims; Wave X5/X6 retracting same-model zero-false-consensus guarantee; Wave Y6-v3 superseding Wave Y6 norm/gate drift & hybrid slowdown; Wave E1 formal Egglog blind zero-check `ADVANCE_BLIND_LOCKBOX` (`24/24` formal proofs, `0` false consensus); plus 4 unaffected invariant anchor controls.
  - `lineage-retraction-supersession`: **`68/68` (`100%`) accuracy**, **`12/12` (`100%`) transitive retractions**, **`0` stale leakage**, **`0` retracted resurrections**, **`11/11` (`100%`) supersession adoption**, and **`0` collateral bleed (`16/16` unaffected control hits)**.
  - Negative controls catch real failure modes: `naive-append-recency` (`47/68`, `0/12` transitive, `21` stale leaks, `14` resurrections) and `direct-retraction-only` (`56/68`, `0/12` transitive, `12` stale leaks, `8` resurrections).
- **Honest execution boundary:** `default_off_enforced = true`, `physical_telemetry_status = "unavailable"`, zero external dependencies, `#![forbid(unsafe_code)]`, zero host-local paths or IPs.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of `memory-lab sleep-replay-syntax-benchmark --enable-experiment --out <dir>`.
- `manifest.json`: SHA-256 identities of tested source/test files and retained artifacts, check results, and 2-run byte-identical determinism confirmation.
- `COMPLETE`: empty 0-byte completion marker written last.
