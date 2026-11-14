# Tasks and acceptance evidence

Source implementation and verification are tracked separately. Check an item
only after the referenced work or observation exists; record command and result
for verification. Local Rust verification is retained in
[`evidence/bootstrap`](../../../evidence/bootstrap/README.md). The pinned Nix
checks, package build, and benchmark also passed in
[GitHub Actions run 43560531764](https://github.com/OnixResearch/memory-lab/actions/runs/43560531764)
for source commit `aa2ad0bc4214187c5e0ef88964582f5ef98073ab`.

## Implementation

- [x] Implement the pure scenario, answer, baseline, oracle, and metric core.
- [x] Implement the CLI with fresh output directories and machine/readable reports.
- [x] Add Nix development/build configuration and CI checks.
- [x] Document metric definitions, scope, ownership, and adapter roadmap.

## Verification

- [x] Compile and run the Rust test suite with the declared toolchain (Rust 1.85.1; nine tests).
- [x] Verify correction, retraction, conflict, unknown, and preservation cases.
- [x] Verify the deliberately inaccurate arm is observed as inaccurate.
- [x] Verify the adapter protocol carries observed events and queries without expected answers or future events; this is not process isolation.
- [x] Run the benchmark and parse the resulting JSON; account for all observations.
- [x] Verify an existing output directory is refused without modification.
- [x] Verify invalid CLI arguments fail before output side effects.
- [x] Check formatting and Clippy with warnings denied; record the local Nix limitation.
- [x] Run the pinned Nix flake checks and build on the configured CI runner (run 43560531764).

## Follow-up boundaries

- [x] Link issues for real adapters, the matched comparison, reader separation,
      run provenance/cost, and downstream task evaluation.
- [x] Retain actual local verification evidence and link the observed successful Nix run.
