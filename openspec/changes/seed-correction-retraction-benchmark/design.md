# Design

Use a pure Rust library for events, answers, independent history recomputation,
baseline state, observations, and metric reduction. Keep filesystem access,
argument parsing, serialization, and reporting in the executable shell.

The suite has stable assertion identifiers and checkpoint ordering. Distinct
active values yield a conflict; no active value yields unknown. Corrections
explicitly withdraw old evidence and assert replacement evidence.

The oracle replays the admitted event prefix independently. The candidate
baseline incrementally maintains active records. The negative arm ignores
withdrawals and resolves conflicts by latest arrival, intentionally violating
the fixture semantics. Each arm receives events and question keys, never
expected answers.

Retain exact accuracy and transition metric counts alongside per-query expected
and observed answers. The expected answers are permissible in final reports;
they are not permissible as candidate inputs.

Output is written into a newly created directory, preserving previous runs.
Report identities name the schema and suite. They do not claim cryptographic
source binding or observed host performance.

Keep the initial suite small and explicit. Introduce external fixture parsing,
backend capability negotiation, real adapter isolation, and provenance/cost
collection through focused follow-ups instead of a generic framework.
