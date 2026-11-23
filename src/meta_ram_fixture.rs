//! Disjoint development / selection / final episodes for Meta RAM
//! Self-Improving Memory attribution (#14).

use crate::meta_ram::{
    MetaRamSuite, RamEpisode, RamEvent, RamQueryKind, RamQuerySpec, META_RAM_SUITE_ID,
};
use crate::retrieval_reader::EvalFamily;

pub fn meta_ram_suite() -> MetaRamSuite {
    let episodes = vec![
        // Disjoint DEVELOPMENT split (where harness skills are discovered).
        RamEpisode {
            episode_id: "ep-dev-01".into(),
            family: EvalFamily::Development,
            events: vec![
                RamEvent::Assert {
                    assertion_id: "d-1".into(),
                    key: "build.channel".into(),
                    value: "alpha".into(),
                    source_id: "src-dev-1".into(),
                    epoch: 1,
                },
                RamEvent::Assert {
                    assertion_id: "d-2".into(),
                    key: "build.owner".into(),
                    value: "alice".into(),
                    source_id: "src-dev-2".into(),
                    epoch: 1,
                },
                RamEvent::Retract {
                    assertion_id: "d-1".into(),
                    epoch: 2,
                },
                RamEvent::Assert {
                    assertion_id: "d-3".into(),
                    key: "build.channel".into(),
                    value: "beta".into(),
                    source_id: "src-dev-3".into(),
                    epoch: 2,
                },
            ],
            queries: vec![
                RamQuerySpec {
                    query_id: "q-dev-corrected-channel".into(),
                    family: EvalFamily::Development,
                    kind: RamQueryKind::SimpleCorrection,
                    key: "build.channel".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "corrected to beta".into(),
                },
                RamQuerySpec {
                    query_id: "q-dev-unaffected-owner".into(),
                    family: EvalFamily::Development,
                    kind: RamQueryKind::UnaffectedFact,
                    key: "build.owner".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "alice unchanged".into(),
                },
            ],
        },
        // Disjoint SELECTION split (candidate harness validation).
        RamEpisode {
            episode_id: "ep-sel-01".into(),
            family: EvalFamily::Selection,
            events: vec![
                RamEvent::Assert {
                    assertion_id: "s-1".into(),
                    key: "cache.mode".into(),
                    value: "write-through".into(),
                    source_id: "src-sel-1".into(),
                    epoch: 1,
                },
                RamEvent::Retract {
                    assertion_id: "s-1".into(),
                    epoch: 2,
                },
                RamEvent::Assert {
                    assertion_id: "s-2".into(),
                    key: "cache.ttl".into(),
                    value: "300s".into(),
                    source_id: "src-sel-2".into(),
                    epoch: 2,
                },
            ],
            queries: vec![
                RamQuerySpec {
                    query_id: "q-sel-retracted-mode".into(),
                    family: EvalFamily::Selection,
                    kind: RamQueryKind::RetractionToUnknown,
                    key: "cache.mode".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "retracted to Unknown".into(),
                },
                RamQuerySpec {
                    query_id: "q-sel-initial-ttl".into(),
                    family: EvalFamily::Selection,
                    kind: RamQueryKind::InitialFact,
                    key: "cache.ttl".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "300s".into(),
                },
            ],
        },
        // Disjoint FINAL evaluation split (unseen correction, retraction, partial
        // support withdrawal, simultaneous conflict, unaffected, and unknown facts).
        RamEpisode {
            episode_id: "ep-final-01".into(),
            family: EvalFamily::Final,
            events: vec![
                RamEvent::Assert {
                    assertion_id: "f-1".into(),
                    key: "deploy.region".into(),
                    value: "us-west-2".into(),
                    source_id: "src-f-1".into(),
                    epoch: 1,
                },
                RamEvent::Retract {
                    assertion_id: "f-1".into(),
                    epoch: 2,
                },
                RamEvent::Assert {
                    assertion_id: "f-2".into(),
                    key: "deploy.region".into(),
                    value: "eu-west-1".into(),
                    source_id: "src-f-2".into(),
                    epoch: 2,
                },
                // Duplicate support + partial withdrawal on deploy.replicas
                RamEvent::Assert {
                    assertion_id: "f-3".into(),
                    key: "deploy.replicas".into(),
                    value: "4".into(),
                    source_id: "src-f-3".into(),
                    epoch: 1,
                },
                RamEvent::Assert {
                    assertion_id: "f-4".into(),
                    key: "deploy.replicas".into(),
                    value: "4".into(),
                    source_id: "src-f-4".into(),
                    epoch: 2,
                },
                RamEvent::Retract {
                    assertion_id: "f-3".into(),
                    epoch: 3,
                },
                // Final withdrawal on deploy.freeze_window -> Unknown
                RamEvent::Assert {
                    assertion_id: "f-5".into(),
                    key: "deploy.freeze_window".into(),
                    value: "friday-1800z".into(),
                    source_id: "src-f-5".into(),
                    epoch: 1,
                },
                RamEvent::Retract {
                    assertion_id: "f-5".into(),
                    epoch: 3,
                },
                // Unseen simultaneous conflict on deploy.canary_pct (neither retracted!)
                RamEvent::Assert {
                    assertion_id: "f-6".into(),
                    key: "deploy.canary_pct".into(),
                    value: "10".into(),
                    source_id: "src-f-6".into(),
                    epoch: 2,
                },
                RamEvent::Assert {
                    assertion_id: "f-7".into(),
                    key: "deploy.canary_pct".into(),
                    value: "25".into(),
                    source_id: "src-f-7".into(),
                    epoch: 3,
                },
                // Unaffected fact
                RamEvent::Assert {
                    assertion_id: "f-8".into(),
                    key: "deploy.oncall".into(),
                    value: "team-sre".into(),
                    source_id: "src-f-8".into(),
                    epoch: 1,
                },
            ],
            queries: vec![
                RamQuerySpec {
                    query_id: "q-final-correction-region".into(),
                    family: EvalFamily::Final,
                    kind: RamQueryKind::SimpleCorrection,
                    key: "deploy.region".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "eu-west-1".into(),
                },
                RamQuerySpec {
                    query_id: "q-final-partial-withdrawal-replicas".into(),
                    family: EvalFamily::Final,
                    kind: RamQueryKind::DuplicateSupportPartialWithdrawal,
                    key: "deploy.replicas".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "4 survives via f-4".into(),
                },
                RamQuerySpec {
                    query_id: "q-final-retraction-freeze".into(),
                    family: EvalFamily::Final,
                    kind: RamQueryKind::RetractionToUnknown,
                    key: "deploy.freeze_window".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "retracted -> Unknown".into(),
                },
                RamQuerySpec {
                    query_id: "q-final-conflict-canary".into(),
                    family: EvalFamily::Final,
                    kind: RamQueryKind::UnseenConflictPreservation,
                    key: "deploy.canary_pct".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "simultaneous conflict [10, 25]".into(),
                },
                RamQuerySpec {
                    query_id: "q-final-unaffected-oncall".into(),
                    family: EvalFamily::Final,
                    kind: RamQueryKind::UnaffectedFact,
                    key: "deploy.oncall".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "team-sre".into(),
                },
                RamQuerySpec {
                    query_id: "q-final-unknown-rollback".into(),
                    family: EvalFamily::Final,
                    kind: RamQueryKind::UnknownFact,
                    key: "deploy.rollback_token".into(),
                    context_budget_bytes: 1536,
                    private_expected_note: "missing -> Unknown".into(),
                },
            ],
        },
    ];

    MetaRamSuite {
        id: META_RAM_SUITE_ID.into(),
        reader_policy_id: "answer-blind-deterministic-reader-v1".into(),
        context_budget_bytes: 1536,
        episodes,
    }
}
