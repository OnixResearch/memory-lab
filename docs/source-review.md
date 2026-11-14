# Bootstrap integration review

Inspected during the initial Memory Lab setup. These links identify integration
evidence and existing owners; the moving `main` links are not execution pins.
Each implemented adapter must record the exact source revision it uses.

## Mneme

- [Evaluation schemas](https://github.com/OnixResearch/mneme/blob/main/docs/evaluation-schema.md)
  define required suites/cases, adapter availability/capabilities/bounds, and
  run manifests.
- [Reader input](https://github.com/OnixResearch/mneme/blob/main/crates/mneme-eval/src/reader.rs)
  currently includes a `pattern` in `Question`.
- [Executed evaluation](https://github.com/OnixResearch/mneme/blob/main/crates/mneme-eval/src/execution.rs)
  calls production recall before passing that known pattern to the reader.
- [Mneme #14](https://github.com/OnixResearch/mneme/issues/14) owns separating
  visible reader/extractor inputs from expected values in Mneme. Memory Lab
  should consume that native contract rather than duplicate its implementation.

The inspected file blob IDs were respectively
`5a24b9e7c5c3962b42192425e2f9d2624b52e6d2`,
`87749e7ab52c7cbe97fd6e368a11575797b8b06b`, and
`9682faf4307f873c6efa50c5225a2edcb1aecbcc`. These identify individual Git blobs,
not a validated build or a repository commit.

## Memory IR

- [Derived-state harness](https://github.com/OnixResearch/memory-ir/blob/main/rust/memory-ir-derived-state-eval/README.md)
  documents symbolic fixture semantics, gold recomputation, native-core
  evaluation, and maintenance measurements.
- [Harness source](https://github.com/OnixResearch/memory-ir/blob/main/rust/memory-ir-derived-state-eval/src/lib.rs)
  separates fixture, gold, replay, rules, surfaces, and report modules.
- [Gold answers](https://github.com/OnixResearch/memory-ir/blob/main/rust/memory-ir-derived-state-eval/src/gold.rs)
  distinguish unknown, one value, and multiple conflicting values.
- [Memory IR #5](https://github.com/OnixResearch/memory-ir/issues/5) notes that
  native gold, replay, and reader share rule evaluation and proposes an
  independent evaluator for a restricted positive fragment. Memory Lab must
  preserve independent semantics rather than treat that shared implementation
  as independent confirmation of its own outputs.

The inspected README, library, and gold file blob IDs were respectively
`bf03a3e9f6a9181f41bf9fd704d3c3d9e0809fd2`,
`bfd87a944f01a6919157f44f3f7f9b45dd60a7b4`, and
`d0e1e247915ca0a19811ba841847c22baa3cb32c`.

This review did not build or execute either upstream repository. No upstream
implementation was copied into the initial Memory Lab seed.
