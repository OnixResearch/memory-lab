# Pinned Memento case-bank adapter requirements (#13)

## ADDED Requirements

### Requirement: Default-off pinned non-parametric Memento case-bank contract with withdrawn-claim resurfacing visibility

The harness SHALL mark the Memento arm default-off (`opt_in_default_off = true`), pin `Agent-on-the-Fly/Memento@42fbbcac63dd58ed6856c0761357345a58e4f032`, evaluate the non-parametric path (`memory/np_memory.py`) before any parametric Q-function path, declare every unsupported operation explicitly without manufacturing retraction/temporal behavior, and report whether similarity retrieval still returns withdrawn claims after corrections.

#### Scenario: Case-bank correction, withdrawn-claim resurfacing, deferred parametric arm, and unavailable live runtime run deterministically

- **GIVEN** `memento-casebank-comparison-v1` containing authored `(state, action, reward)` cases with at least one post-write correction, retraction, conflict between an old case and later correction, unaffected fact, unknown fact, and temporal query
- **WHEN** `memory-lab memento-casebank-benchmark --out NEW_DIR` runs
- **THEN** `memento-np-casebank-contract` SHALL retain per-query observations reporting withdrawn-claim resurfacing honestly and marking unsupported temporal queries `Unsupported`
- **AND** `memento-parametric-q-deferred` SHALL report `Unsupported` without training or fabricating Q-function scores
- **AND** `active-records-synthetic` and `latest-assertion-synthetic` SHALL run alongside with fixed reader and context budget
- **AND** `memento-live-python-unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`
- **AND** perturbing evaluator-only expected labels SHALL leave visible-input SHA-256 digests and outputs identical
