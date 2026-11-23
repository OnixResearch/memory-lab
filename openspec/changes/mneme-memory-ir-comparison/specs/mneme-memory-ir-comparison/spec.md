# Pinned Mneme & Memory IR comparison requirements

## ADDED Requirements

### Requirement: Pinned Mneme and Memory IR adapter boundaries with honest execution separation

The harness SHALL pin exact observed commits for `OnixResearch/mneme` (`f689b71623809f65f255727e4cf2557fda043a17`) and `OnixResearch/memory-ir` (`5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`), keep their semantics and maintenance policies distinct, isolate each arm's workspace and visible input, and separate bounded contract harnesses from unavailable live binaries without collapsing execution/capability outcomes into semantic `Unknown`.

#### Scenario: Matched comparison and decision-impact qualification run deterministically

- **GIVEN** `mneme-memory-ir-comparison-v1` including corrections, independent support, final-support withdrawal, conflict/resolution, unaffected facts, unknown facts, stale-epoch refusal, and the Mneme #20 decision-impact slice
- **WHEN** `memory-lab mneme-memory-ir-benchmark --out NEW_DIR` runs
- **THEN** pinned Mneme and Memory IR (`Rebuild`, `Withhold`, `Unplanned`) contract arms SHALL retain exact commit pins, distinct maintenance-policy identities, workspace IDs, citation validity, and explicit `UnsupportedCapability` on unsupported derived-rule impact enumeration
- **AND** `latest-assertion-baseline` and `stale-wrapper-negative-control` SHALL be caught by the independent replay oracle
- **AND** `mneme-native-binary-unavailable` SHALL report `UnavailableDependency` distinctly from semantic `Unknown`
- **AND** perturbing evaluator-only expected labels SHALL leave adapter-visible SHA-256 digests and observed outputs identical
- **AND** reordering independent same-checkpoint assertions SHALL preserve normalized answers
