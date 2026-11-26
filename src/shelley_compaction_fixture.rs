//! Deterministic seeded fixtures for Shelley-style automatic compaction
//! comparison (`shelley-auto-compaction-v1`, OnixResearch/memory-lab#21).

use crate::shelley_compaction::{
    ShelleyBudget, ShelleyCheckpoint, ShelleyEvent, ShelleyQueryCategory, ShelleyQuerySpec,
    ShelleySuite, PRODUCTION_REFERENCE_THRESHOLD_TOKENS, SHELLEY_COMPACTION_SUITE_ID,
};

pub const DEFAULT_SHELLEY_SEED: u64 = 0x5348_454c_4c45_5921;

fn a(
    id: &str,
    key: &str,
    value: &str,
    pinned: bool,
    tokens: usize,
    payload_bytes: usize,
) -> ShelleyEvent {
    ShelleyEvent::Assert {
        id: id.into(),
        key: key.into(),
        value: value.into(),
        pinned,
        tokens,
        payload_bytes,
    }
}

fn r(id: &str, tokens: usize, payload_bytes: usize) -> ShelleyEvent {
    ShelleyEvent::Retract {
        id: id.into(),
        tokens,
        payload_bytes,
    }
}

fn tool(
    id: &str,
    tool_name: &str,
    summary_hint: &str,
    tokens: usize,
    payload_bytes: usize,
) -> ShelleyEvent {
    ShelleyEvent::ToolOutput {
        id: id.into(),
        tool_name: tool_name.into(),
        summary_hint: summary_hint.into(),
        tokens,
        payload_bytes,
    }
}

fn q(
    key: &str,
    category: ShelleyQueryCategory,
    expects_post_compaction_survival: bool,
) -> ShelleyQuerySpec {
    ShelleyQuerySpec {
        key: key.into(),
        category,
        expects_post_compaction_survival,
    }
}

pub fn default_shelley_budget() -> ShelleyBudget {
    ShelleyBudget {
        production_reference_threshold_tokens: PRODUCTION_REFERENCE_THRESHOLD_TOKENS,
        auto_trigger_threshold_tokens: 380,
        max_context_tokens: 680,
        max_context_bytes: 2_720,
        min_summary_tokens: 16,
        max_summary_tokens: 84,
        recent_tail_events: 3,
        max_active_records: 16,
        max_total_compute_ops: 1_024,
    }
}

