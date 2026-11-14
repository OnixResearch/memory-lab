//! Canonical built-in fixture. Changing any event/query requires a new suite ID.

use crate::{Checkpoint, Event, Suite};

pub fn correction_retraction() -> Suite {
    fn assertion(id: &str, key: &str, value: &str) -> Event {
        Event::Assert {
            id: id.into(),
            key: key.into(),
            value: value.into(),
        }
    }
    fn retract(id: &str) -> Event {
        Event::Retract { id: id.into() }
    }
    let stages = vec![
        (
            "initial",
            vec![
                assertion("city-1", "city", "Paris"),
                assertion("color-1", "color", "blue"),
            ],
        ),
        (
            "correction",
            vec![retract("city-1"), assertion("city-2", "city", "Lyon")],
        ),
        (
            "conflicting-evidence",
            vec![assertion("city-3", "city", "Berlin")],
        ),
        ("conflict-retracted", vec![retract("city-2")]),
        ("all-city-evidence-retracted", vec![retract("city-3")]),
        (
            "fresh-city-evidence",
            vec![assertion("city-4", "city", "Oslo")],
        ),
        (
            "independent-same-value-support",
            vec![assertion("city-5", "city", "Oslo")],
        ),
        ("one-support-retracted", vec![retract("city-4")]),
    ];
    Suite {
        id: "correction-retraction-v1".into(),
        checkpoints: stages
            .into_iter()
            .map(|(id, events)| Checkpoint {
                id: id.into(),
                events,
                queries: vec!["city".into(), "color".into(), "missing".into()],
            })
            .collect(),
    }
}
