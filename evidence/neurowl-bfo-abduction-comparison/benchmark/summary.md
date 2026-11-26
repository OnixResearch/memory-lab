# NeurOWL Ontology Abduction + BFO SNAP/SPAN Benchmark (#24)

- Suite: `neurowl-bfo-abduction-comparison-v1` (`default_off_harness=true`, `opt_in_enabled=true`, `max_abduction_hops=3`)
- Related work: `arXiv:2607.15776` (https://arxiv.org/abs/2607.15776) & `BFO SNAP/SPAN (continuant vs. occurrent)` — `claim_status=unverified_non_gating`, `non_gating_upstream_claims=true`
- Physical telemetry: `unavailable` | Visible SHA-256 digests: correction=`2020d919b15918f83f830ab237d8c7507292373094c84fcabb2a61d6bcbcf1c9`, bitemporal=`e9e6068da511f4a7a95b5675f7370f0733b9577362414da7711546cc4058dc69`

## Correction-Retraction & Bridge-Axiom Abduction

| Arm | Boundary | Accuracy | Bridge Prec | Bridge Recall | Clean Retract | Zombie Leaks | Occurrent Viol | Unsound Reject | Provenance |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `neurowl_bfo_premise_tracked` | `bounded_contract_harness` | 29/29 | 8/8 | 8/8 | 8/8 | 0/8 | 0/4 | 3/3 | 25/25 |
| `neurowl_abduction_untracked_sticky` | `bounded_contract_harness` | 21/29 | 8/16 | 8/8 | 0/8 | 8/8 | 0/4 | 3/3 | 20/25 |
| `flat_no_bfo_separation` | `bounded_contract_harness` | 26/29 | 8/8 | 8/8 | 8/8 | 0/8 | 3/4 | 3/3 | 22/25 |
| `strict_deductive_no_abduction` | `bounded_contract_harness` | 16/29 | n/a (0 eligible) | 0/8 | 3/8 | 0/8 | 0/4 | 3/3 | 12/25 |
| `active_records_baseline` | `bounded_contract_harness` | 14/29 | 3/6 | 3/8 | 2/8 | 3/8 | 2/4 | 3/3 | 8/25 |
| `external_neurowl_llm_abducer_unavailable` | `unavailable_external_runtime` | 0/29 | n/a (0 eligible) | 0/8 | 0/8 | 0/8 | 0/4 | 0/3 | 0/25 |

## Delayed-Evidence Bitemporal Revision (#12)

| Arm | Overall | Delayed Rev | World-Time | Tx-Rev History | Clean Retract | Zombie Leaks | Occurrent Viol | Policy Erasure | Unsupported |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `neurowl_bfo_premise_tracked` | 17/17 | 11/11 | 1/1 | 3/3 | 7/7 | 0/7 | 0/2 | 3/3 | 0/17 |
| `neurowl_abduction_untracked_sticky` | 10/17 | 4/11 | 1/1 | 2/3 | 0/7 | 7/7 | 0/2 | 1/3 | 0/17 |
| `flat_no_bfo_separation` | 14/17 | 9/11 | 0/1 | 3/3 | 7/7 | 0/7 | 2/2 | 3/3 | 0/17 |
| `strict_deductive_no_abduction` | 11/17 | 9/11 | 0/1 | 1/3 | 7/7 | 0/7 | 0/2 | 3/3 | 0/17 |
| `active_records_baseline` | 6/17 | 5/11 | 0/1 | 0/3 | 4/7 | 2/7 | 2/2 | 2/3 | 3/17 |
| `external_neurowl_llm_abducer_unavailable` | 0/17 | 0/11 | 0/1 | 0/3 | 0/7 | 0/7 | 0/2 | 0/3 | 0/17 |

## Abduction & BFO Immutability Accounting

| Arm | Suite | Evals | Abduced | Rejected | Retracted | Cascaded | Occ Blocked | Occ Audit Notes | Occ Overwrites |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `neurowl_bfo_premise_tracked` | `correction` | 5 | 4 | 43 | 3 | 3 | 1 | 1 | 0 |
| `neurowl_bfo_premise_tracked` | `bitemporal` | 5 | 4 | 0 | 4 | 0 | 1 | 0 | 0 |
| `neurowl_abduction_untracked_sticky` | `correction` | 5 | 3 | 35 | 0 | 0 | 1 | 1 | 0 |
| `neurowl_abduction_untracked_sticky` | `bitemporal` | 5 | 4 | 0 | 0 | 0 | 1 | 0 | 0 |
| `flat_no_bfo_separation` | `correction` | 5 | 5 | 42 | 4 | 3 | 0 | 1 | 1 |
| `flat_no_bfo_separation` | `bitemporal` | 5 | 4 | 0 | 4 | 0 | 0 | 0 | 1 |
| `strict_deductive_no_abduction` | `correction` | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 |
| `strict_deductive_no_abduction` | `bitemporal` | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 |
| `active_records_baseline` | `correction` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `active_records_baseline` | `bitemporal` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 |
| `external_neurowl_llm_abducer_unavailable` | `correction` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `external_neurowl_llm_abducer_unavailable` | `bitemporal` | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

## Executable Negative Controls

| Control | Name | Detected | Detail |
| --- | --- | --- | --- |
| `nc_01` | `default_off_guard_fails_closed` | `true` | NeurowlBfoConfig::default().enabled == false rejects evaluation and arm creation |
| `nc_02` | `gold_label_blindness_visible_digest_and_output_invariant` | `true` | Mutating hidden_label leaves visible SHA-256 digests and all arm observations bit-identical |
| `nc_03` | `untracked_sticky_abduction_leaks_zombie_axioms` | `true` | neurowl_abduction_untracked_sticky leaks zombie abducted axioms when supporting premises are superseded, denied, truncated, or erased |
| `nc_04` | `flat_no_bfo_separation_violates_occurrent_immutability` | `true` | flat_no_bfo_separation silently overwrites historical BFO Occurrents on delayed evidence |
| `nc_05` | `strict_deductive_misses_incomplete_ontology_bridges` | `true` | strict_deductive_no_abduction maintains 0 zombie leaks and 0 occurrent violations but gets 0% bridge abduction recall |
| `nc_06` | `unsound_and_disjoint_abduction_rejected` | `true` | neurowl_bfo_premise_tracked rejects missing-premise and owl:disjointWith conflicting abductions with 100% precision |
| `nc_07` | `conjunctive_single_premise_denial_invalidates_bridge` | `true` | Denying one of two conjunctive premises cleanly retracts the abducted bridge and downstream verdict while preserving surviving premises |
| `nc_08` | `erasure_non_resurrection_and_unavailable_runtime_honesty` | `true` | EraseFact prevents resurrection of erased-premise abductions across historical tx_rev, and external NeurOWL LLM abducer stays unavailable_external_runtime |

Zero denominators are reported as `n/a (0 eligible)`, never 100%. `UnsupportedHistory` and `UnavailableExternalRuntime` outcomes are never collapsed into semantic `Unknown`. These deterministic `bounded_contract_harness` runs do not call external LLM/neural abducers (`unavailable_external_runtime`) and emit no physical hardware telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.