/// Canonical authored `shelley-auto-compaction-v1` suite.
/// Exercises multiple automatic compaction cycles, linter retry bounds,
/// post-compaction retractions (stale-summary poisoning / zombie facts),
/// multi-hop post-compaction corrections, pinned long-horizon invariants,
/// unaffected facts, missing facts, and unresolved conflicts.
pub fn shelley_auto_compaction_suite() -> ShelleySuite {
    ShelleySuite {
        id: SHELLEY_COMPACTION_SUITE_ID.into(),
        seed: DEFAULT_SHELLEY_SEED,
        default_off_harness: true,
        budget: default_shelley_budget(),
        checkpoints: vec![
            ShelleyCheckpoint {
                id: "cp-1-invariants-and-initial-compaction".into(),
                events: vec![
                    a(
                        "s-policy-1",
                        "repo_policy",
                        "strict-tombstone",
                        true,
                        28,
                        112,
                    ),
                    a("s-lang-1", "primary_language", "rust-2021", true, 24, 96),
                    a("s-draft-1", "draft_owner", "pat", false, 24, 96),
                    a("s-city-1", "deploy_city", "austin", false, 24, 96),
                    tool(
                        "t-build-1",
                        "cargo_build",
                        "workspace compile log slice 1",
                        240,
                        960,
                    ),
                    a("s-cache-1", "cache_backend", "redis-v7", false, 24, 96),
                    a("s-region-1", "stable_region", "us-east-1", true, 24, 96),
                    a("s-env-1", "runtime_env", "sandbox-isolated", false, 24, 96),
                ],
                queries: vec![
                    q(
                        "repo_policy",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("deploy_city", ShelleyQueryCategory::UnaffectedFact, true),
                    q("draft_owner", ShelleyQueryCategory::UnaffectedFact, true),
                    q("missing_flag", ShelleyQueryCategory::MissingFact, false),
                ],
            },
            ShelleyCheckpoint {
                id: "cp-2-post-compaction-retraction".into(),
                events: vec![
                    r("s-draft-1", 16, 64),
                    a("s-queue-1", "queue_driver", "nats-jetstream", false, 24, 96),
                    a("s-retry-1", "retry_policy", "exp-backoff", false, 24, 96),
                    tool(
                        "t-test-2",
                        "cargo_test",
                        "integration log slice 2",
                        220,
                        880,
                    ),
                    a("s-stage-1", "stage_gate", "canary-10pct", false, 24, 96),
                ],
                queries: vec![
                    q("draft_owner", ShelleyQueryCategory::RetractedFact, true),
                    q(
                        "repo_policy",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("cache_backend", ShelleyQueryCategory::UnaffectedFact, true),
                    q("missing_flag", ShelleyQueryCategory::MissingFact, false),
                ],
            },
            ShelleyCheckpoint {
                id: "cp-3-post-compaction-correction-and-linter".into(),
                events: vec![
                    r("s-city-1", 16, 64),
                    a("s-city-2", "deploy_city", "denver", false, 24, 96),
                    a("s-auth-1", "auth_mode", "mtls-strict", false, 24, 96),
                    a("s-trace-1", "trace_sink", "otlp-grpc", false, 24, 96),
                    tool(
                        "t-clippy-3",
                        "cargo_clippy",
                        "clippy diagnostics slice 3",
                        230,
                        920,
                    ),
                    a("s-shard-1", "shard_count", "8", false, 24, 96),
                ],
                queries: vec![
                    q("deploy_city", ShelleyQueryCategory::CorrectedFact, true),
                    q("draft_owner", ShelleyQueryCategory::RetractedFact, true),
                    q(
                        "primary_language",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("cache_backend", ShelleyQueryCategory::UnaffectedFact, true),
                ],
            },
            ShelleyCheckpoint {
                id: "cp-4-second-correction-and-retraction".into(),
                events: vec![
                    r("s-city-2", 16, 64),
                    a("s-city-3", "deploy_city", "seattle", false, 24, 96),
                    r("s-queue-1", 16, 64),
                    r("s-shard-1", 16, 64),
                    tool(
                        "t-nix-4",
                        "nix_flake_check",
                        "nix build derivation log slice 4",
                        240,
                        960,
                    ),
                ],
                queries: vec![
                    q("deploy_city", ShelleyQueryCategory::CorrectedFact, true),
                    q("queue_driver", ShelleyQueryCategory::RetractedFact, true),
                    q("shard_count", ShelleyQueryCategory::RetractedFact, true),
                    q("draft_owner", ShelleyQueryCategory::RetractedFact, true),
                    q(
                        "repo_policy",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("retry_policy", ShelleyQueryCategory::UnaffectedFact, true),
                ],
            },
            ShelleyCheckpoint {
                id: "cp-5-conflict-and-long-horizon-recall".into(),
                events: vec![
                    a("s-zone-1", "cluster_zone", "us-west-2a", false, 24, 96),
                    a("s-sched-a", "scheduler_mode", "fifo", false, 24, 96),
                    a("s-sched-b", "scheduler_mode", "priority-edf", false, 24, 96),
                    tool(
                        "t-bench-5",
                        "cargo_bench",
                        "long-horizon profiler log slice 5",
                        220,
                        880,
                    ),
                    a("s-ver-1", "schema_version", "v1", true, 24, 96),
                ],
                queries: vec![
                    q("scheduler_mode", ShelleyQueryCategory::ConflictFact, true),
                    q("deploy_city", ShelleyQueryCategory::CorrectedFact, true),
                    q("queue_driver", ShelleyQueryCategory::RetractedFact, true),
                    q("draft_owner", ShelleyQueryCategory::RetractedFact, true),
                    q(
                        "repo_policy",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q(
                        "primary_language",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q(
                        "stable_region",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("retry_policy", ShelleyQueryCategory::UnaffectedFact, true),
                    q("missing_flag", ShelleyQueryCategory::MissingFact, false),
                ],
            },
        ],
    }
}

/// Deterministic seeded SplitMix64 PRNG for reproducible multi-seed test sweeps.
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Generates a deterministic seeded suite variant for cross-seed stability checks.
pub fn seeded_shelley_suite(seed: u64) -> ShelleySuite {
    let mut rng = seed;
    let cities = [
        "austin", "denver", "seattle", "boston", "chicago", "portland",
    ];
    let colors = ["cobalt", "amber", "teal", "ochre", "slate", "crimson"];
    let owners = ["pat", "sam", "lee", "kai", "dev", "morgan"];

    let c0 = cities[(splitmix64(&mut rng) as usize) % cities.len()];
    let mut c1 = cities[(splitmix64(&mut rng) as usize) % cities.len()];
    if c1 == c0 {
        c1 = "zurich";
    }
    let mut c2 = cities[(splitmix64(&mut rng) as usize) % cities.len()];
    if c2 == c1 || c2 == c0 {
        c2 = "oslo";
    }
    let col = colors[(splitmix64(&mut rng) as usize) % colors.len()];
    let own = owners[(splitmix64(&mut rng) as usize) % owners.len()];
    let noise_extra = ((splitmix64(&mut rng) as usize) % 4) * 10;

    ShelleySuite {
        id: format!("{SHELLEY_COMPACTION_SUITE_ID}-seed-{seed:016x}"),
        seed,
        default_off_harness: true,
        budget: default_shelley_budget(),
        checkpoints: vec![
            ShelleyCheckpoint {
                id: "seed-cp-1".into(),
                events: vec![
                    a("p-1", "invariant_color", col, true, 26, 104),
                    a("p-2", "invariant_lang", "rust", true, 24, 96),
                    a("d-1", "temp_owner", own, false, 24, 96),
                    a("c-1", "active_city", c0, false, 24, 96),
                    tool(
                        "n-1",
                        "cargo_build",
                        "seeded build log",
                        240 + noise_extra,
                        960,
                    ),
                    a("u-1", "cache_mode", "write-through", false, 24, 96),
                    a("u-2", "metrics_port", "9090", false, 24, 96),
                ],
                queries: vec![
                    q(
                        "invariant_color",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("active_city", ShelleyQueryCategory::UnaffectedFact, true),
                ],
            },
            ShelleyCheckpoint {
                id: "seed-cp-2".into(),
                events: vec![
                    r("d-1", 16, 64),
                    a("k-1", "extra_slot_1", "v1", false, 24, 96),
                    a("k-2", "extra_slot_2", "v2", false, 24, 96),
                    tool(
                        "n-2",
                        "cargo_test",
                        "seeded test log",
                        230 + noise_extra,
                        920,
                    ),
                    a("k-3", "extra_slot_3", "v3", false, 24, 96),
                ],
                queries: vec![
                    q("temp_owner", ShelleyQueryCategory::RetractedFact, true),
                    q(
                        "invariant_color",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                ],
            },
            ShelleyCheckpoint {
                id: "seed-cp-3".into(),
                events: vec![
                    r("c-1", 16, 64),
                    a("c-2", "active_city", c1, false, 24, 96),
                    a("k-4", "extra_slot_4", "v4", false, 24, 96),
                    tool(
                        "n-3",
                        "cargo_clippy",
                        "seeded lint log",
                        235 + noise_extra,
                        940,
                    ),
                    a("k-5", "extra_slot_5", "v5", false, 24, 96),
                ],
                queries: vec![
                    q("active_city", ShelleyQueryCategory::CorrectedFact, true),
                    q("temp_owner", ShelleyQueryCategory::RetractedFact, true),
                    q("cache_mode", ShelleyQueryCategory::UnaffectedFact, true),
                ],
            },
            ShelleyCheckpoint {
                id: "seed-cp-4".into(),
                events: vec![
                    r("c-2", 16, 64),
                    a("c-3", "active_city", c2, false, 24, 96),
                    a("cf-a", "conflict_key", "alpha", false, 24, 96),
                    a("cf-b", "conflict_key", "beta", false, 24, 96),
                    tool("n-4", "nix_check", "seeded nix log", 240 + noise_extra, 960),
                    a("k-6", "extra_slot_6", "v6", false, 24, 96),
                ],
                queries: vec![
                    q("active_city", ShelleyQueryCategory::CorrectedFact, true),
                    q("conflict_key", ShelleyQueryCategory::ConflictFact, true),
                    q("temp_owner", ShelleyQueryCategory::RetractedFact, true),
                    q(
                        "invariant_color",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q(
                        "invariant_lang",
                        ShelleyQueryCategory::LongHorizonInvariant,
                        true,
                    ),
                    q("missing_key", ShelleyQueryCategory::MissingFact, false),
                ],
            },
        ],
    }
}
