# Corpus-Only Preparation Comparison Report (#9)

Suite: `corpus-prep-v1`.
Corpus digest: `af2be844811ed70c404bf043da76cad25011c509eb80025a64d26e626e6d836f`.
Outcome: `gain_at_tight_budgets_with_measured_amortization_break_even_no_default_change`.
Missing budget treatment: `unavailable_or_missing_budget_scores_zero_bp`.

| Arm | Prep Status | Total Prep Ops | Failed Prep Ops | Load Ops/Q | Weighted Expertise (bp) | Disjoint Final @ B=16 | Disjoint Final @ B=128 | Break-Even N* vs No-Prep |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| no-preparation | no_prep_requested | 0 | 0 | 0 | 5832 | 0/6 | 6/6 | none |
| deterministic-repo-map | succeeded | 72 | 0 | 2 | 7500 | 0/6 | 6/6 | 4 queries |
| bounded-study-notes | succeeded | 156 | 0 | 3 | 10000 | 6/6 | 6/6 | 6 queries |
| failed-prep-fallback | failed_budget_overflow | 225 | 225 | 0 | 5832 | 0/6 | 6/6 | none |
| unavailable-frozen-llm-study | unavailable | 0 | 0 | 0 | 0 | 0/6 | 0/6 | none |

Phase-1 preparation receives only the frozen corpus snapshot and common instructions; artifacts are SHA-256 hashed before downstream queries are exposed. Executable verification and rubric-judge agreement are reported separately.
