# Tasks: Closed-loop ontology construction + SHACL/OWL validation (#23)

1. [x] Author OpenSpec proposal, design, spec, and tasks under `openspec/changes/ontology-shacl-validation-comparison/` and register in `openspec/README.md`.
2. [x] Log `arXiv:2604.20795` in `docs/source-review.md` strictly as `unverified_non_gating` related work.
3. [x] Implement `src/ontology_shacl.rs` (default-off `OntologyShaclConfig`, formal `OntologySchema` with `owl:disjointWith`, `rdfs:domain`/`rdfs:range`, `sh:maxCount 1`, independent correction-retraction and bitemporal replay oracles, visible-input SHA-256 digests, and validation/repair accounting).
4. [x] Implement `src/ontology_shacl_fixture.rs` (correction-retraction and bitemporal suites covering domain/range repair, hallucination rejection, disjointness conflict & retraction clearance, `sh:maxCount 1` clash & supersession, transitive invalidation, non-overlapping lifecycle transition, truncation, withdrawal, and policy erasure).
5. [x] Implement `src/ontology_shacl_adapters.rs` (SHACL/OWL validator, bounded closed-loop repair engine, 7 comparison arms, and 8 executable negative controls).
6. [x] Implement `src/render_ontology_shacl.rs` and wire `ontology-shacl-benchmark --out NEW_DIR` in `src/main.rs` and `src/lib.rs`.
7. [x] Add `tests/ontology_shacl.rs` and CLI determinism/hygiene tests in `tests/cli.rs`; update `README.md`.
8. [x] Verify on `spark-6d1b` (`cargo fmt --check`, `cargo clippy`, `cargo test`, `--doc`, 2-run byte-identical CLI output, `nix flake check`), retain evidence under `evidence/ontology-shacl-validation-comparison/`, and request audit from `@memlab-23-verifier`.
