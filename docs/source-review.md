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
implementation was copied into Memory Lab.

## Observed commit pins for bounded contract harnesses (#1, #2, #3)

- `OnixResearch/mneme`: inspected HEAD commit `b274a31eb0776e5415e9aebb52a237c236a577d6`
  (updated from bootstrap pin `f689b71623809f65f255727e4cf2557fda043a17`),
  consuming `OnixResearch/mneme-core` commit `f3b2653be721c1fe182ff957a9d39dad73e7928c`
  via workspace `Cargo.toml`.
  - Evaluation contract surfaces: `docs/evaluation-schema.md`,
    `crates/mneme-eval/src/execution.rs`, `crates/mneme-eval/src/reader.rs`.
  - Newly inspected upstream capability surfaces recorded as
    `upstream-observed:*` metadata (not live-executed offline):
    - BLAKE3 default content identity (`mneme-core/crates/mneme-core/src/hashing.rs`,
      `mneme/crates/mneme-cli/tests/cli.rs`).
    - `bao-tree` 16 KiB outboard verified range reads (`mneme-core/crates/mneme-store/src/outboard.rs`,
      `mneme-core/crates/mneme-memory/src/beliefs.rs`).
    - DBSP Z-set incremental view maintenance (`mneme-core/crates/mneme-datalog/src/ivm.rs`).
    - Epistemic provenance semiring & bounded Why-Not (`mneme-core/crates/mneme-datalog/src/provenance.rs`).
    - Read-only `workspace verify` scrub (`mneme-core/crates/mneme-store/src/coordinator/verify.rs`,
      `mneme/crates/mneme-cli/tests/verify.rs`).
    - Global-Workspace `#83` bounded read/propose/review port (`mneme/crates/mneme-cli/src/globalworkspace.rs`,
      `mneme/crates/mneme-cli/tests/global_workspace.rs`).
- `OnixResearch/memory-ir`: inspected HEAD commit `5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`
  (`rust/memory-ir-derived-state-eval/README.md`, `src/lib.rs`, `src/gold.rs`,
  and maintenance policies `Unplanned`, `Withhold`, `Rebuild`, `RebuildEveryChange`).

Offline contract harnesses in `src/mneme_memory_ir_adapters.rs` pin these exact
observed revisions while keeping `execution_mode = "bounded_contract_harness"`
explicitly separate from `executed_native_binary` (`unavailable` offline).

## Observed commit pins & references for external-adapter contracts (#11, #13, #14, #16, #17)

- `getzep/graphiti`: inspected commit `869c1b279e01a2767a464581e1cb657ce0e39271`
  (`graphiti_core/edges.py`, `graphiti_core/models/edges/edge_db_queries.py`,
  `graphiti_core/driver/neo4j_driver.py`, `graphiti_core/graph_queries.py`;
  motivating paper `arXiv:2501.13956` unverified).
- `relatedb/relate`: inspected commit `9de05355381878cfe01b64802342a64b942baf7b`
  (version `1.1.1`; `README.md`, `docs/limitations.md`,
  `docs/adr/0578-fulltext-fuzzy-and-boost.md`).
- `Agent-on-the-Fly/Memento`: inspected commit
  `42fbbcac63dd58ed6856c0761357345a58e4f032` (`memory/np_memory.py#L65`;
  motivating paper `arXiv:2508.16153` unverified).
- `facebookresearch/RAM`: unpinned upstream proposal reference
  (`https://facebookresearch.github.io/RAM/blogs/self_improving_memory`,
  `https://github.com/facebookresearch/RAM`, paired with `OnixResearch/rsi-lab#104`;
  no commit SHA fabricated).
- `snap-stanford/memorilla` & `huggingface.co/memorilla/Memorilla-Qwen3-8B`:
  upstream repository and checkpoint references (`arXiv:2610.21375`; no commit
  SHA fabricated).
- `topoteretes/cognee`: inspected commit `1961133d0c68b450fe8e71941a756371e94f7c04`
  (`cognee/infrastructure/databases/graph/postgres_demo/adapter.py`,
  `cognee/infrastructure/databases/vector/pgvector/PGVectorAdapter.py`,
  `cognee/modules/ontology/rdf_xml/RDFLibOntologyResolver.py`,
  `cognee/eval_framework/beam/eval/metrics/beam_rubric.py`).

## Observed reference for Shelley automatic compaction (#21)

- `exe.dev` engineering blog (`https://blog.exe.dev/compaction`, Philip Zeyliger & Maisem Ali, 2026-10-27): describes automatic context-threshold compaction-in-place (~200k tokens in production), trimming bulky tool outputs, squishing segments into rewritten summaries with SQLite archival pointers, and summary-size linter bounds.
- `src/shelley_compaction_adapters.rs` implements a default-off (`ShelleyCompactionConfig::default().enabled == false`) deterministic `bounded_contract_harness` modeling this architecture with retraction-tombstone propagation vs naive summary carry-over, while live LLM compaction-in-place remains explicitly separated as `unavailable_external_runtime`.

## Related work: experimental Anki RWKV retrievability scheduler (#22)

- X post by `PantsuThief` (`https://x.com/PantsuThief/status/2123277729235939752`, 2026-11-19): describes an experimental Anki spaced-repetition scheduler using a small RWKV model to predict item retrievability directly from review history, claiming accuracy gains over traditional spaced-repetition algorithms.
- Proposal-only related work: all benchmark/accuracy figures cited in the upstream post are the author's own unverified claims, remain strictly **non-gating**, and are not Memory Lab targets or reproduced external checkpoints.
- `src/rwkv_retrievability_adapters.rs` implements a default-off (`RwkvRetrievabilityConfig::default().enabled == false`) pure-Rust RWKV-style recurrent state decay/retrievability predictor (`bounded_contract_harness`) calibrated on a disjoint synthetic training split against deterministic recency/LRU, LFU, and FSRS-style power-law baselines, while any external Anki RWKV checkpoint remains explicitly separated as `unavailable_external_runtime`.

