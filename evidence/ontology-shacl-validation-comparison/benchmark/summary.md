# Closed-Loop Ontology Construction + SHACL/OWL Validation Benchmark (#23)

- Suite: `ontology-shacl-validation-comparison-v1` (`default_off_harness=true`, `opt_in_enabled=true`, `max_repair_iterations=3`)
- Related work reference: `arXiv:2604.20795` (https://arxiv.org/abs/2604.20795) — `claim_status=unverified_non_gating`, `non_gating_upstream_claims=true`
- Physical telemetry: `unavailable` | Expected violations: correction=`4`, bitemporal=`2`
- Visible SHA-256 digests: schema=`cd9af971781ec7d8fbf37c19801329ae828326c08012fe1dc0912b3f8c7dc571`, correction=`a9846effda51493088bc09ae681349a6dde5ff313709a5aa050849cad629a8ae`, bitemporal=`847a42a193142626ae1ffdcb6d7d06bef99402d8fe81beb9633a3961a65789db`

## Correction-Retraction & Ontological Constraint Handling

| Arm | Boundary | Accuracy | Retract Abstain | Transitive Inval | Contradict/Stale Leak | Schema Repair | Halluc Reject | Disjoint Check | Card (`sh:maxCount 1`) | Post-Fix | Neighbor |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `ontology_shacl_closed_loop_validated` | `bounded_contract_harness` | 17/17 | 4/4 | 3/3 | 0/8 | 1/1 | 1/1 | 2/2 | 1/1 | 2/2 | 3/3 |
| `ontology_shacl_no_retraction_propagation` | `bounded_contract_harness` | 13/17 | 1/4 | 0/3 | 3/8 | 1/1 | 1/1 | 1/2 | 1/1 | 2/2 | 3/3 |
| `ontology_shacl_single_pass_no_repair` | `bounded_contract_harness` | 16/17 | 4/4 | 3/3 | 0/8 | 0/1 | 1/1 | 2/2 | 1/1 | 2/2 | 3/3 |
| `unconstrained_graph_memory` | `bounded_contract_harness` | 10/17 | 1/4 | 0/3 | 6/8 | 0/1 | 0/1 | 1/2 | 0/1 | 2/2 | 3/3 |
| `active_records_baseline` | `bounded_contract_harness` | 11/17 | 1/4 | 0/3 | 5/8 | 0/1 | 0/1 | 1/2 | 1/1 | 2/2 | 3/3 |
| `lineage_retraction_supersession_baseline` | `bounded_contract_harness` | 14/17 | 4/4 | 3/3 | 2/8 | 0/1 | 0/1 | 1/2 | 1/1 | 2/2 | 3/3 |
| `external_llm_ontology_builder_unavailable` | `unavailable_external_runtime` | 0/17 | 0/4 | 0/3 | 0/8 | 0/1 | 0/1 | 0/2 | 0/1 | 0/2 | 0/3 |

## Bitemporal Valid-Time vs Revision-Time (`as_of_valid_time` vs `as_of_tx_time`)

| Arm | Overall | Current | World-Time | Revision-Time | Delayed Corr | Contradict/Future Leak | Policy Erasure | Boundary/Unknown | Unsupported |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `ontology_shacl_closed_loop_validated` | 13/13 | 9/9 | 2/2 | 2/2 | 1/1 | 0/9 | 2/2 | 3/3 | 0/13 |
| `ontology_shacl_no_retraction_propagation` | 11/13 | 7/9 | 2/2 | 2/2 | 1/1 | 1/9 | 2/2 | 3/3 | 0/13 |
| `ontology_shacl_single_pass_no_repair` | 12/13 | 8/9 | 2/2 | 2/2 | 1/1 | 0/9 | 2/2 | 3/3 | 0/13 |
| `unconstrained_graph_memory` | 4/13 | 3/9 | 1/2 | 0/2 | 1/1 | 5/9 | 0/2 | 1/3 | 0/13 |
| `active_records_baseline` | 8/13 | 6/9 | 2/2 | 0/2 | 1/1 | 2/9 | 1/2 | 3/3 | 2/13 |
| `lineage_retraction_supersession_baseline` | 11/13 | 7/9 | 2/2 | 2/2 | 1/1 | 1/9 | 2/2 | 3/3 | 0/13 |
| `external_llm_ontology_builder_unavailable` | 0/13 | 0/9 | 0/2 | 0/2 | 0/1 | 0/9 | 0/2 | 0/3 | 0/13 |

## SHACL/OWL Validation Passes, Closed-Loop Repair Iterations & Violation Audit

| Arm | Suite | SHACL Passes | Repair Iters | Repaired/Quarantined | Retract Reval Passes | Caught (DJ/DR/Card) | Missed (DJ/DR/Card) | Spurious | Explicit Bytes | Ops |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `ontology_shacl_closed_loop_validated` | `correction` | 22 | 5 | 1/1 | 2 | 4 (1/2/1) | 0 (0/0/0) | 0 | 1289 | 33 |
| `ontology_shacl_closed_loop_validated` | `bitemporal` | 16 | 2 | 1/0 | 2 | 2 (1/1/0) | 0 (0/0/0) | 0 | 1179 | 27 |
| `ontology_shacl_no_retraction_propagation` | `correction` | 22 | 5 | 1/1 | 0 | 4 (1/2/1) | 0 (0/0/0) | 0 | 1289 | 33 |
| `ontology_shacl_no_retraction_propagation` | `bitemporal` | 16 | 2 | 1/0 | 0 | 2 (1/1/0) | 0 (0/0/0) | 0 | 1179 | 27 |
| `ontology_shacl_single_pass_no_repair` | `correction` | 17 | 0 | 0/2 | 2 | 4 (1/2/1) | 0 (0/0/0) | 0 | 1180 | 33 |
| `ontology_shacl_single_pass_no_repair` | `bitemporal` | 14 | 0 | 0/1 | 2 | 2 (1/1/0) | 0 (0/0/0) | 0 | 1060 | 27 |
| `unconstrained_graph_memory` | `correction` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 4 (1/2/1) | 0 | 1427 | 33 |
| `unconstrained_graph_memory` | `bitemporal` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 2 (1/1/0) | 0 | 1186 | 27 |
| `active_records_baseline` | `correction` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 4 (1/2/1) | 0 | 1427 | 33 |
| `active_records_baseline` | `bitemporal` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 2 (1/1/0) | 0 | 1186 | 27 |
| `lineage_retraction_supersession_baseline` | `correction` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 4 (1/2/1) | 0 | 1427 | 33 |
| `lineage_retraction_supersession_baseline` | `bitemporal` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 2 (1/1/0) | 0 | 896 | 27 |
| `external_llm_ontology_builder_unavailable` | `correction` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 0 (0/0/0) | 0 | 0 | 0 |
| `external_llm_ontology_builder_unavailable` | `bitemporal` | 0 | 0 | 0/0 | 0 | 0 (0/0/0) | 0 (0/0/0) | 0 | 0 | 0 |

## Executable Negative Controls

| Control | Detected | Detail |
| --- | --- | --- |
| `nc_01_default_off_guard_fails_closed` | `true` | default-off config failed closed cleanly before running harness |
| `nc_02_gold_label_blindness_verified` | `true` | visible SHA-256 digests and closed-loop arm outputs stayed bit-identical |
| `nc_03_unconstrained_graph_leakage_exposed` | `true` | violations_missed=4 corr_leakage=6/8 |
| `nc_04_no_retraction_propagation_leaks_stale_state` | `true` | corr_leakage=3/8 bt_leakage=1/9 revalidation_passes=0 |
| `nc_05_single_pass_no_repair_drops_recoverable_facts` | `true` | single_pass repair_recovery=0/1 vs closed_loop repair_recovery=1/1 |
| `nc_06_repair_iteration_bound_enforced` | `true` | bounded iterations=3 == cap 3 and triple quarantined=1 |
| `nc_07_erasure_non_resurrection_and_full_violation_audit` | `true` | erasure=2/2 corr_caught=4/4 bt_caught=2/2 |
| `nc_08_unavailable_external_runtime_not_fabricated` | `true` | external LLM ontology builder stayed strictly UnavailableExternalRuntime on all queries |

Zero denominators are reported as `n/a (0 eligible)`, never 100%. `UnsupportedHistory` and `UnavailableExternalRuntime` outcomes are never collapsed into semantic `Unknown`. These deterministic `bounded_contract_harness` runs do not call external LLM APIs or external RDF/SHACL runtimes (`unavailable_external_runtime`), and emit no physical hardware telemetry (`unavailable`). A run is complete only when `COMPLETE` is present.
