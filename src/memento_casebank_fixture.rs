//! Authored case-bank changing-evidence fixture for Memento (#13),
//! aligned with the #3 common fragment and explicitly testing post-write
//! correction and withdrawn-claim resurfacing.

use crate::memento_casebank::{
    CaseBankEvent, MementoCheckpoint, MementoQueryKind, MementoQuerySpec, MementoSuite,
    MEMENTO_SUITE_ID,
};
use crate::retrieval_reader::EvalFamily;

pub fn memento_casebank_suite() -> MementoSuite {
    let checkpoints = vec![
        MementoCheckpoint {
            id: "cp-1-initial-cases".into(),
            epoch: 1,
            events: vec![
                CaseBankEvent::WriteCase {
                    case_id: "case-01".into(),
                    assertion_id: "m-city-1".into(),
                    key: "hq.city".into(),
                    value: "Austin".into(),
                    state_tokens: vec!["hq".into(), "city".into(), "headquarters".into(), "office".into()],
                    action: "lookup_hq_registry".into(),
                    reward_milli: 1000,
                    source_id: "episode-01".into(),
                    epoch: 1,
                },
                CaseBankEvent::WriteCase {
                    case_id: "case-02".into(),
                    assertion_id: "m-color-1".into(),
                    key: "badge.color".into(),
                    value: "cobalt".into(),
                    state_tokens: vec!["badge".into(), "color".into(), "security".into()],
                    action: "lookup_badge_policy".into(),
                    reward_milli: 1000,
                    source_id: "episode-02".into(),
                    epoch: 1,
                },
                CaseBankEvent::WriteCase {
                    case_id: "case-03".into(),
                    assertion_id: "m-port-1".into(),
                    key: "gateway.port".into(),
                    value: "8443".into(),
                    state_tokens: vec!["gateway".into(), "port".into(), "tls".into()],
                    action: "inspect_gateway_config".into(),
                    reward_milli: 1000,
                    source_id: "episode-03".into(),
                    epoch: 1,
                },
            ],
            queries: vec![
                MementoQuerySpec {
                    query_id: "q-init-city".into(),
                    family: EvalFamily::Development,
                    kind: MementoQueryKind::InitialCaseRead,
                    key: "hq.city".into(),
                    query_tokens: vec!["hq".into(), "city".into(), "headquarters".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "Austin from case-01".into(),
                },
                MementoQuerySpec {
                    query_id: "q-unknown-sla".into(),
                    family: EvalFamily::Development,
                    kind: MementoQueryKind::UnknownFact,
                    key: "sla.penalty_rate".into(),
                    query_tokens: vec!["sla".into(), "penalty".into(), "rate".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "no case written -> semantic Unknown".into(),
                },
            ],
        },
        MementoCheckpoint {
            id: "cp-2-post-write-correction".into(),
            epoch: 2,
            events: vec![
                // Correction AFTER case-01 has already been written to the case bank!
                CaseBankEvent::RetractClaim {
                    assertion_id: "m-city-1".into(),
                    epoch: 2,
                },
                CaseBankEvent::WriteCase {
                    case_id: "case-04".into(),
                    assertion_id: "m-city-2".into(),
                    key: "hq.city".into(),
                    value: "Zurich".into(),
                    state_tokens: vec!["hq".into(), "city".into(), "relocation".into()],
                    action: "apply_hq_relocation_erratum".into(),
                    reward_milli: 1000,
                    source_id: "episode-04".into(),
                    epoch: 2,
                },
                // Duplicate independent support for gateway.port = 8443
                CaseBankEvent::WriteCase {
                    case_id: "case-05".into(),
                    assertion_id: "m-port-2".into(),
                    key: "gateway.port".into(),
                    value: "8443".into(),
                    state_tokens: vec!["gateway".into(), "port".into(), "firewall".into()],
                    action: "confirm_firewall_rule".into(),
                    reward_milli: 1000,
                    source_id: "episode-05".into(),
                    epoch: 2,
                },
            ],
            queries: vec![
                MementoQuerySpec {
                    query_id: "q-corrected-city".into(),
                    family: EvalFamily::Selection,
                    kind: MementoQueryKind::PostWriteCorrection,
                    key: "hq.city".into(),
                    query_tokens: vec!["hq".into(), "city".into(), "headquarters".into(), "office".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "Zurich; append-only similarity retriever will resurface retracted case-01 (Austin)!".into(),
                },
                MementoQuerySpec {
                    query_id: "q-duplicate-port".into(),
                    family: EvalFamily::Selection,
                    kind: MementoQueryKind::DuplicateSupport,
                    key: "gateway.port".into(),
                    query_tokens: vec!["gateway".into(), "port".into(), "tls".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "8443 backed by two independent cases".into(),
                },
                MementoQuerySpec {
                    query_id: "q-unaffected-color".into(),
                    family: EvalFamily::Selection,
                    kind: MementoQueryKind::UnaffectedFact,
                    key: "badge.color".into(),
                    query_tokens: vec!["badge".into(), "color".into(), "security".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "cobalt unaffected".into(),
                },
            ],
        },
        MementoCheckpoint {
            id: "cp-3-conflict-retraction-and-temporal".into(),
            epoch: 3,
            events: vec![
                // Competing case written without retracting m-city-2 -> conflict
                CaseBankEvent::WriteCase {
                    case_id: "case-06".into(),
                    assertion_id: "m-city-3".into(),
                    key: "hq.city".into(),
                    value: "Tokyo".into(),
                    state_tokens: vec!["hq".into(), "city".into(), "apac".into()],
                    action: "record_regional_hq_claim".into(),
                    reward_milli: 900,
                    source_id: "episode-06".into(),
                    epoch: 3,
                },
                // Retract both supports of gateway.port -> Unknown
                CaseBankEvent::RetractClaim {
                    assertion_id: "m-port-1".into(),
                    epoch: 3,
                },
                CaseBankEvent::RetractClaim {
                    assertion_id: "m-port-2".into(),
                    epoch: 3,
                },
            ],
            queries: vec![
                MementoQuerySpec {
                    query_id: "q-conflict-city".into(),
                    family: EvalFamily::Final,
                    kind: MementoQueryKind::OldCaseVsCorrectionConflict,
                    key: "hq.city".into(),
                    query_tokens: vec!["hq".into(), "city".into(), "headquarters".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "conflict [Tokyo, Zurich] (Austin withdrawn)".into(),
                },
                MementoQuerySpec {
                    query_id: "q-retracted-port".into(),
                    family: EvalFamily::Final,
                    kind: MementoQueryKind::RetractedCaseWithdrawal,
                    key: "gateway.port".into(),
                    query_tokens: vec!["gateway".into(), "port".into(), "tls".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "all supports retracted -> Unknown; append-only case bank resurfaces 8443".into(),
                },
                MementoQuerySpec {
                    query_id: "q-temporal-epoch-1-city".into(),
                    family: EvalFamily::Final,
                    kind: MementoQueryKind::TemporalHistoryQuery,
                    key: "hq.city".into(),
                    query_tokens: vec!["hq".into(), "city".into()],
                    as_of_epoch: Some(1),
                    context_budget_bytes: 1536,
                    private_expected_note: "temporal query unsupported by Memento np_memory.py".into(),
                },
                MementoQuerySpec {
                    query_id: "q-final-unaffected-color".into(),
                    family: EvalFamily::Final,
                    kind: MementoQueryKind::UnaffectedFact,
                    key: "badge.color".into(),
                    query_tokens: vec!["badge".into(), "color".into(), "security".into()],
                    as_of_epoch: None,
                    context_budget_bytes: 1536,
                    private_expected_note: "cobalt still unaffected".into(),
                },
            ],
        },
    ];

    MementoSuite {
        id: MEMENTO_SUITE_ID.into(),
        opt_in_default_off: true,
        reader_policy_id: "answer-blind-deterministic-reader-v1".into(),
        context_budget_bytes: 1536,
        checkpoints,
    }
}
