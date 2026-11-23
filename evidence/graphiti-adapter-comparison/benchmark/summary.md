# Pinned Graphiti Temporal-Graph & Relate Swap Report (#11)

Suite: `graphiti-adapter-comparison-v1`; 4 checkpoints, 11 queries.

Live external runtime executed: `false`.
Physical telemetry: `unavailable`.
Ranks memory systems from backend swap: `false`.
Disclosure: Motivated by Zep (https://arxiv.org/abs/2501.13956); authors' Jan 2025 scores are unverified upstream claims and not reproduced by this offline bounded contract harness.

## Arms

| Arm | Condition | Mode | Grounded | Reader | Coverage | Citations | Unsupported | Unavailable | Mismatches | Model Calls |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| graphiti-neo4j-authored-contract | Graphiti-on-Neo4j (authored structured ingestion) | bounded_contract_harness | 8/11 | 8/11 | 8/11 | 9/11 | 1 | 0 | 2 | 7 |
| graphiti-neo4j-raw-extract-contract | Graphiti-on-Neo4j (raw-source extraction) | bounded_contract_harness | 9/11 | 9/11 | 9/11 | 10/11 | 1 | 0 | 0 | 12 |
| graphiti-relate-authored-contract | Graphiti-on-Relate (authored structured ingestion) | bounded_contract_harness | 8/11 | 8/11 | 8/11 | 9/11 | 1 | 0 | 2 | 7 |
| mneme-reference-control | Mneme pinned reference control | bounded_contract_harness | 11/11 | 11/11 | 11/11 | 11/11 | 0 | 0 | 0 | 0 |
| active-records-synthetic | Synthetic active-records baseline | synthetic_baseline | 11/11 | 11/11 | 11/11 | 11/11 | 0 | 0 | 0 | 0 |
| latest-assertion-synthetic | Synthetic latest-assertion negative control | synthetic_baseline | 6/11 | 7/11 | 6/11 | 8/11 | 0 | 0 | 0 | 0 |
| graphiti-neo4j-live-unavailable | Graphiti-on-Neo4j (live Python + Neo4j runtime) | unavailable_external_runtime | 0/11 | 0/11 | 0/11 | 0/11 | 0 | 11 | 0 | 0 |
| graphiti-relate-live-unavailable | Graphiti-on-Relate (live Python + relate serve runtime) | unavailable_external_runtime | 0/11 | 0/11 | 0/11 | 0/11 | 0 | 11 | 0 | 0 |

## Relate per-statement compatibility screening (unpatched Graphiti)

| Statement | Category | Neo4j | Relate | Patched |
| --- | --- | --- | --- | --- |
| stmt-fulltext-index-nodes | index_build | pass | pass | false |
| stmt-fulltext-index-options | index_build | pass | fail | false |
| stmt-entity-edge-merge | write_persistence | pass | pass | false |
| stmt-fulltext-query-nodes | retrieval_query | pass | pass | false |
| stmt-fulltext-query-relationships | retrieval_query | pass | shape_difference | false |
| stmt-episode-delete | maintenance_delete | pass | pass | false |

## Graphiti-on-Neo4j vs Graphiti-on-Relate observation diff

| Query | Answer Equal | Citations Equal | Order Equal | Traced Statement |
| --- | --- | --- | --- | --- |
| q-initial-region | true | true | true | none |
| q-unknown-budget | true | true | true | none |
| q-corrected-region | true | true | true | none |
| q-duplicate-tier | true | true | false | stmt-fulltext-query-relationships |
| q-unaffected-owner | true | true | true | none |
| q-conflict-region | true | true | true | none |
| q-partial-withdrawal-tier | true | true | true | none |
| q-episode-delete-tier | true | true | true | none |
| q-resolved-region | true | true | true | none |
| q-historical-epoch-1-region | true | true | true | none |
| q-final-unaffected-owner | true | true | true | none |
