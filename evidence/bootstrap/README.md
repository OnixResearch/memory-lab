# Bootstrap evidence

This directory retains a local run of the authored, model-free
`correction-retraction-v1` development fixture. No Mneme, Memory IR, model, or
hardware backend was executed.

- `manifest.json` identifies the exact tested Rust source, toolchain, check
  commands, exit codes, and input/result hashes.
- `check-1.log` through `check-4.log` retain formatting, Clippy, all-target tests,
  and doctest output. All checks exited successfully; nine tests passed.
- `inputs.json` contains the complete fixture; `results.json` retains every
  per-query result for both arms.
- `summary.md` defines the metric populations and reports the observed counts.
- `COMPLETE` records completed report writing. It is not a durability,
  authenticity, independent-validation, or production-admission certificate.

The deliberately weak `latest-assertion` control answered 22 of 24 queries
correctly; `active-records` answered 24 of 24. These results show the seed detects
its known conflict/retraction mistakes. They do not rank real memory systems or
establish task-performance improvements.

The preparation environment did not contain Nix. The pinned flake and CI are
configured, but no local Nix evaluation or derivation build is claimed.
[GitHub Actions run 43560531764](https://github.com/OnixResearch/memory-lab/actions/runs/43560531764)
subsequently passed the pinned flake checks, package build, benchmark execution,
and evidence upload for commit `aa2ad0bc4214187c5e0ef88964582f5ef98073ab`.
The source manifest uses file hashes because the local checks preceded the publishing
commit; a missing source revision is explicit. General retained-run validation
and observed cost accounting remain [issue #5](https://github.com/OnixResearch/memory-lab/issues/5).
