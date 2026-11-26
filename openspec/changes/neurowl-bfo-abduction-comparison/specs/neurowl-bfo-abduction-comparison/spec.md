# NeurOWL ontology abduction + BFO SNAP/SPAN separation requirements (#24)

## ADDED Requirements

### Requirement: Default-off bounded contract harness referencing arXiv:2607.15776 and BFO SNAP/SPAN

`NeurowlBfoConfig::default().enabled` SHALL be `false`, and evaluation/arm builders SHALL fail closed unless explicitly opted in (`enabled == true`). Related work `arXiv:2607.15776` and BFO SNAP/SPAN SHALL be recorded in `docs/source-review.md` beside `#12` with `claim_status = "unverified_non_gating"`. Pure-Rust `bounded_contract_harness` arms SHALL execute without external LLM calls or copied upstream code, keeping live external execution separated as `unavailable_external_runtime` and leaving all prior suites, lockfiles, and evidence directories untouched.

#### Scenario: Default-off guard fails closed

- **GIVEN** `NeurowlBfoConfig::default()` (`enabled == false`)
- **WHEN** `evaluate_neurowl_bfo` or `opt_in_arms` is called
- **THEN** execution SHALL fail closed with an explicit opt-in error

### Requirement: BFO continuant/occurrent immutability, sound bridge abduction, and premise-linked retraction under delayed evidence

The benchmark SHALL evaluate BFO SNAP/SPAN continuant vs. occurrent separation and NeurOWL-style sound bridge-axiom abduction with premise-linked retraction cascades across 6 arms (`neurowl_bfo_premise_tracked`, `neurowl_abduction_untracked_sticky`, `flat_no_bfo_separation`, `strict_deductive_no_abduction`, `active_records_baseline`, and `external_neurowl_llm_abducer_unavailable`).

#### Scenario: Premise supersession/denial retracts abducted bridges while occurrents stay immutable against silent overwrites

- **GIVEN** continuant state updates, silent occurrent overwrite attempts, explicit occurrent audit annotations, conjunctive bridge-axiom premises, unsound/disjoint abduction candidates, and bitemporal delayed revisions (`TruncateValidTime`, `WithdrawFact`, `EraseFact`)
- **WHEN** `neurowl-bfo-abduction-benchmark --out NEW_DIR` evaluates all arms
- **THEN** `neurowl_bfo_premise_tracked` SHALL achieve exact semantic accuracy across both suites with `1.0` abducted bridge precision/recall, `1.0` clean abduction retraction rate, `0` zombie abducted axiom leaks, and `0` occurrent immutability violations
- **AND** `neurowl_abduction_untracked_sticky` SHALL leak zombie abducted axioms when supporting premises change
- **AND** `flat_no_bfo_separation` SHALL incur occurrent immutability violations by silently overwriting historical occurrents
- **AND** `strict_deductive_no_abduction` SHALL keep `0` zombie leaks and `0` occurrent violations while getting `0` abducted bridge recall
- **AND** all 8 executable negative controls SHALL detect and reject/flag injected faults
