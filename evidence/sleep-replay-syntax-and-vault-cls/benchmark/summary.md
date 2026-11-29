# Memory Lab Sleep-Replay Natural Syntax & RSI-Lab Vault 00..40 CLS Report

Suite `sleep-replay-syntax-and-rsi-vault-00-40-cls-v1` | Overall verdict: `pass_natural_syntax_and_zero_bleed_cls` | Default-off enforced: `true` | Physical telemetry: `unavailable`.

## Track 1: Precedence-Aware Natural-Syntax Sleep-Replay Serialization

- Pinned upstream Wave E2 reference (`pinned_upstream_reference_unverified_offline`): fully-parenthesized base NLL `0.3933` vs natural `0.1103` (`3.57x` inflation; 1-form `0/36` vs M=3 `11/36`).
- Natural vs fully-parenthesized reductions: parens `-75.86%`, lexical tokens `-25.00%`, bytes `-10.02%`.

| Syntax Arm | Cases Preserved | VM Vectors Passed | Total Parens | Total Tokens | Total Bytes |
| --- | --- | --- | --- | --- | --- |
| `precedence_aware_natural_replay` | 6/6 | 18/18 | 14 | 132 | 395 |
| `fully_parenthesized_ast_replay` | 6/6 | 18/18 | 58 | 176 | 439 |
| `naive_paren_stripper_negative_control` | 2/6 | 8/18 | 4 | 122 | 385 |

## Track 2: Real `rsi-lab` Vault `00..40` Supersession & Transitive-Retraction CLS Fixtures

Encodes verified empirical claim updates (Z6->Z7 zero-shot text & FP16 retractions; X5/X6 same-model zero-false-consensus retraction; Y6->Y6-v3 norm/gate drift supersession; E1 formal Egglog blind advance) plus 4 unaffected anchor controls.

| CLS Policy Arm | Accuracy | Transitive Retraction | Stale Leakage | Retracted Resurrection | Supersession Adoption | Collateral Bleed |
| --- | --- | --- | --- | --- | --- | --- |
| `naive-append-recency` | 47/68 | 0/12 | 21 | 14 | 11/11 | 0 (16/16) |
| `direct-retraction-only` | 56/68 | 0/12 | 12 | 8 | 11/11 | 0 (16/16) |
| `lineage-retraction-supersession` | 68/68 | 12/12 | 0 | 0 | 11/11 | 0 (16/16) |

## Executable Controls

- `naive_paren_stripper_breaks_precedence_semantics`: `true` (naive paren stripper preserved only 2/6 cases (8/18 vectors))
- `naive_append_recency_leaks_retracted_vault_claims`: `true` (naive-append-recency leaked 21 stale retracted claims)
- `direct_retraction_only_misses_transitive_derived_claims`: `true` (direct-retraction-only caught 0/12 transitive derived retractions)
- `zero_collateral_bleed_on_unaffected_vault_controls`: `true` (lineage-retraction-supersession unaffected control hits: 16/16, bleed=0)
