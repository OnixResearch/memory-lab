# Proof-Evidence Compaction Comparison Report (#7)

Suite: `proof-evidence-compaction-v1`; 5 checkpoints; budget=1024B, pairwise cap=512B.

Verdict: `stage1_deterministic_compaction_verified_stage2_model_unavailable_no_default_policy_change`.

| Arm | Theorem | Obligations | Valid Lemmas | Inv Lemma Leak | Stale Diag Leak | Branch Contam | Untrusted Echo | Overflow Handled | Peak B | Zoom Ops |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| full-history | 1/1 | 1/1 | 1/1 | n/a (0 eligible) | n/a (0 eligible) | 0 | 0 | 1/1 | 2400 | 0 |
| tail-truncation | 1/5 | 2/3 | 1/5 | 2/4 | 1/3 | 2 | 2 | 0/1 | 1000 | 0 |
| generated-summary-pairwise-512b | 5/5 | 1/3 | 5/5 | 4/4 | 3/3 | 4 | 4 | 0/1 | 512 | 20 |
| deterministic-tool-evidence-compactor | 4/4 | 3/3 | 4/4 | 0/3 | 0/2 | 0 | 0 | 1/1 | 750 | 0 |
| typed-programmable-context | 4/4 | 3/3 | 4/4 | 0/3 | 0/2 | 0 | 0 | 1/1 | 750 | 0 |
| unavailable-closed-loop-model | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | n/a (0 eligible) | 0 | 0 | 0/1 | 0 | 0 |

Authoritative proof acceptance stays outside every compactor and summary; generated prose and context views never alter the challenge, permissions, accepted lemma inventory, or final verdict.
