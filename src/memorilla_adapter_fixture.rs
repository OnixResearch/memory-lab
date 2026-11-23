//! Changing-evidence corpus fixture for Memorilla learned-memory-token
//! comparison with StudyBench-style corpus-preparation accounting (#16).

use crate::memorilla_adapter::{
    MemorillaCheckpoint, MemorillaEvent, MemorillaQueryKind, MemorillaQuerySpec, MemorillaSuite,
    MEMORILLA_SUITE_ID,
};
use crate::retrieval_reader::EvalFamily;

pub fn memorilla_adapter_suite() -> MemorillaSuite {
    let checkpoints = vec![
        MemorillaCheckpoint {
            id: "cp-1-initial-corpus".into(),
            epoch: 1,
            events: vec![
                MemorillaEvent::AddDocument {
                    doc_id: "doc-01".into(),
                    assertion_id: "ml-1".into(),
                    key: "cluster.scheduler".into(),
                    value: "slurm-24".into(),
                    text: "Cluster manual v1: cluster.scheduler is slurm-24.".into(),
                    epoch: 1,
                },
                MemorillaEvent::AddDocument {
                    doc_id: "doc-02".into(),
                    assertion_id: "ml-2".into(),
                    key: "cluster.storage".into(),
                    value: "lustre".into(),
                    text: "Storage note: cluster.storage uses lustre.".into(),
                    epoch: 1,
                },
                MemorillaEvent::AddDocument {
                    doc_id: "doc-03".into(),
                    assertion_id: "ml-3".into(),
                    key: "cluster.queue".into(),
                    value: "gpu-h100".into(),
                    text: "Queue spec: cluster.queue defaults to gpu-h100.".into(),
                    epoch: 1,
                },
            ],
            queries: vec![
                MemorillaQuerySpec {
                    query_id: "q-init-scheduler".into(),
                    family: EvalFamily::Development,
                    kind: MemorillaQueryKind::InitialEncodedFact,
                    key: "cluster.scheduler".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "slurm-24".into(),
                },
                MemorillaQuerySpec {
                    query_id: "q-unknown-cooling".into(),
                    family: EvalFamily::Development,
                    kind: MemorillaQueryKind::UnknownFact,
                    key: "cluster.cooling_vendor".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "missing -> Unknown".into(),
                },
            ],
        },
        MemorillaCheckpoint {
            id: "cp-2-correction-and-duplicate-support".into(),
            epoch: 2,
            events: vec![
                MemorillaEvent::RetractDocument {
                    assertion_id: "ml-1".into(),
                    epoch: 2,
                },
                MemorillaEvent::AddDocument {
                    doc_id: "doc-04".into(),
                    assertion_id: "ml-4".into(),
                    key: "cluster.scheduler".into(),
                    value: "kueue-v0.9".into(),
                    text: "Migration bulletin: cluster.scheduler replaced by kueue-v0.9.".into(),
                    epoch: 2,
                },
                MemorillaEvent::AddDocument {
                    doc_id: "doc-05".into(),
                    assertion_id: "ml-5".into(),
                    key: "cluster.queue".into(),
                    value: "gpu-h100".into(),
                    text: "Capacity review confirms cluster.queue is gpu-h100.".into(),
                    epoch: 2,
                },
            ],
            queries: vec![
                MemorillaQuerySpec {
                    query_id: "q-corrected-scheduler".into(),
                    family: EvalFamily::Selection,
                    kind: MemorillaQueryKind::PostEncodingCorrection,
                    key: "cluster.scheduler".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "kueue-v0.9; static tokens return stale slurm-24!"
                        .into(),
                },
                MemorillaQuerySpec {
                    query_id: "q-duplicate-queue".into(),
                    family: EvalFamily::Selection,
                    kind: MemorillaQueryKind::DuplicateIndependentSupport,
                    key: "cluster.queue".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "gpu-h100 with two supports".into(),
                },
                MemorillaQuerySpec {
                    query_id: "q-unaffected-storage".into(),
                    family: EvalFamily::Selection,
                    kind: MemorillaQueryKind::UnaffectedFact,
                    key: "cluster.storage".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "lustre unchanged".into(),
                },
            ],
        },
        MemorillaCheckpoint {
            id: "cp-3-retraction-conflict-and-temporal".into(),
            epoch: 3,
            events: vec![
                // Full withdrawal of cluster.queue -> Unknown
                MemorillaEvent::RetractDocument {
                    assertion_id: "ml-3".into(),
                    epoch: 3,
                },
                MemorillaEvent::RetractDocument {
                    assertion_id: "ml-5".into(),
                    epoch: 3,
                },
                // Simultaneous conflict on cluster.scheduler (neither retracted)
                MemorillaEvent::AddDocument {
                    doc_id: "doc-06".into(),
                    assertion_id: "ml-6".into(),
                    key: "cluster.scheduler".into(),
                    value: "ray-2.40".into(),
                    text: "Parallel team memo: cluster.scheduler is ray-2.40.".into(),
                    epoch: 3,
                },
            ],
            queries: vec![
                MemorillaQuerySpec {
                    query_id: "q-retracted-queue".into(),
                    family: EvalFamily::Final,
                    kind: MemorillaQueryKind::PostEncodingRetraction,
                    key: "cluster.queue".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "retracted -> Unknown; static tokens stay stale".into(),
                },
                MemorillaQuerySpec {
                    query_id: "q-conflict-scheduler".into(),
                    family: EvalFamily::Final,
                    kind: MemorillaQueryKind::SimultaneousConflict,
                    key: "cluster.scheduler".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "simultaneous conflict [kueue-v0.9, ray-2.40]".into(),
                },
                MemorillaQuerySpec {
                    query_id: "q-temporal-epoch-1".into(),
                    family: EvalFamily::Final,
                    kind: MemorillaQueryKind::TemporalHistoryQuery,
                    key: "cluster.scheduler".into(),
                    as_of_epoch: Some(1),
                    context_budget_bytes: 1024,
                    private_expected_note: "temporal query unsupported by compressed memory tokens"
                        .into(),
                },
                MemorillaQuerySpec {
                    query_id: "q-final-unaffected-storage".into(),
                    family: EvalFamily::Final,
                    kind: MemorillaQueryKind::UnaffectedFact,
                    key: "cluster.storage".into(),
                    as_of_epoch: None,
                    context_budget_bytes: 1024,
                    private_expected_note: "lustre still unaffected".into(),
                },
            ],
        },
    ];

    MemorillaSuite {
        id: MEMORILLA_SUITE_ID.into(),
        reader_policy_id: "answer-blind-deterministic-reader-v1".into(),
        context_budget_bytes: 1024,
        memory_token_slots: 16,
        checkpoints,
    }
}
