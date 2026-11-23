//! Frozen mini-repository snapshot and disjoint cohorts for corpus-only
//! preparation comparison (issue #9).

use crate::corpus_prep::{
    BudgetGridPoint, CorpusPrepSuite, RepoCorpusSnapshot, RepoFile, StudyCohort, StudyQuerySpec,
    CORPUS_PREP_SUITE_ID,
};

pub fn corpus_prep_suite() -> CorpusPrepSuite {
    let corpus = RepoCorpusSnapshot {
        repo_id: "mini-ledger-repo".into(),
        snapshot_revision: "snap-v1-frozen".into(),
        files: vec![
            RepoFile {
                path: "src/config.rs".into(),
                symbols: vec!["MAX_RETRIES".into(), "DEFAULT_TIMEOUT_MS".into()],
                invariants: vec![
                    ("max_retries".into(), "3".into()),
                    ("default_timeout_ms".into(), "1500".into()),
                ],
                depends_on: vec![],
                body: "pub const MAX_RETRIES: u32 = 3; pub const DEFAULT_TIMEOUT_MS: u64 = 1500;"
                    .into(),
            },
            RepoFile {
                path: "src/wal.rs".into(),
                symbols: vec!["append_entry".into(), "WAL_SYNC_MODE".into()],
                invariants: vec![
                    ("wal_sync_mode".into(), "fsync_per_commit".into()),
                    ("wal_checksum".into(), "crc32c".into()),
                ],
                depends_on: vec!["src/config.rs".into()],
                body: "WAL appends use crc32c and fsync_per_commit before acknowledging.".into(),
            },
            RepoFile {
                path: "src/lease.rs".into(),
                symbols: vec!["acquire_lease".into(), "LEASE_TTL_SECS".into()],
                invariants: vec![
                    ("lease_ttl_secs".into(), "30".into()),
                    ("lease_fencing_monotonic".into(), "strict_u64".into()),
                ],
                depends_on: vec!["src/wal.rs".into()],
                body: "Leases expire after 30s and issue strictly monotonic u64 fence tokens.".into(),
            },
            RepoFile {
                path: "src/compactor.rs".into(),
                symbols: vec!["compact_segment".into(), "TOMBSTONE_GRACE_EPOCHS".into()],
                invariants: vec![
                    ("tombstone_grace_epochs".into(), "2".into()),
                    ("compaction_atomic_swap".into(), "rename_then_fsync_dir".into()),
                ],
                depends_on: vec!["src/wal.rs".into(), "src/lease.rs".into()],
                body: "Compactor retains tombstones for 2 epochs and swaps via rename_then_fsync_dir.".into(),
            },
            RepoFile {
                path: "src/router.rs".into(),
                symbols: vec!["route_shard".into(), "SHARD_HASH_ALGO".into()],
                invariants: vec![
                    ("shard_hash_algo".into(), "jump_consistent_hash".into()),
                    ("quorum_formula".into(), "floor_n_div_2_plus_1".into()),
                ],
                depends_on: vec!["src/config.rs".into(), "src/lease.rs".into()],
                body: "Router maps keys with jump_consistent_hash and requires floor_n_div_2_plus_1 quorum.".into(),
            },
            RepoFile {
                path: "src/audit.rs".into(),
                symbols: vec!["verify_audit_chain".into(), "AUDIT_DIGEST".into()],
                invariants: vec![
                    ("audit_digest".into(), "sha256_chained".into()),
                    ("audit_retention_days".into(), "365".into()),
                ],
                depends_on: vec!["src/wal.rs".into(), "src/compactor.rs".into()],
                body: "Audit log uses sha256_chained digests retained for 365 days.".into(),
            },
        ],
    };

    let queries = vec![
        // StudyBench-style development qualification cohort (4 queries)
        StudyQuerySpec {
            query_id: "sb-dev-1-retries".into(),
            cohort: StudyCohort::StudyBenchDevMechanics,
            question_text: "What is MAX_RETRIES in the repository config?".into(),
            lookup_key: "max_retries".into(),
            target_symbol: "MAX_RETRIES".into(),
            raw_hop_depth: 1,
            executable_expected_value: "3".into(),
            has_executable_check: true,
            hidden_rubric_note: "dev-check-retries".into(),
        },
        StudyQuerySpec {
            query_id: "sb-dev-2-wal-sync".into(),
            cohort: StudyCohort::StudyBenchDevMechanics,
            question_text: "What durability sync mode does the WAL enforce?".into(),
            lookup_key: "wal_sync_mode".into(),
            target_symbol: "WAL_SYNC_MODE".into(),
            raw_hop_depth: 2,
            executable_expected_value: "fsync_per_commit".into(),
            has_executable_check: true,
            hidden_rubric_note: "dev-check-wal".into(),
        },
        StudyQuerySpec {
            query_id: "sb-dev-3-lease-ttl".into(),
            cohort: StudyCohort::StudyBenchDevMechanics,
            question_text: "What is the lease expiration TTL in seconds?".into(),
            lookup_key: "lease_ttl_secs".into(),
            target_symbol: "LEASE_TTL_SECS".into(),
            raw_hop_depth: 3,
            executable_expected_value: "30".into(),
            has_executable_check: true,
            hidden_rubric_note: "dev-check-lease".into(),
        },
        StudyQuerySpec {
            query_id: "sb-dev-4-wal-crc".into(),
            cohort: StudyCohort::StudyBenchDevMechanics,
            question_text: "Which checksum protects WAL entries?".into(),
            lookup_key: "wal_checksum".into(),
            target_symbol: "append_entry".into(),
            raw_hop_depth: 2,
            executable_expected_value: "crc32c".into(),
            has_executable_check: true,
            hidden_rubric_note: "dev-check-crc".into(),
        },
        // Lineage-disjoint final cohort (6 queries)
        StudyQuerySpec {
            query_id: "final-1-tombstone-grace".into(),
            cohort: StudyCohort::LineageDisjointFinal,
            question_text: "How many epochs are tombstones retained before GC?".into(),
            lookup_key: "tombstone_grace_epochs".into(),
            target_symbol: "TOMBSTONE_GRACE_EPOCHS".into(),
            raw_hop_depth: 4,
            executable_expected_value: "2".into(),
            has_executable_check: true,
            hidden_rubric_note: "final-check-tombstone".into(),
        },
        StudyQuerySpec {
            query_id: "final-2-atomic-swap".into(),
            cohort: StudyCohort::LineageDisjointFinal,
            question_text: "How does segment compaction swap files atomically?".into(),
            lookup_key: "compaction_atomic_swap".into(),
            target_symbol: "compact_segment".into(),
            raw_hop_depth: 5,
            executable_expected_value: "rename_then_fsync_dir".into(),
            has_executable_check: true,
            hidden_rubric_note: "final-check-swap".into(),
        },
        StudyQuerySpec {
            query_id: "final-3-shard-hash".into(),
            cohort: StudyCohort::LineageDisjointFinal,
            question_text: "Which consistent hash algorithm routes keys to shards?".into(),
            lookup_key: "shard_hash_algo".into(),
            target_symbol: "SHARD_HASH_ALGO".into(),
            raw_hop_depth: 4,
            executable_expected_value: "jump_consistent_hash".into(),
            has_executable_check: true,
            hidden_rubric_note: "final-check-hash".into(),
        },
        StudyQuerySpec {
            query_id: "final-4-quorum".into(),
            cohort: StudyCohort::LineageDisjointFinal,
            question_text: "What quorum formula does the router enforce?".into(),
            lookup_key: "quorum_formula".into(),
            target_symbol: "route_shard".into(),
            raw_hop_depth: 5,
            executable_expected_value: "floor_n_div_2_plus_1".into(),
            has_executable_check: true,
            hidden_rubric_note: "final-check-quorum".into(),
        },
        StudyQuerySpec {
            query_id: "final-5-audit-digest".into(),
            cohort: StudyCohort::LineageDisjointFinal,
            question_text: "What digest scheme verifies the audit log chain?".into(),
            lookup_key: "audit_digest".into(),
            target_symbol: "AUDIT_DIGEST".into(),
            raw_hop_depth: 6,
            executable_expected_value: "sha256_chained".into(),
            has_executable_check: true,
            hidden_rubric_note: "final-check-audit".into(),
        },
        StudyQuerySpec {
            query_id: "final-6-fencing".into(),
            cohort: StudyCohort::LineageDisjointFinal,
            question_text: "What monotonicity guarantee applies to lease fence tokens?".into(),
            lookup_key: "lease_fencing_monotonic".into(),
            target_symbol: "acquire_lease".into(),
            raw_hop_depth: 4,
            executable_expected_value: "strict_u64".into(),
            has_executable_check: true,
            hidden_rubric_note: "final-check-fence".into(),
        },
        // Retention / regression tasks (2 queries)
        StudyQuerySpec {
            query_id: "regr-1-timeout".into(),
            cohort: StudyCohort::RetentionRegression,
            question_text: "What is DEFAULT_TIMEOUT_MS in config?".into(),
            lookup_key: "default_timeout_ms".into(),
            target_symbol: "DEFAULT_TIMEOUT_MS".into(),
            raw_hop_depth: 1,
            executable_expected_value: "1500".into(),
            has_executable_check: true,
            hidden_rubric_note: "regr-check-timeout".into(),
        },
        StudyQuerySpec {
            query_id: "regr-2-audit-days".into(),
            cohort: StudyCohort::RetentionRegression,
            question_text: "How many days are audit logs retained?".into(),
            lookup_key: "audit_retention_days".into(),
            target_symbol: "verify_audit_chain".into(),
            raw_hop_depth: 5,
            executable_expected_value: "365".into(),
            has_executable_check: true,
            hidden_rubric_note: "regr-check-audit-days".into(),
        },
    ];

    CorpusPrepSuite {
        id: CORPUS_PREP_SUITE_ID.into(),
        common_instructions: "Inspect the frozen repository snapshot only; extract exact file symbols and invariants without assuming downstream questions.".into(),
        prep_budget_ops: 200,
        budget_grid: vec![
            BudgetGridPoint {
                max_query_ops: 16,
                weight_bp: 2500,
            },
            BudgetGridPoint {
                max_query_ops: 32,
                weight_bp: 2500,
            },
            BudgetGridPoint {
                max_query_ops: 64,
                weight_bp: 2500,
            },
            BudgetGridPoint {
                max_query_ops: 128,
                weight_bp: 2500,
            },
        ],
        corpus,
        queries,
    }
}
