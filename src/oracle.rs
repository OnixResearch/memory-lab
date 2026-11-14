//! Independent reference: recompute from the complete prefix for each query.
//! No baseline implementation or retained adapter state is called here.

use std::collections::BTreeSet;

use crate::{Answer, Event};

pub(crate) fn answer(history: &[Event], key: &str) -> Answer {
    let mut values = BTreeSet::new();
    for (position, event) in history.iter().enumerate() {
        if let Event::Assert {
            id,
            key: asserted_key,
            value,
        } = event
        {
            if asserted_key != key {
                continue;
            }
            let withdrawn = history[position + 1..]
                .iter()
                .any(|later| matches!(later, Event::Retract { id: target } if target == id));
            if !withdrawn {
                values.insert(value.clone());
            }
        }
    }
    let mut values: Vec<_> = values.into_iter().collect();
    match values.len() {
        0 => Answer::Unknown,
        1 => Answer::Value(values.remove(0)),
        _ => Answer::Conflict(values),
    }
}
