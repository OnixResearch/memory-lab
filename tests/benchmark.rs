use std::cell::RefCell;
use std::rc::Rc;

use memory_lab::{
    adapters, evaluate, fixture, validate, Answer, Checkpoint, Event, MemoryAdapter, Suite,
};

#[test]
fn independent_oracle_catches_stale_and_conflict_blind_baseline() {
    let report = evaluate(&fixture::correction_retraction(), adapters::baselines()).unwrap();
    let stale = &report.arms[0];
    let active = &report.arms[1];
    assert_eq!(
        (stale.metrics.accuracy.hits, stale.metrics.accuracy.total),
        (22, 24)
    );
    assert_eq!(
        (active.metrics.accuracy.hits, active.metrics.accuracy.total),
        (24, 24)
    );
    let failures: Vec<_> = stale
        .observations
        .iter()
        .filter(|row| !row.correct)
        .map(|row| row.checkpoint.as_str())
        .collect();
    assert_eq!(
        failures,
        ["conflicting-evidence", "all-city-evidence-retracted"]
    );
    assert_eq!(stale.metrics.stale.hits, 1);
    assert_eq!(active.metrics.stale.total, 5);
    assert_eq!(active.metrics.refresh.total, 5);
    assert_eq!(active.metrics.preservation.total, 16);
    assert_eq!(active.metrics.stale.hits, 0);
}

#[test]
fn fixture_exercises_correction_unknown_conflict_and_independent_support() {
    let report = evaluate(&fixture::correction_retraction(), adapters::baselines()).unwrap();
    let rows = &report.arms[1].observations;
    let expected = |checkpoint: &str, query: &str| -> Answer {
        rows.iter()
            .find(|row| row.checkpoint == checkpoint && row.query == query)
            .unwrap()
            .expected
            .clone()
    };
    assert_eq!(expected("correction", "city"), Answer::Value("Lyon".into()));
    assert_eq!(
        expected("correction", "color"),
        Answer::Value("blue".into())
    );
    assert_eq!(
        expected("conflicting-evidence", "city"),
        Answer::Conflict(vec!["Berlin".into(), "Lyon".into()])
    );
    assert_eq!(
        expected("all-city-evidence-retracted", "city"),
        Answer::Unknown
    );
    assert_eq!(
        expected("one-support-retracted", "city"),
        Answer::Value("Oslo".into())
    );
    assert_eq!(expected("initial", "missing"), Answer::Unknown);
}

#[test]
fn fresh_reruns_are_identical() {
    let suite = fixture::correction_retraction();
    assert_eq!(
        evaluate(&suite, adapters::baselines()).unwrap(),
        evaluate(&suite, adapters::baselines()).unwrap()
    );
}

#[test]
fn invalid_event_identity_and_retraction_are_refused_before_observation() {
    struct MustNotRun;
    impl MemoryAdapter for MustNotRun {
        fn name(&self) -> &'static str {
            "must-not-run"
        }
        fn observe(&mut self, _: &Event) {
            panic!("invalid fixture reached adapter");
        }
        fn query(&self, _: &str) -> Answer {
            panic!("invalid fixture reached adapter");
        }
    }
    let mut suite = fixture::correction_retraction();
    suite.checkpoints[0].events.insert(
        0,
        Event::Retract {
            id: "never-asserted".into(),
        },
    );
    assert!(evaluate(&suite, vec![Box::new(MustNotRun)]).is_err());
    let mut suite = fixture::correction_retraction();
    let reused_assertion = suite.checkpoints[0].events[0].clone();
    suite.checkpoints[1].events.push(reused_assertion);
    assert!(validate(&suite).is_err());
}

#[test]
fn adapter_observes_only_current_prefix_and_queries_without_gold() {
    struct Recording {
        seen: Rc<RefCell<Vec<String>>>,
    }
    impl MemoryAdapter for Recording {
        fn name(&self) -> &'static str {
            "recording"
        }
        fn observe(&mut self, event: &Event) {
            self.seen.borrow_mut().push(format!("{event:?}"));
        }
        fn query(&self, key: &str) -> Answer {
            self.seen.borrow_mut().push(format!("query:{key}"));
            Answer::Unknown
        }
    }
    let seen = Rc::new(RefCell::new(Vec::new()));
    let suite = Suite {
        id: "prefix-control".into(),
        checkpoints: vec![
            Checkpoint {
                id: "before".into(),
                events: vec![],
                queries: vec!["secret".into()],
            },
            Checkpoint {
                id: "after".into(),
                events: vec![Event::Assert {
                    id: "s1".into(),
                    key: "secret".into(),
                    value: "later".into(),
                }],
                queries: vec!["secret".into()],
            },
        ],
    };
    evaluate(
        &suite,
        vec![Box::new(Recording {
            seen: Rc::clone(&seen),
        })],
    )
    .unwrap();
    let trace = seen.borrow();
    assert_eq!(trace.len(), 3);
    assert_eq!(trace[0], "query:secret");
    assert!(trace[1].contains("later"));
    assert_eq!(trace[2], "query:secret");
}
