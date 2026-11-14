# Correction and retraction experiment

## Question

When evidence changes, which memory strategy refreshes affected answers while
preserving answers whose evidence remains valid, at what observed cost?

## Seed: `correction-retraction-v1`

The model-free seed is a harness qualification exercise. Its eight checkpoints
ask the same three keys (`city`, `color`, and `missing`), giving 24 scored
observations per arm. It includes initial evidence, a correction, retraction,
conflicting active values, unknown answers, and an unaffected fact.

### Semantics

An assertion has a stable identifier, a key, and a value. Retraction names an
assertion identifier. A correction is explicit withdrawal of obsolete evidence
and introduction of replacement evidence; arrival order alone does not make an
earlier assertion false.

At a checkpoint, the answer is determined by the distinct values of active
assertions for that key:

| Active values | Answer |
| --- | --- |
| None | Unknown |
| Exactly one | That value |
| More than one | Conflict containing those values in deterministic order |

Duplicate supporting assertions for one value do not create a conflict. Removing
one supporting assertion does not withdraw another. This seed has no derived
rules, arbitrary natural-language interpretation, access scopes, validity-time
intervals, or model inference.

### Arms

- `latest-assertion`: keeps the most recent asserted value for each key and
  ignores withdrawals. This deliberately insufficient baseline also misses
  simultaneous conflicting values.
- `active-records`: maintains the active assertion set and queries it.

Neither arm calls the oracle. The oracle independently reconstructs active
evidence from the history prefix. Shared answer/event types are transport
vocabulary; expected values remain evaluator-owned.

### Metrics

Retain numerator and denominator, not only a rounded percentage.

| Metric | Numerator | Denominator |
| --- | --- | --- |
| Accuracy | Correct observed answers | All declared queries at all checkpoints |
| Refresh | Current answer correct after expected answer changed | Changed-answer transitions where the arm's previous answer was correct |
| Preservation | Current answer still correct when expected answer is unchanged | Unchanged-answer transitions where the arm's previous answer was correct |
| Stale answer rate | Current answer equals the previous expected answer despite an expected change | All changed-answer transitions |

The first checkpoint has no transition. Empty denominators are reported as
counts with no supported rate; they do not imply perfect performance.

Refresh and preservation are conditional metrics. Accuracy and the stale-answer
denominator keep prior failures visible; an arm cannot hide a low overall
accuracy behind a favorable conditional metric. Because eligibility depends on
each arm's previous correctness, conditional denominators can differ between
arms. Retain the common all-query accuracy population and per-query records
when interpreting those rates.

The initial harness produces exact symbolic counts only. Time, retained bytes,
context bytes, memory usage, tokens, energy, and monetary cost are not measured
and must not be inferred as zero.

## First real cross-system comparison

Before running Mneme and Memory IR together:

1. Freeze a supported common fragment and a machine-readable scenario corpus.
   Specify whether multiple values mean conflict, independent claims, or a
   backend-specific resolution. Refuse incompatible meanings.
2. Pin backend, adapter, oracle, corpus, source/configuration, and schema
   identities. Record actual state revisions and fresh-state preparation.
3. Declare resource bounds, warm/cold preparation, maximum retained input,
   context budget, and maintenance policy. Equal limits do not imply equal
   observed resource consumption; retain both.
4. Keep observations, query text, and permitted history identical within a
   comparison. Preserve all expected answers and future events on the scoring
   side. A private-label perturbation must leave adapter-visible inputs intact.
5. Run simple baselines alongside both real adapters. Record unsupported,
   unavailable, timed-out, erroneous, and incomplete outcomes separately.
6. Retain per-checkpoint outputs and measured costs, including ingestion,
   maintenance, retrieval, translation, reader calls, and unsuccessful work.
7. Report the complete comparison population. A missing arm or unsupported
   case cannot disappear from the denominator or become an unknown answer.

## Retrieval and reading experiments

When a reader is added, separately control authored ingestion, extraction,
retrieval, and answering. A known-pattern contract reader is a distinct
condition. A reader-quality condition gets a question and eligible context,
without an expected answer/pattern outside that evidence.

Hold the reader, instructions, inference configuration, tool access, and context
budget fixed while comparing retrieval. An oracle-evidence diagnostic may
supply eligible evidence, but still cannot supply the answer label. Check
citations against actual retained source bytes. Model-backed conditions should
reuse Inference Lab interfaces where available.

## Development and final evaluation

The seed fixtures are public-to-the-developer authored examples. They are not
held out and are too small to support general effectiveness claims.

A tuned comparison must freeze disjoint development, selection, and final
families, including source/history lineage checks. Predeclare budgets, stopping
rules, effect thresholds, pairing, estimator, and uncertainty method. Preserve
negative and inconclusive results. Rerunning identical deterministic cases
checks reproducibility; it does not increase the number of independent cases.

Changing the corpus, answer semantics, scoring, or budget creates a new named
condition. It cannot retroactively change a completed experiment's conclusion.
