# Memory Lab

Reproducible comparisons of persistent memory under changing evidence.

Memory Lab studies which memory representations, retrieval methods, and
maintenance strategies help agents answer correctly and complete tasks as
facts change. It owns comparative experiments, adapters, protocols, and retained
results. Mneme and Memory IR retain their product semantics and native tests;
RSI Lab owns learning experiments, and Inference Lab owns model execution.

## Initial scope

The initial Rust seed runs a small, deterministic, model-free benchmark. Its
`correction-retraction-v1` suite has eight checkpoints and three queries per
checkpoint: a changing city, an unaffected color, and a missing fact.

| Component | Initial status |
| --- | --- |
| Independent event-replay oracle | Implemented for the seed's assertion/retraction semantics |
| `latest-assertion` synthetic baseline | Deliberate negative control; ignores retractions and conflicts |
| `active-records` synthetic baseline | Stateful baseline that retains active assertions |
| RSI parity-bug erratum suite (`rsi-parity-erratum-v1`) | Implemented: 14 pre-`89d562c7` runs, 9 derived verdicts, transitive retraction, post-fix supersession, and 3 synthetic baselines |
| Bitemporal valid-time and revision suite (`bitemporal-valid-time-revision-v1`) | Implemented: half-open valid-time intervals, UTC timezone normalization, delayed/backdated corrections, retroactive truncation, policy erasure, 4 synthetic baselines, and a distinct fresh prefix-replay control |
| Run-binding and observed cost-accounting verifier (`run-binding-cost-accounting-v1`, `memory-lab.run-manifest.v1`, #5) | Implemented: pure FIPS 180-4 SHA-256 input/config/source/artifact verification, offline metric recomputation, dirty/unpinned disclosure, stage-separated cost accounting, zero-vs-unavailable telemetry distinction, and cold/warm + boundary comparison gates |
| Retrieval vs reader separation suite (`retrieval-reader-separation-v1`, #4) | Implemented: answer-blind retriever/reader boundaries, visible-input SHA-256 digests, oracle-evidence diagnostic under identical `ReaderInput` contract, citation validity enforcement, exposure-bias vs diversity-MMR controls, and decoupled retrieval/reader/attribution metrics |
| Remembered actions vs persistent-world outcomes (`action-outcome-v1`, #6) | Implemented: independent world-state verifier distinguishing intended, attempted, and completed effects, fresh episode isolation, zero-mutation resume-context export, and 5 isolated arms |
| Compaction regimes comparison (`compaction-regimes-v1`, #15) | Implemented: matched-budget comparison of full-history, single-action semantic reset, lossy reset negative control, periodic threshold compaction, and unavailable model compactor with decoupled retrieval/reader metrics |
| Opt-in flag-and-curator vs direct working-agent writes (`flag-curator-vs-direct-write-v1`, #18) | Implemented: opt-in suite comparing direct-write overwrite, direct-write append, flag-and-curator cadence reconciliation, and unavailable model curator across corrections, retractions, unaffected/missing facts, and multi-writer disagreements |
| Pinned Mneme & Memory IR adapter boundaries and matched comparison (`mneme-memory-ir-comparison-v1`, #1, #2, #3) | Implemented (bounded contract harnesses pinned to `OnixResearch/mneme@b274a31eb0776e5415e9aebb52a237c236a577d6` / `OnixResearch/mneme-core@f3b2653be721c1fe182ff957a9d39dad73e7928c` and `OnixResearch/memory-ir@5c1ee96c47aa574a4375af07ce91d59aa7d8b70c`, recording `upstream-observed:*` Mneme capability metadata for BLAKE3 default, `bao-tree`, DBSP IVM, epistemic provenance semiring, `workspace verify`, and Global-Workspace `#83`, distinct Memory IR maintenance policies, Mneme #20 decision-impact slice, and explicitly unavailable live native binary arm) |
| Deterministic proof-evidence compaction (`proof-evidence-compaction-v1`, #7) | Implemented: full-history, tail truncation, pairwise 512-byte generated-summary prose (UniiChat/OptMem profile), deterministic structured tool-evidence compactor, declarative typed programmable-context selector (ModHarness-RL profile), and unavailable Stage-2 model arm |
| Phoenix semantic-ID retrieval comparison (`semantic-id-retrieval-v1`, #8) | Implemented: development-frozen residual K-means semantic-ID discovery + exact reranking vs lexical and exact vector controls, collision non-aliasing, eligibility rechecks, codebook invalidation, and full index storage accounting |
| Corpus-only preparation comparison (`corpus-prep-v1`, #9) | Implemented: strict two-phase corpus-only study preparation (zero downstream question visibility, SHA-256 frozen artifacts), preregistered inference-budget expertise curves, failed-prep cost accounting, amortized break-even analysis, and separate executable vs rubric-judge verification |
| DYLAN label-filtered ANN comparison (`label-filtered-ann-v1`, #10) | Implemented: Mneme 512-chunk `NO-GO` feasibility gate, separate synthetic scaling test comparing exact f64 cosine, exact f32 normalized squared-L2, filtered HNSW, DYLAN frequency-ordered label-filtered ANN harness, churn/tombstones, serial-access contention, non-exhaustive ANN absence tagging, and unavailable upstream C++ binary arm |
| Pinned Graphiti temporal-graph adapter & Relate backend swap (`graphiti-adapter-comparison-v1`, #11) | Implemented: bounded contract harnesses pinned to `getzep/graphiti@869c1b279e01a2767a464581e1cb657ce0e39271` and `relatedb/relate@9de05355381878cfe01b64802342a64b942baf7b` (v1.1.1), 8-dimension capability matrix, unpatched Relate per-statement compatibility screening, Neo4j-vs-Relate observation diff, conflict-invalidation mismatch preservation, non-authorization `group_id` guard, stage costs, and unavailable live Neo4j/Relate runtime arms |
| Pinned Memento case-bank adapter (`memento-casebank-comparison-v1`, #13) | Implemented: opt-in default-off bounded contract harness pinned to `Agent-on-the-Fly/Memento@42fbbcac63dd58ed6856c0761357345a58e4f032` (`memory/np_memory.py#L65`), non-parametric similarity retrieval exposing withdrawn-claim resurfacing after post-write corrections, explicitly deferred parametric Q-function arm, synthetic controls, and unavailable live Python runtime arm |
| Meta RAM Self-Improving Memory attribution (`meta-ram-comparison-v1`, #14) | Implemented: disjoint development/selection/final splits with factorized 2x2 harness-vs-distilled attribution decomposition (`harness_only`, `distilled_only`, `combined`, `interaction`), discover/demonstrate/distill phase cost accounting, `OnixResearch/rsi-lab#104` training boundary, and unavailable live distilled-weights arm |
| Pinned Memorilla learned-memory-token adapter (`memorilla-adapter-comparison-v1`, #16) | Implemented: bounded contract harnesses referencing `snap-stanford/memorilla` and `memorilla/Memorilla-Qwen3-8B` (`arXiv:2610.21375`), strict `#9` two-phase question-blind corpus-only prep SHA-256 digests, static-token vs re-encode-on-change staleness/cost/break-even comparison, capability honesty, and unavailable live GPU runtime arm |
| Pinned Cognee Postgres/pgvector adapter (`cognee-adapter-comparison-v1`, #17) | Implemented: bounded contract harnesses pinned to `topoteretes/cognee@1961133d0c68b450fe8e71941a756371e94f7c04` (`postgres_demo/adapter.py`, `PGVectorAdapter.py`, `RDFLibOntologyResolver.py`), no-ontology vs user-supplied RDF ontology conditions, explicit `required_non_postgres_graph_store`/`required_hosted_model` flags, lab-oracle authority excluding upstream BEAM/LoCoMo rubrics, retry/failure stage accounting, and unavailable live runtime arm |
| Fast-weight Titans/TTT sidecars vs Mneme retractable memory (`fast-weight-sidecar-vs-mneme-v1`, #25) | Implemented (default-off bounded contract harness, `synthetic_contract_fixture: true`, `phenomenal_consciousness_claim: false`): miniature pure-Rust Titans/TTT residual fast-weight sidecar (`Gate = 0.0` init, momentum surprise gradients, adaptive forgetting, `||ΔW||_F`, `<= 1e-12` independent scalar reference parity) vs Mneme retractable store vs CLS hybrid across Stage 1 plumbing, Stage 2 `k ∈ {0, 20, 100, 300}` stability–plasticity curve, Stage 3 selective retraction/collateral damage, 8 executable negative controls, and explicit `unavailable_hardware_runtime` separation |
| Shelley-style automatic compaction (`shelley-auto-compaction-v1`, #21) | Implemented (default-off bounded contract harness grounded in `blog.exe.dev/compaction`, `ShelleyCompactionConfig::default().enabled == false`): automatic context-threshold nudge & compaction-in-place (tool-output trimming, squished summaries with archival pointers, linter bounds + retry rounds, pinned invariants, and retraction-tombstone propagation) vs naive summary carry-over (stale-summary poisoning / zombie facts), `#15` single-action/periodic controls, full-history quadratic-cost control, 6 executable negative controls, and explicit `unavailable_external_runtime` separation |
| RWKV-style retrievability & decay predictor (`rwkv-retrievability-decay-v1`, #22) | Implemented (default-off bounded contract harness, `RwkvRetrievabilityConfig::default().enabled == false`): pure-Rust 4-channel RWKV WKV recurrent state predictor calibrated on a disjoint synthetic split vs deterministic `fsrs_power_law`, `recency_lru`, `frequency_lfu`, untrained/no-retraction-guard negative controls (`rwkv_retrievability_untrained`, `rwkv_retrievability_no_retraction_guard`), matched retention-capacity budgets (`max_retained_items` / `max_retained_bytes`), Brier/log-loss/ECE calibration, per-item state & eviction-op accounting, 6 executable negative controls, and explicit `unavailable_external_runtime` separation (`PantsuThief` X post `2026-11-19` non-gating related work) |
| Pinned MemT-1.0 latent FP32 delta-rule state comparison (`memt-latent-state-comparison-v1`, #19) | Implemented (default-off bounded contract harness, `MemtLatentStateConfig::default().enabled == false`, pinned `MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58`, `modeling_memt.py:67-198`, `arXiv:2610.26825`, `OpenMDW-1.1`): pure-Rust `[4, 32, 32]` FP32 Gated DeltaNet-2 associative state with `.safetensors` `save_state` / `create_session(state=...)` and `commit=False` / `commit=True` semantics comparing `memt_latent_inplace_no_rollback`, `memt_latent_snapshot_rollback_replay`, `hybrid_memt_snapshot_plus_lineage`, `active_records`, `lineage_retraction_supersession`, and `memt_1_0_nano_gpu_unavailable` (`unavailable_external_runtime`) across correction-retraction (with transitive derived-verdict invalidation) and bitemporal (`as_of_valid_time` vs `as_of_tx_time`, policy erasure) suites, explicit snapshot-storage & replay token/op cost accounting, `Unsupported` provenance enforcement, gold-label blindness, and 7 executable negative controls |
| Pinned PageIndex hierarchical tree-navigation comparison (`pageindex-tree-navigation-v1`, #20) | Implemented (default-off bounded contract harness, `PageIndexConfig::default().enabled == false`, `VectifyAI/PageIndex` X post `2026-11-21` `2124061350079217710`, claimed `98.7%` FinanceBench strictly `unverified_non_gating`): strict `#4` answer-blind retrieval/reader separation and matched total token budgets (`navigation_tokens_charged + retrieval_tokens_delivered <= total_token_budget`) comparing `pageindex_tree_navigation` (retraction-aware node tombstones & explicit nav-token accounting), `pageindex_tree_no_retraction_guard`, `lexical_bm25_baseline`, `lexical_bm25_active_filtered`, `dense_vector_chunk_baseline`, `graph_traversal_baseline`, and `pageindex_external_llm_navigator_unavailable` (`unavailable_external_runtime`) across frozen long-document multi-section retrieval and multi-checkpoint changing-evidence suites, multi-seed checks, and 7 executable negative controls |
| Closed-loop ontology construction + SHACL/OWL validation (`ontology-shacl-validation-comparison-v1`, #23) | Implemented (default-off bounded contract harness, `OntologyShaclConfig::default().enabled == false`, `arXiv:2604.20795` strictly `unverified_non_gating`): pure-Rust RDF/OWL + SHACL constraint engine (`owl:disjointWith`, `rdfs:domain`/`rdfs:range`, `sh:maxCount 1`), bounded closed-loop validation-feedback-repair iterations, and retraction/bitemporal re-validation comparing `ontology_shacl_closed_loop_validated`, `ontology_shacl_no_retraction_propagation`, `ontology_shacl_single_pass_no_repair`, `unconstrained_graph_memory`, `active_records_baseline`, `lineage_retraction_supersession_baseline`, and `external_llm_ontology_builder_unavailable` (`unavailable_external_runtime`) across correction-retraction and bitemporal suites with 8 executable negative controls |
| NeurOWL ontology abduction + BFO SNAP/SPAN separation (`neurowl-bfo-abduction-comparison-v1`, #24) | Implemented (default-off bounded contract harness, `NeurowlBfoConfig::default().enabled == false`, `arXiv:2607.15776` & BFO SNAP/SPAN strictly `unverified_non_gating` beside `#12`): pure-Rust BFO continuant/occurrent immutability separation + sound bridge-axiom abduction with transitive premise-retraction cascade comparing `neurowl_bfo_premise_tracked`, `neurowl_abduction_untracked_sticky`, `flat_no_bfo_separation`, `strict_deductive_no_abduction`, `active_records_baseline`, and `external_neurowl_llm_abducer_unavailable` (`unavailable_external_runtime`) across correction-abduction and `#12` delayed-evidence bitemporal suites with 8 executable negative controls |
| Precedence-aware natural-syntax sleep-replay serialization & `rsi-lab` Vault `00..40` CLS fixtures (`sleep-replay-syntax-and-rsi-vault-00-40-cls-v1`) | Implemented (strictly default-off `--enable-experiment`, `SleepReplaySyntaxConfig::default().enabled == false`, `physical_telemetry_status = "unavailable"`): compares `precedence_aware_natural_replay` (`6/6` cases, `18/18` VM vectors preserved, `-75.86%` parens, `-25.00%` lexical tokens, `-10.02%` bytes) vs Wave E2 `fully_parenthesized_ast_replay` and `naive_paren_stripper_negative_control` (`2/6`, `8/18`), plus real `rsi-lab` Vault `00..40` supersession & transitive-retraction CLS fixtures (Z6->Z7, X5/X6, Y6->Y6-v3, E1 formal Egglog blind advance, 4 unaffected controls) achieving `68/68` accuracy, `12/12` transitive retractions, `0` stale leakage, `0` resurrections, and `0` collateral bleed for `lineage-retraction-supersession` |
| Bounded adapter transcript contract (`memory-lab.adapter-transcript.v1`) | Implemented: strict bounded JSON validation and qualification gates against the independent erratum oracle |
| Per-query results and exact metric counts | Written to a new output directory |
| Live external native binary, database, Python, and model-weight execution | Explicitly separated as `executed_native_binary` / `unavailable_external_runtime` (`unavailable` offline); bounded contract harnesses do not claim live external runtime execution |
| Physical timing, memory, storage, or energy measurements | Not produced by offline deterministic harnesses (explicitly marked `unavailable`) |

The seed checks experimental plumbing and detects a known incorrect baseline.
It does not establish which real memory system is best, extraction quality,
agent task improvement, or performance on unseen histories.

## Run

Use the pinned Nix environment:

```sh
nix develop
cargo test --locked
mkdir -p runs
cargo run --locked -- benchmark --out runs/first-baseline
cargo run --locked -- rsi-erratum-benchmark --out runs/rsi-erratum-baseline
cargo run --locked -- bitemporal-benchmark --out runs/bitemporal-baseline
cargo run --locked -- validate-adapter-transcript --input TRANSCRIPT.json --out runs/adapter-qualification
cargo run --locked -- run-binding-benchmark --out runs/run-binding-baseline
cargo run --locked -- verify-run-binding --run-dir RUN_DIR --out runs/run-binding-verify
cargo run --locked -- retrieval-reader-benchmark --out runs/retrieval-reader-baseline
cargo run --locked -- action-outcome-benchmark --out runs/action-outcome-baseline
cargo run --locked -- compaction-benchmark --out runs/compaction-baseline
cargo run --locked -- shelley-compaction-benchmark --out runs/shelley-compaction-baseline
cargo run --locked -- curator-benchmark --out runs/curator-baseline
cargo run --locked -- mneme-memory-ir-benchmark --out runs/mneme-memory-ir-baseline
cargo run --locked -- proof-evidence-benchmark --out runs/proof-evidence-baseline
cargo run --locked -- semantic-id-benchmark --out runs/semantic-id-baseline
cargo run --locked -- corpus-prep-benchmark --out runs/corpus-prep-baseline
cargo run --locked -- label-filtered-ann-benchmark --out runs/label-filtered-ann-baseline
cargo run --locked -- graphiti-adapter-benchmark --out runs/graphiti-adapter-baseline
cargo run --locked -- memento-casebank-benchmark --out runs/memento-casebank-baseline
cargo run --locked -- meta-ram-benchmark --out runs/meta-ram-baseline
cargo run --locked -- memorilla-adapter-benchmark --out runs/memorilla-adapter-baseline
cargo run --locked -- cognee-adapter-benchmark --out runs/cognee-adapter-baseline
cargo run --locked -- benchmark-fast-weight-sidecars --out runs/fast-weight-sidecars-baseline
cargo run --locked -- rwkv-retrievability-benchmark --out runs/rwkv-retrievability-baseline
cargo run --locked -- memt-latent-state-benchmark --out runs/memt-latent-state-baseline
cargo run --locked -- pageindex-tree-benchmark --out runs/pageindex-tree-baseline
cargo run --locked -- ontology-shacl-benchmark --out runs/ontology-shacl-baseline
cargo run --locked -- neurowl-bfo-abduction-benchmark --out runs/neurowl-bfo-baseline
cargo run --locked -- sleep-replay-syntax-benchmark --enable-experiment --out runs/sleep-replay-syntax
```

The output directory must not exist. A successful command creates
`inputs.json`, `results.json`, and `summary.md`, then writes `COMPLETE` last.
Use a different directory for each run. A directory without `COMPLETE` is an
incomplete run and must not be treated as a finished comparison.

The Rust package has no external crate dependencies. With a compatible Rust
toolchain, the Cargo commands also work without Nix.

```sh
cargo run --locked -- --help
```

An intentionally inaccurate baseline is retained as an observed result. Its
accuracy is not the CLI's success condition: a successful run means the declared
experiment completed and its output was written. Harness tests check the
negative control and evaluator behavior.

## Research questions

1. **Correction and retraction:** does memory refresh affected answers while
   preserving unrelated knowledge?
2. **Retrieval and reading:** was evidence absent, not retrieved, or misread?
3. **Consolidation:** what quality is lost or retained when episodes become
   summaries, structured claims, or procedures?
4. **Memory and reality:** does an agent verify an effect in the actual world
   when its remembered account is wrong?

Start with the [experiment protocol](docs/experiment-protocol.md). The
[architecture](docs/architecture.md) defines ownership and adapter boundaries;
the [roadmap](docs/roadmap.md) states what remains to implement.

## Evidence and reproducibility

The [bootstrap evidence](evidence/bootstrap/README.md) retains the first local
run, all nine passing tests, formatting/Clippy checks, and SHA-256 identities of
the exact tested source. The
[RSI parity-bug erratum evidence](evidence/rsi-parity-erratum-retraction/README.md)
retains deterministic local outputs for `rsi-erratum-benchmark`, synthetic
`memory-lab.adapter-transcript.v1` qualification controls, 2-run byte-identical
determinism checks, and SHA-256 source/artifact manifests. The
[bitemporal valid-time and revision evidence](evidence/bitemporal-valid-time-revision/README.md)
retains deterministic local outputs for `bitemporal-benchmark`, 2-run
byte-identical checks, prior-suite preservation verification, and SHA-256
source/artifact manifests. Additional retained deterministic evidence covers
[run binding and cost accounting (#5)](evidence/run-binding-and-cost-accounting/README.md),
[retrieval vs reader separation (#4)](evidence/retrieval-reader-separation/README.md),
[action-outcome verification (#6)](evidence/action-outcome-verification/README.md),
[compaction regimes comparison (#15)](evidence/compaction-regimes-comparison/README.md),
[flag-and-curator comparison (#18)](evidence/flag-and-curator-comparison/README.md),
[pinned Mneme & Memory IR comparison (#1, #2, #3)](evidence/mneme-memory-ir-comparison/README.md),
[proof-evidence compaction (#7)](evidence/proof-evidence-compaction/README.md),
[Phoenix semantic-ID retrieval (#8)](evidence/semantic-id-retrieval/README.md),
[corpus-only preparation (#9)](evidence/corpus-only-preparation/README.md),
[DYLAN label-filtered ANN comparison (#10)](evidence/label-filtered-ann-comparison/README.md),
[pinned Graphiti & Relate comparison (#11)](evidence/graphiti-adapter-comparison/README.md),
[pinned Memento case-bank comparison (#13)](evidence/memento-casebank-comparison/README.md),
[Meta RAM Self-Improving Memory attribution (#14)](evidence/meta-ram-comparison/README.md),
[pinned Memorilla learned-memory-token comparison (#16)](evidence/memorilla-adapter-comparison/README.md),
[pinned Cognee Postgres/pgvector comparison (#17)](evidence/cognee-adapter-comparison/README.md),
[fast-weight Titans/TTT sidecars vs Mneme retractable memory (#25)](evidence/fast-weight-vs-retractable/README.md),
[Shelley-style automatic compaction (#21)](evidence/shelley-auto-compaction-comparison/README.md),
[RWKV-style retrievability & decay comparison (#22)](evidence/rwkv-retrievability-decay-comparison/README.md),
[pinned MemT-1.0 latent FP32 delta-rule state comparison (#19)](evidence/memt-latent-state-comparison/README.md),
[pinned PageIndex hierarchical tree-navigation comparison (#20)](evidence/pageindex-tree-navigation-comparison/README.md),
[closed-loop ontology + SHACL/OWL validation comparison (#23)](evidence/ontology-shacl-validation-comparison/README.md),
and [NeurOWL ontology abduction + BFO SNAP/SPAN comparison (#24)](evidence/neurowl-bfo-abduction-comparison/README.md).
These offline runs retain deterministic synthetic controls and bounded contract
harnesses; live external native binaries, database servers, Python adapters,
and model checkpoints remain explicitly separated as `executed_native_binary` or
`unavailable_external_runtime` (`unavailable` in offline seed runs).

The seed's report identifies its schema, suite, baseline, and every observation.
Its metric counts are deterministic. The suite is authored development material,
not a held-out benchmark. Stable names are version labels, not cryptographic
attestations. Exact source/configuration manifests, real-adapter revisions,
observed resource costs, and statistical comparison protocols are follow-up work.

The [source review](docs/source-review.md) records the upstream integration
surfaces inspected during bootstrap. No upstream source was imported into this
seed, and upstream native test results are not reused as lab measurements.

## Development

- Keep event application and scoring deterministic; perform effects in the CLI
  or external adapter shell.
- Keep expected answers, future events, and scoring annotations outside adapter
  inputs.
- Report unsupported or unavailable behavior explicitly. Do not implement a
  missing memory operation inside an adapter and attribute it to the backend.
- Preserve all attempts and distinguish unknown answers from unavailable runs.
- Use [OpenSpec](openspec/README.md) for changes to experimental claims,
  semantics, comparison conditions, or adapter contracts.

Read [AGENTS.md](AGENTS.md) before changing the experiment.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
