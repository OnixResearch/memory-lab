# Pinned Memorilla learned-memory-token adapter requirements (#16)

## ADDED Requirements

### Requirement: Learned-memory-token contract under changing evidence with StudyBench-style corpus-preparation accounting

The harness SHALL reference `snap-stanford/memorilla` and `memorilla/Memorilla-Qwen3-8B` (`arXiv:2610.21375`) honestly without fabricating a git commit or live GPU execution, enforce a two-phase corpus-only preparation boundary (`#9`) whose SHA-256 digest is blind to downstream questions, compare static vs re-encode-on-change learned-token arms against explicit-memory controls with full re-encoding and break-even cost accounting, and separate `unavailable_external_runtime` from semantic `Unknown`.

#### Scenario: Static vs re-encode learned tokens, controls, and unavailable Qwen3-8B runtime run deterministically

- **GIVEN** `memorilla-adapter-comparison-v1` covering initial corpus encoding, corrections, retractions, duplicate independent support, simultaneous conflict, unaffected fact, unknown fact, and temporal query
- **WHEN** `memory-lab memorilla-adapter-benchmark --out NEW_DIR` runs
- **THEN** `memorilla-static-tokens-contract` SHALL expose stale answers on post-encoding mutations while incurring zero re-encode cost
- **AND** `memorilla-reencode-on-change-contract` SHALL refresh mutated answers while reporting full `reencode_prep_ops`, `failed_prep_ops`, `reencode_passes`, and break-even horizon
- **AND** perturbing downstream questions or expected labels SHALL leave `corpus_prep_digest_sha256` identical
- **AND** `memorilla-qwen3-8b-live-unavailable` SHALL report `Unavailable` distinctly from semantic `Unknown`