## Observed commit pin for MemT-1.0 latent FP32 delta-rule state (#19)

- `MemTensor/MemT-1.0-Pro`: inspected commit `046a1626642f804033cd05330dced47955acdf58` (`modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`; model family includes 36B `MemT-1.0-Nano` with 10M dynamic FP32 associative state). Describes constant-size FP32 Gated DeltaNet-2 associative state with `.safetensors` `save_state` / `create_session(state=...)`, read-only frozen queries (`commit=False`), and turn-boundary writes (`commit=True`).
- Upstream benchmark rankings in `arXiv:2610.26825` are unverified author claims and strictly **non-gating**; `modeling_memt.py` was not copied into Memory Lab.
- `src/memt_latent_state_adapters.rs` implements a default-off (`MemtLatentStateConfig::default().enabled == false`) pure-Rust `bounded_contract_harness` evaluating FP32 Gated DeltaNet-2 state (in-place overwrite without rollback vs explicit `.safetensors` snapshot-rollback replay vs hybrid snapshot+lineage vs `active-records` & `lineage-retraction-supersession`), while live `MemT-1.0-Nano` GPU execution remains explicitly separated as `unavailable_external_runtime`.

## Related work: PageIndex vectorless tree-navigation RAG (#20)

- `VectifyAI/PageIndex` & X post by Swadesh Kumar (`@swadeshkumar_`, `2026-11-21`, post ID `2124061350079217710`, `https://x.com/swadeshkumar_/status/2124061350079217710`): describes a vectorless, chunkless RAG architecture that builds a hierarchical document-section tree index over documents and lets an LLM navigate parent-to-child branches by reasoning.
- Proposal-only related work: its claimed `98.7%` FinanceBench accuracy figure is logged strictly as **`unverified_non_gating`** (the authors' own unverified claim, not a Memory Lab acceptance target or reproduced external benchmark; no upstream code was copied and no upstream commit SHA is fabricated).
- `src/pageindex_tree_adapters.rs` implements a default-off (`PageIndexConfig::default().enabled == false`) pure-Rust deterministic `bounded_contract_harness` under strict `#4` answer-blind retrieval/reader separation and matched total token budgets (explicitly charging tree-navigation routing/summary prompt tokens alongside retrieved leaf tokens against the shared budget), comparing hierarchical tree navigation (with and without retraction-aware node tombstones) against flat Okapi BM25, dense vector chunk retrieval, and entity/section graph traversal on both frozen long-document multi-section retrieval and changing-evidence (correction + retraction) suites, while live external LLM tree-navigation execution remains explicitly separated as `unavailable_external_runtime`.

## Related work: closed-loop LLM ontology construction + SHACL/OWL validation (#23)

- `arXiv:2604.20795` (`https://arxiv.org/abs/2604.20795`): describes coupling LLM ontology construction with an explicit RDF/OWL knowledge-graph memory layer validated by SHACL/OWL constraints in a closed-loop generation-verification-correction cycle.
- Proposal-only related work: any upstream architectural or benchmark claims remain strictly **`unverified_non_gating`** (not a Memory Lab acceptance target or reproduced external benchmark; no upstream code was copied and no upstream commit SHA is fabricated).
- `src/ontology_shacl_adapters.rs` implements a default-off (`OntologyShaclConfig::default().enabled == false`) pure-Rust deterministic `bounded_contract_harness` modeling `owl:disjointWith`, `rdfs:domain`/`rdfs:range`, `sh:maxCount 1`, bounded closed-loop validation-feedback-repair iterations, and retraction/bitemporal re-validation across 7 comparison arms (`ontology_shacl_closed_loop_validated`, `ontology_shacl_no_retraction_propagation`, `ontology_shacl_single_pass_no_repair`, `unconstrained_graph_memory`, `active_records_baseline`, `lineage_retraction_supersession_baseline`, and `external_llm_ontology_builder_unavailable` as `unavailable_external_runtime`).

## Related work beside #12: NeurOWL ontology abduction + BFO SNAP/SPAN (#24)

- `arXiv:2607.15776` (`https://arxiv.org/abs/2607.15776`): NeurOWL neuro-symbolic ontology abduction proposing sound bridge-axiom abduction over incomplete ontologies, paired with Basic Formal Ontology (BFO) SNAP/SPAN separation between enduring continuants (mutable across valid-time intervals) and time-indexed historical occurrents (immutable world events/processes, annotated or retracted only with audit lineage).
- Proposal-only related work beside `#12` (valid time and delayed-evidence knowledge revision): all upstream architectural and benchmark claims remain strictly **`unverified_non_gating`** (not a Memory Lab acceptance target or reproduced external benchmark; no upstream code was copied and no upstream commit SHA is fabricated).
- `src/neurowl_bfo_adapters.rs` implements a default-off (`NeurowlBfoConfig::default().enabled == false`) pure-Rust deterministic `bounded_contract_harness` evaluating BFO continuant/occurrent immutability and premise-tracked bridge-axiom abduction across 6 comparison arms (`neurowl_bfo_premise_tracked`, `neurowl_abduction_untracked_sticky`, `flat_no_bfo_separation`, `strict_deductive_no_abduction`, `active_records_baseline`, and `external_neurowl_llm_abducer_unavailable` as `unavailable_external_runtime`).

All offline contract harnesses keep `execution_mode = "bounded_contract_harness"`
strictly separate from `unavailable_external_runtime` (`unavailable` offline)
and never fabricate live external runtime execution or physical telemetry.
