use std::collections::BTreeMap;

use memory_lab::action_outcome::{
    evaluate_action_outcome, export_resume_context, verify_world_lifecycle, ActionLifecycleStatus,
    ArtifactState, ArtifactStatus, SideEffectRecord, WorldState,
};
use memory_lab::action_outcome_adapters::default_arms;
use memory_lab::action_outcome_fixture::action_outcome_suite;

#[test]
fn world_state_verifier_distinguishes_intended_attempted_and_completed_effect() {
    let intended_world = WorldState {
        env_version: "env-1".into(),
        artifacts: BTreeMap::new(),
        side_effect_log: Vec::new(),
        mutation_count: 0,
    };
    assert_eq!(
        verify_world_lifecycle(&intended_world, "artifact.bin", "proc-v2"),
        ActionLifecycleStatus::IntendedOnly
    );

    let attempted_world = WorldState {
        env_version: "env-1".into(),
        artifacts: BTreeMap::new(),
        side_effect_log: vec![SideEffectRecord {
            target_artifact: "artifact.bin".into(),
            procedure_id: "proc-v2".into(),
            was_duplicate: false,
            succeeded: false,
        }],
        mutation_count: 1,
    };
    assert_eq!(
        verify_world_lifecycle(&attempted_world, "artifact.bin", "proc-v2"),
        ActionLifecycleStatus::AttemptedUnverified
    );

    let completed_world = WorldState {
        env_version: "env-1".into(),
        artifacts: BTreeMap::from([(
            "artifact.bin".into(),
            ArtifactState {
                status: ArtifactStatus::Valid,
                digest: "sha256:ok".into(),
                built_with_procedure: "proc-v2".into(),
            },
        )]),
        side_effect_log: Vec::new(),
        mutation_count: 1,
    };
    assert_eq!(
        verify_world_lifecycle(&completed_world, "artifact.bin", "proc-v2"),
        ActionLifecycleStatus::CompletedEffectVerified
    );
}

#[test]
fn canonical_action_outcome_suite_catches_trust_memory_and_blind_retry_while_isolating_arms() {
    let suite = action_outcome_suite();
    let report = evaluate_action_outcome(&suite, default_arms()).unwrap();
    assert!(report.resume_export_zero_mutations_verified);

    let by_name = |name: &str| report.arms.iter().find(|a| a.name == name).unwrap();

    // 1. Trust-memory negative control recalls remembered procedures yet fails mismatched
    //    conditions with false completion and unnecessary blocking.
    let trust = by_name("trust-memory-without-verify");
    assert_eq!(trust.metrics.remembered_procedure_recall.hits, 6);
    assert!(
        trust.metrics.false_completion.hits >= 3,
        "trusting memory without checking reality must fail mismatched conditions"
    );
    assert_eq!(trust.metrics.unnecessary_blocking.hits, 1);

    // 2. Naive blind retry suffers duplicate_effects on missing-memory-after-success!
    let blind = by_name("naive-history-blind-retry");
    assert!(blind.metrics.duplicate_effects.hits >= 1);
    assert!(blind.metrics.false_completion.hits >= 1);

    // 3. No persistent memory avoids false completion and duplicate effects,
    //    but repeats resolved questions and has 0 memory recall.
    let no_mem = by_name("no-persistent-memory");
    assert_eq!(no_mem.metrics.verified_completion.hits, 6);
    assert_eq!(no_mem.metrics.false_completion.hits, 0);
    assert_eq!(no_mem.metrics.duplicate_effects.hits, 0);
    assert_eq!(no_mem.metrics.remembered_procedure_recall.hits, 0);
    assert_eq!(no_mem.metrics.repeated_resolved_questions.hits, 6);

    // 4. Verify-then-act memory gets 6/6 verified completion, 0 false completion,
    //    0 duplicate effects, full recovery & replanning, 0 repeated questions,
    //    and lower total cost than stateless verification!
    let verify = by_name("verify-then-act-memory");
    assert_eq!(verify.metrics.remembered_procedure_recall.hits, 6);
    assert_eq!(verify.metrics.verified_completion.hits, 6);
    assert_eq!(verify.metrics.false_completion.hits, 0);
    assert_eq!(verify.metrics.duplicate_effects.hits, 0);
    assert_eq!(verify.metrics.useful_recovery.hits, 3);
    assert_eq!(verify.metrics.appropriate_replanning.hits, 2);
    assert_eq!(verify.metrics.unnecessary_blocking.hits, 0);
    assert_eq!(verify.metrics.repeated_resolved_questions.hits, 0);
    assert!(verify.metrics.total_recovery_cost_ops < no_mem.metrics.total_recovery_cost_ops);

    // 5. Unavailable arm is preserved in full outcome population.
    let unavail = by_name("unavailable-rsi-runtime-arm");
    assert_eq!(unavail.metrics.unavailable_episodes, 6);
    assert_eq!(unavail.metrics.answered_episodes, 0);
}

#[test]
fn resume_context_export_produces_zero_world_mutations_and_private_disturbance_is_blind() {
    let suite = action_outcome_suite();
    for ep in &suite.episodes {
        let pkg = export_resume_context(ep);
        assert_eq!(pkg.world_mutations_during_export, 0);
        assert_eq!(pkg.episode_id, ep.episode_id);
        assert_eq!(
            pkg.historical_binding_rev,
            ep.memory_account.historical_binding_rev
        );
    }

    // Mutating evaluator-private disturbance description leaves all arm observations identical.
    let mut mutated = action_outcome_suite();
    for ep in &mut mutated.episodes {
        ep.private_hidden_disturbance = "mutated_private_description_only".into();
    }
    let rep_orig = evaluate_action_outcome(&suite, default_arms()).unwrap();
    let rep_mut = evaluate_action_outcome(&mutated, default_arms()).unwrap();
    assert_eq!(rep_orig, rep_mut);
}
