# Architecture and ownership

## Boundaries

| Component | Owns |
| --- | --- |
| Memory Lab core | Fixture semantics, independent oracle, experiment observations, metric definitions |
| Memory Lab shell | CLI, fresh output directories, serialization, external adapter execution and measured effects |
| Mneme | Workspace, evidence policy, production recall, retention, native evaluation and human interfaces |
| Memory IR | Typed contracts, invalidation, conflict policy, epoch-bound querying and recovery |
| RSI Lab | Learned memory policies, training, checkpoint qualification and downstream agent learning |
| Inference Lab | Model execution and reusable model/backend measurement |

The initial executable has one Rust package with a pure library and a CLI
shell. The baseline adapters are synthetic implementations used to exercise the
lab's protocol. They do not wrap Mneme or Memory IR.

## Data separation

The scenario supplies an ordered sequence of checkpoints and queries. An
adapter sees each checkpoint's events and the current query. The evaluator
recomputes expected answers from the history prefix and scores observed answers
after they return. No expected-answer parameter belongs on an adapter method.
This is an in-process protocol boundary, not process or security isolation; an
adversarial plugin requires a separately designed containment boundary.

The oracle independently replays history; the `active-records` arm maintains
state incrementally. The `latest-assertion` arm intentionally discards
information needed for retraction and conflict handling. Their disagreement is
a negative control for the evaluator, not evidence of a competitive research
result.

## Future real adapters

Each real adapter must identify its implementation revision, backend revision,
configuration, capabilities, and resource bounds. Its declared capability
profile determines whether an experiment applies. Unsupported cases remain
visible and prevent a claimed complete comparison.

An adapter may translate events and normalize equivalent answers. It must not
quietly implement a backend's missing retention, derivation, conflict, or scope
policy. Translation overhead belongs in cost accounting. Adapters must use
fresh isolated state for each arm/scenario and retain the backend revision or
snapshot actually queried.

The first real comparison should use a small semantic intersection. Extend
derived-state rules, scope, time, and consolidation only when the common
meaning and supported interfaces are explicit.

## Result interpretation

The seed's JSON is a record of a completed synthetic run, including the
inaccurate arm. It is not an evidence admission system, release gate, signed
receipt, or independent reproduction service. Future run manifests should bind
results to exact inputs and source without moving producer-owned admission or
publication decisions into the lab.
