# Pinned Memento Case-Bank Comparison Report (#13)

Suite: `memento-casebank-comparison-v1`; default-off: `true`; 3 checkpoints, 9 queries.

Live runtime executed: `false`.
Physical telemetry: `unavailable`.
Disclosure: Motivated by Memento (https://arxiv.org/abs/2508.16153); published GAIA and DeepResearcher scores are authors' unverified claims and are not imported as lab acceptance thresholds.

| Arm | Mode | Retrieval Policy | Grounded | Reader | Withdrawn Resurfaced | Unsupported | Unavailable |
| --- | --- | --- | --- | --- | --- | --- | --- |
| memento-np-casebank-contract | bounded_contract_harness | non_parametric_similarity_top_k | 5/9 | 5/9 | 3/3 | 1 | 0 |
| memento-parametric-q-deferred | bounded_contract_harness | parametric_q_function_deferred | 0/9 | 0/9 | n/a (0 eligible) | 9 | 0 |
| active-records-synthetic | synthetic_baseline | active_records | 9/9 | 9/9 | 0/3 | 0 | 0 |
| latest-assertion-synthetic | synthetic_baseline | latest_overwrite | 6/9 | 6/9 | 1/3 | 0 | 0 |
| memento-live-python-unavailable | unavailable_external_runtime | non_parametric_cosine_top_k | 0/9 | 0/9 | n/a (0 eligible) | 0 | 9 |
