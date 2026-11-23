# OpenSpec

Changes to experiment semantics or claims begin with a proposal, design,
tasks, and scenario-based requirements under `changes/`.

The initial change is
[`seed-correction-retraction-benchmark`](changes/seed-correction-retraction-benchmark/proposal.md).
The Phase 5 RSI Lab parity-bug erratum benchmark and external-adapter transcript
contract live in
[`rsi-parity-erratum-retraction`](changes/rsi-parity-erratum-retraction/proposal.md).
The bitemporal valid-time and knowledge-revision evaluation suite (issue #12)
lives in
[`bitemporal-valid-time-revision`](changes/bitemporal-valid-time-revision/proposal.md).
The core evaluation extensions for run binding and observed cost accounting
(issue #5), retrieval-versus-reader separation (issue #4), remembered-action
versus persistent-world outcome verification (issue #6), single-action versus
full/periodic compaction regimes (issue #15), and flag-and-curator versus
direct-write updates (issue #18) live in:
- [`run-binding-and-cost-accounting`](changes/run-binding-and-cost-accounting/proposal.md)
- [`retrieval-reader-separation`](changes/retrieval-reader-separation/proposal.md)
- [`action-outcome-verification`](changes/action-outcome-verification/proposal.md)
- [`compaction-regimes-comparison`](changes/compaction-regimes-comparison/proposal.md)
- [`flag-and-curator-comparison`](changes/flag-and-curator-comparison/proposal.md)
Changes remain active until their acceptance checks have retained evidence. Code
existence, planned CI, and issue creation do not complete a verification task.

The implementation backlog includes real Mneme and Memory IR adapters and a
shared comparative suite. Those will use separate changes because they add
different execution and evidence claims.
