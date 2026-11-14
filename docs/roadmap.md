# Roadmap

## Seed

The initial source provides the deterministic correction/retraction suite,
independent replay oracle, two synthetic baseline arms, a fresh-directory CLI,
and exact per-query metrics. Verification evidence should be recorded separately
from this feature inventory. There are no real memory backend measurements yet.

## First comparative milestone

1. Add a pinned Mneme adapter using production workspace and recall surfaces.
2. Add a pinned Memory IR adapter using its actual core/shell interfaces.
3. Freeze a shared supported semantic fragment, run both with simple baselines,
   and retain a complete matched comparison.
4. Add content-bound run provenance and actual cost observations before making
   portability or efficiency claims.

These changes may develop independently, but a cross-system conclusion needs
both actual adapters and compatible conditions. A backend's native test report
cannot stand in for a lab execution.

| Issue | Deliverable | Dependencies |
| --- | --- | --- |
| [#1](https://github.com/OnixResearch/memory-lab/issues/1) | Pinned Mneme adapter | Producer-owned interfaces and a declared semantic fragment |
| [#2](https://github.com/OnixResearch/memory-lab/issues/2) | Pinned Memory IR adapter | Producer-owned interfaces and an independent lab oracle |
| [#3](https://github.com/OnixResearch/memory-lab/issues/3) | First matched real-backend comparison | #1, #2, and the provenance needed from #5 |
| [#4](https://github.com/OnixResearch/memory-lab/issues/4) | Retrieval/reader isolation | Actual retrieval surfaces; Mneme #14 remains native owner |
| [#5](https://github.com/OnixResearch/memory-lab/issues/5) | Exact run manifests and observed costs | Can proceed alongside the adapters |
| [#6](https://github.com/OnixResearch/memory-lab/issues/6) | Memory versus persistent-world outcomes | #3 plus a supported RSI Lab task environment |

## Subsequent experiments

- Separate retrieval failures from reading failures with answer-blind readers.
- Add independently specified derived-state correction workloads.
- Compare raw episodes, summaries, typed claims, and procedures under explicit
  budgets and correction patterns.
- Evaluate remembered actions against actual persistent-world outcomes using
  existing RSI Lab environments.
- Add recurrent or learned memory as separate conditions, with training and
  checkpoint qualification remaining in RSI Lab.

Avoid a general agent runtime, storage engine, model server, dataset platform,
or scheduler. Add reusable machinery only when concrete experiments need it.
