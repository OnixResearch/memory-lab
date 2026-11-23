# Pinned Memorilla Learned-Memory-Token Comparison Report (#16)

Suite: `memorilla-adapter-comparison-v1`; 16 memory-token slots; 3 checkpoints, 9 queries.

Corpus prep saw downstream questions: `false`.
Live GPU runtime executed: `false`.
Physical telemetry: `unavailable`.
Disclosure: Grounded in Memorilla (https://arxiv.org/abs/2610.21375; https://github.com/snap-stanford/memorilla; https://huggingface.co/memorilla/Memorilla-Qwen3-8B; https://x.com/techNmak/status/2119053163453981086). Author claims are unverified; live Memorilla-Qwen3-8B GPU inference is unavailable offline.

| Arm | Mode | Re-encode Policy | Reader Acc | Grounded Acc | Stale | Prep Ops (Init+Re+Fail) | Re-encodes | Break-Even Q | Unsupported | Unavailable |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| memorilla-static-tokens-contract | bounded_contract_harness | encode_once_static_tokens | 5/9 | 1/9 | 2/3 | 48 (48+0+0) | 1 | 12 | 1 | 0 |
| memorilla-reencode-on-change-contract | bounded_contract_harness | full_reencode_on_corpus_mutation | 8/9 | 2/9 | 0/3 | 168 (48+112+8) | 3 | 42 | 1 | 0 |
| active-records-synthetic | synthetic_baseline | none_explicit_index | 9/9 | 9/9 | 0/3 | 0 (0+0+0) | 0 | n/a | 0 | 0 |
| latest-assertion-synthetic | synthetic_baseline | none_overwrite_map | 6/9 | 5/9 | 1/3 | 0 (0+0+0) | 0 | n/a | 0 | 0 |
| memorilla-qwen3-8b-live-unavailable | unavailable_external_runtime | live_qwen3_8b_gpu_unprovisioned | 0/9 | 0/9 | 0/3 | 0 (0+0+0) | 0 | n/a | 0 | 9 |
