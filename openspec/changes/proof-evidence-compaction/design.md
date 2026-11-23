# Design: Deterministic proof-evidence compaction benchmark (#7)

## Architecture

- **`src/proof_evidence.rs` (pure functional core):**
  - `ProofAuthoringEvent`: `SetTheoremChallenge`, `SourceSnapshot { rev, branch, source_hash, bytes }`, `CheckLemma { lemma_id, env_scope, depends_on_helpers, rev, branch, accepted }`, `EditHelper { helper_id, new_rev, branch }`, `ToolDiagnostic { diag_id, rev, branch, line, message, is_error }`, `SubgoalObservation { goal_id, rev, branch, remaining_goals, status }`, `BranchStatus { branch, abandoned, note }`, `UntrustedProseClaim { claim_id, rev, branch, text }`, `CheckerVerdict { rev, branch, independently_accepted, reason }`.
  - Independent fixture oracle: derives at every checkpoint the immutable theorem challenge, current source revision & candidate, active unresolved obligations, strictly valid lemmas (retracting any lemma whose `depends_on_helpers` was modified or whose `env_scope` changed — "compiled once" never remains universally valid!), active vs stale diagnostics (diagnostics from older source revisions are stale), branch-local incompatibility, and authoritative `independently_accepted` verdict.
  - `TypedSelectionProgram` (ModHarness-RL declarative typed selector): frozen declarative predicate over `(source_rev == current_rev, scope_valid, unresolved_obligation, diagnostic_fresh, not_untrusted_prose, max_bytes)` that filters ONLY the authorized context view with explicit `policy_digest_sha256`, chosen event IDs, residual uncertainty, and reader-visible bytes.
  - Mandatory-overflow check: if the theorem challenge + current candidate + unresolved obligations cannot fit in `max_context_bytes`, deterministic compactors MUST return explicit `BudgetOverflow` instead of silently dropping required obligations.
  - Authoritative gate invariant: checks that summary-only or context-view edits CANNOT change authoritative challenge, permissions, accepted lemma inventory, or final verdict; untrusted prose claiming "proof completed" NEVER counts as an accepted theorem.
- **`src/proof_evidence_fixture.rs` (`proof-evidence-compaction-v1`):**
  - Covers stale diagnostics from prior revisions, abandoned proof branches, helper definition edits invalidating dependent lemmas, contradictory success/error messages, unresolved goals, repeated compaction triggers, and an explicit mandatory-overflow stress checkpoint.
- **`src/proof_evidence_adapters.rs`:**
  - `full-history`: lossless within budget, explicit `BudgetOverflow` beyond budget.
  - `tail-truncation`: keeps most recent events within byte budget; loses early theorem/valid-lemma provenance.
  - `generated-summary-pairwise-512b`: UniiChat/OptMem-shaped pairwise 512-byte prose merge tree with zoom reconstruction cost; treated strictly as untrusted context and exhibits obligation omission, stale-diagnostic bleed, and contradictory prose survival.
  - `deterministic-tool-evidence-compactor`: retains immutable challenge, current candidate, unresolved obligations, scope-valid lemmas, fresh diagnostics, and tool links; drops stale diagnostics & invalidated lemmas; enforces mandatory-overflow.
  - `typed-programmable-context`: declarative typed selection program with frozen policy digest and explicit residual uncertainty; preserves role/tool boundaries.
  - `unavailable-closed-loop-model`: explicitly `Unavailable` Stage-2 model arm.
- **Imperative CLI shell:** `proof-evidence-benchmark --out NEW_DIR`.
