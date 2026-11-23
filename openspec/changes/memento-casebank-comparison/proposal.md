# Pinned Memento case-bank adapter comparison (#13)

## Why

Memory Lab evaluates persistent memory under changing evidence across structured and graph systems (`#1`, `#2`, `#3`, `#11`), but none of those cover a case-bank architecture where past `(state, action, reward)` trajectories are stored as episodes and retrieved by similarity. Issue #13 adds a default-off pinned Memento case-bank adapter condition starting with the non-parametric path (`memory/np_memory.py#L65`) before any parametric Q-function retriever.

Upstream inspected pin:
- `Agent-on-the-Fly/Memento@42fbbcac63dd58ed6856c0761357345a58e4f032` (`memory/np_memory.py#L65`).
- Motivating paper (authors' unverified claim only, never imported as lab thresholds): Zhou, Chen, Guo et al., `https://arxiv.org/abs/2508.16153`.

## Honest Execution Boundary

Offline runs execute a pinned **bounded contract harness** (`execution_mode = "bounded_contract_harness"`) for the non-parametric case-bank retriever alongside synthetic controls and an explicitly `Unavailable` live Python runtime arm (`execution_mode = "unavailable_external_runtime"`). The parametric Q-function path is explicitly marked `Unsupported` / deferred until the non-parametric adapter qualifies.

## What changes

- Add pure deterministic domain, default-off condition flag, capability matrix, withdrawn-claim resurfacing measurement, independent replay oracle, answer-blind visible-input SHA-256 digest, and stage cost accounting in `src/memento_casebank.rs`.
- Add authored case-bank fixture (`memento-casebank-comparison-v1`) on a common fragment shared with `#3`, including corrections after a case has already been written, retractions, duplicate support, conflict between old case and later correction, unaffected fact, unknown fact, and temporal query in `src/memento_casebank_fixture.rs`.
- Add pinned `memento-np-casebank-contract`, `memento-parametric-q-deferred`, synthetic controls (`active-records-synthetic`, `latest-assertion-synthetic`), and `memento-live-python-unavailable` in `src/memento_casebank_adapters.rs`.
- Wire `memory-lab memento-casebank-benchmark --out NEW_DIR` and retain verified deterministic evidence under `evidence/memento-casebank-comparison/`.
