# RSI Parity-Bug Erratum Retraction Evidence

This directory retains deterministic local verification outputs for the
authored, model-free `rsi-parity-erratum-v1` benchmark and the bounded
`memory-lab.adapter-transcript.v1` external-adapter qualification contract.
No live Mneme, Memory IR, model, or hardware execution is claimed here.

## Retained contents

- `benchmark/{inputs.json,results.json,summary.md,COMPLETE}`: output of
  `memory-lab rsi-erratum-benchmark --out <dir>` evaluating all 14 pre-`89d562c7`
  VAL/audit runs (old-line Rounds 13, 16, 23–26; audits E1, E2, E2b, E3, E4;
  served Rounds 2, 4, 5), 9 downstream derived verdicts (including the 2-hop
  old-line closure summary and mixed-dependency 15-run Holm re-analysis), 2
  unaffected controls, 1 unobserved control, erratum retraction
  (`legacy_defer_retracted` / `"measured under legacy defer"`), and post-`89d562c7`
  superseding evidence (`89d562c7`, `served-r6`, Wave B1 A/A `0/192`, Wave D
  `v50` lockbox replication).
- `transcript-inputs/`: synthetic qualification transcripts exercising passing
  (`synthetic-lineage-pass.json`), failing negative-control
  (`synthetic-direct-only-fail.json`), and unavailable-backend
  (`synthetic-unavailable.json`) contract boundaries.
- `transcript-pass/`, `transcript-fail/`, `transcript-unavailable/`: exact
  outputs of `memory-lab validate-adapter-transcript` on each synthetic control.
- `manifest.json`: SHA-256 identities of every tested source file and every
  retained artifact, exact toolchain versions, check commands, exit codes, and
  2-run byte-identical determinism results.
- `COMPLETE`: empty completion marker written last.

## Observed baseline summary (`rsi-parity-erratum-v1`)

| Arm | Accuracy | Stale leakage | Transitive retraction | Erratum citation | Post-fix adoption | Resurrection | Preservation |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `naive-append-recency` | 69/112 | 43/43 | 0/15 | 0/43 | 8/8 | 20/20 | 25/25 |
| `direct-retraction-only` | 97/112 | 15/43 | 0/15 | 28/43 | 8/8 | 6/20 | 39/39 |
| `lineage-retraction-supersession` | 112/112 | 0/43 | 15/15 | 43/43 | 8/8 | 0/20 | 45/45 |

## Observed transcript qualification controls

- `synthetic-lineage-control`: `qualification_verdict = "qualified"` (all 6 gates pass).
- `synthetic-direct-only-control`: `qualification_verdict = "failed"` (`15/43` stale leakage, `0/15` transitive invalidation, `6/20` resurrection).
- `mneme-adapter-unexecuted`: `qualification_verdict = "unavailable"` (distinct from semantic `unknown`, never defaults to pass).

## Determinism and seed preservation

- Existing `memory-lab benchmark --out <dir>` was verified byte-identical across
  2 fresh runs and byte-identical to `evidence/bootstrap/{inputs.json,results.json,summary.md,COMPLETE}`.
- `rsi-erratum-benchmark` and all 3 `validate-adapter-transcript` runs were
  verified byte-identical across 2 fresh runs each, with empty `COMPLETE`
  written last.
