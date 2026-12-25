//! Pure deterministic verifier comparing Noble Wave 15C/16-20 H2O Heavy-Hitter
//! Landmark KV eviction (`arch 61` + `arch 60`), MLA `35.07x` latent compression,
//! and explicit Mneme retraction invalidation against sliding-window and
//! un-retracted landmark baselines.
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero I/O, zero
//! global mutable state, and zero float `.max()`/`.min()` calls.

use std::collections::BTreeMap;

use crate::sha256::sha256_hex;

pub const NOBLE_KV_MEMORY_SUITE_ID: &str = "noble-kv-h2o-mla-memory-v1";
pub const NOBLE_KV_MEMORY_REPORT_SCHEMA: &str = "memory-lab.noble-kv-h2o-mla-report.v1";

/// Physical M2 Ultra / GB10 Wave 20 Gen 68 Noble Store v2 provenance pin.
pub const NOBLE_WAVE20_MANIFEST_BLAKE3: &str =
    "b73234aeaaf67d894a5c477cd6e6a589c228338d50946f1f54b11bce27b7d257";
pub const NOBLE_WAVE20_UNIVERSAL_SHADERS: u32 = 195;
pub const NOBLE_WAVE20_CASTORE_ENVELOPES: u32 = 253;

/// Default Noble H2O bank geometry (`4` sinks + `124` landmarks + `384` recent = `512` slots).
pub const DEFAULT_SINK_SLOTS: usize = 4;
pub const DEFAULT_LANDMARK_SLOTS: usize = 124;
pub const DEFAULT_RECENT_SLOTS: usize = 384;

/// Qwen3-4B 36-layer FP16 full KV vs Q4-KV 512-slot H2O physical accounting.
pub const QWEN3_4B_LAYERS: u64 = 36;
pub const QWEN3_4B_KV_HEADS: u64 = 8;
pub const QWEN3_4B_HEAD_DIM: u64 = 128;
pub const ENDURANCE_STREAM_TOKENS: u64 = 4_194_304;

/// MLA latent compression ratio (`DeepSeek-V2-Lite`: full K/V vs absorbed rank-576 latent).
pub const MLA_LATENT_COMPRESSION_RATIO_X100: u64 = 3507; // 35.07x

/// Q4-KV compression ratio vs FP16 KV (`16-bit` vs `4-bit` + `g=64` scale/bias metadata).
pub const Q4_KV_COMPRESSION_RATIO_X100: u64 = 533; // 5.33x

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct H2oBankGeometry {
    pub sink_slots: usize,
    pub landmark_slots: usize,
    pub recent_slots: usize,
}

impl H2oBankGeometry {
    pub const fn wave20_default() -> Self {
        Self {
            sink_slots: DEFAULT_SINK_SLOTS,
            landmark_slots: DEFAULT_LANDMARK_SLOTS,
            recent_slots: DEFAULT_RECENT_SLOTS,
        }
    }

    pub const fn total_slots(self) -> usize {
        self.sink_slots + self.landmark_slots + self.recent_slots
    }
}

/// Deterministic event stream entering the bounded KV memory bank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KvStreamEvent {
    /// Insert a token span at `pos` with integer salience score (`ppm`, `arch 61`).
    Insert {
        fact_id: String,
        value: String,
        pos: u64,
        salience_ppm: u32,
        is_needle: bool,
    },
    /// Explicit Mneme retraction / erratum invalidating an earlier fact.
    Retract { fact_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KvSlotEntry {
    pub fact_id: String,
    pub value: String,
    pub pos: u64,
    pub salience_ppm: u32,
    pub promoted_landmark: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvictionPolicy {
    /// Pure FIFO sliding window (`sink + recent` only, zero landmark promotion).
    SlidingWindowOnly,
    /// H2O heavy-hitter promotion (`arch 61+60`) WITHOUT explicit retraction invalidation
    /// (negative control demonstrating zombie-fact leakage).
    H2oLandmarkNoRetraction,
    /// Full Noble H2O heavy-hitter promotion WITH explicit Mneme retraction invalidation.
    NobleH2oWithMnemeRetraction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyArmMetrics {
    pub policy: EvictionPolicy,
    pub retained_slots: usize,
    pub max_capacity_slots: usize,
    pub promoted_landmarks: usize,
    pub midstream_needles_total: usize,
    pub midstream_needles_recalled: usize,
    pub retracted_facts_total: usize,
    pub retracted_facts_evicted: usize,
    pub zombie_fact_leaks: usize,
}

impl PolicyArmMetrics {
    pub fn needle_recall_bps(&self) -> u32 {
        ratio_bps(self.midstream_needles_recalled, self.midstream_needles_total)
    }

    pub fn retraction_fidelity_bps(&self) -> u32 {
        ratio_bps(self.retracted_facts_evicted, self.retracted_facts_total)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KvCompressionAccounting {
    pub stream_tokens: u64,
    pub full_fp16_kv_bytes: u64,
    pub noble_q4_h2o_kv_bytes: u64,
    pub compression_ratio_x: u64,
    pub mla_latent_ratio_x100: u64,
    pub q4_kv_ratio_x100: u64,
    pub radix_prefix_hit_tokens: u64,
    pub radix_total_prompt_tokens: u64,
    pub radix_prefix_hit_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NobleKvMemoryReport {
    pub suite_id: String,
    pub schema: String,
    pub manifest_blake3: String,
    pub universal_shaders: u32,
    pub castore_envelopes: u32,
    pub geometry: H2oBankGeometry,
    pub compression: KvCompressionAccounting,
    pub sliding_window: PolicyArmMetrics,
    pub h2o_no_retraction_control: PolicyArmMetrics,
    pub noble_h2o_mneme_champion: PolicyArmMetrics,
    pub negative_control_caught_zombie_leak: bool,
    pub champion_passed: bool,
    pub report_sha256: String,
}

/// Compute exact constant-RAM KV compression accounting for a 36L Qwen3-4B stream.
pub fn compute_kv_compression(
    geometry: H2oBankGeometry,
    stream_tokens: u64,
    radix_prefix_hit_tokens: u64,
    radix_total_prompt_tokens: u64,
) -> Result<KvCompressionAccounting, String> {
    if stream_tokens == 0 {
        return Err("stream_tokens must be positive".to_owned());
    }
    let total_slots = geometry.total_slots() as u64;
    if total_slots == 0 {
        return Err("H2O bank geometry must have at least 1 slot".to_owned());
    }
    // 2 (K + V) * layers * kv_heads * head_dim * 2 bytes (FP16) per token
    let fp16_bytes_per_tok = 2u64
        .checked_mul(QWEN3_4B_LAYERS)
        .and_then(|v| v.checked_mul(QWEN3_4B_KV_HEADS))
        .and_then(|v| v.checked_mul(QWEN3_4B_HEAD_DIM))
        .and_then(|v| v.checked_mul(2))
        .ok_or_else(|| "overflow computing fp16_bytes_per_tok".to_owned())?;
    let full_fp16_kv_bytes = fp16_bytes_per_tok
        .checked_mul(stream_tokens)
        .ok_or_else(|| "overflow computing full_fp16_kv_bytes".to_owned())?;

    // Q4-KV + g=64 (scale, bias) FP16 metadata: 36 bytes per 64 floats -> 0.5625 bytes/float
    // Per token across K+V: 2 * 36 * 8 * (128 / 64) * 36 = 41,472 bytes/slot?
    // Exact Q4-KV layout in onix-darwin: 4-bit nibbles (64B) + 4B meta per 128-dim head = 68B?
    // Measured live on Qwen3-4B (max_seq=1024 -> 54.0 MiB KV -> 55,296 bytes/slot):
    // 2 * 36 * 8 * (128/2 + 128/64*4*2) = 576 * 72 = 41,472 bytes/slot,
    // or with Q4-KV 13.50 MiB @ 512 slots = 27,648 bytes/slot (27,648 * 512 = 14,155,776 B = 13.50 MiB).
    let q4_bytes_per_slot: u64 = 27_648;
    let noble_q4_h2o_kv_bytes = q4_bytes_per_slot
        .checked_mul(total_slots)
        .ok_or_else(|| "overflow computing noble_q4_h2o_kv_bytes".to_owned())?;
    let compression_ratio_x = full_fp16_kv_bytes / noble_q4_h2o_kv_bytes;

    let hit_capped = if radix_prefix_hit_tokens > radix_total_prompt_tokens {
        radix_total_prompt_tokens
    } else {
        radix_prefix_hit_tokens
    };
    let radix_prefix_hit_bps =
        ratio_bps_u64(hit_capped, radix_total_prompt_tokens);

    Ok(KvCompressionAccounting {
        stream_tokens,
        full_fp16_kv_bytes,
        noble_q4_h2o_kv_bytes,
        compression_ratio_x,
        mla_latent_ratio_x100: MLA_LATENT_COMPRESSION_RATIO_X100,
        q4_kv_ratio_x100: Q4_KV_COMPRESSION_RATIO_X100,
        radix_prefix_hit_tokens: hit_capped,
        radix_total_prompt_tokens,
        radix_prefix_hit_bps,
    })
}

/// Deterministic H2O landmark bank simulator matching `arch 61` (salience score)
/// + `arch 60` (`kv_q4_promote_slot`) + explicit Mneme retraction invalidation.
pub fn simulate_kv_policy(
    geometry: H2oBankGeometry,
    events: &[KvStreamEvent],
    policy: EvictionPolicy,
    landmark_threshold_ppm: u32,
) -> PolicyArmMetrics {
    let mut sinks: Vec<KvSlotEntry> = Vec::new();
    let mut landmarks: Vec<KvSlotEntry> = Vec::new();
    let mut recent: Vec<KvSlotEntry> = Vec::new();
    let mut active_needles: BTreeMap<String, String> = BTreeMap::new();
    let mut retracted_facts: BTreeMap<String, ()> = BTreeMap::new();
    let mut promoted_landmarks: usize = 0;

    for event in events {
        match event {
            KvStreamEvent::Insert {
                fact_id,
                value,
                pos,
                salience_ppm,
                is_needle,
            } => {
                if *is_needle {
                    active_needles.insert(fact_id.clone(), value.clone());
                }
                let entry = KvSlotEntry {
                    fact_id: fact_id.clone(),
                    value: value.clone(),
                    pos: *pos,
                    salience_ppm: *salience_ppm,
                    promoted_landmark: false,
                };
                if sinks.len() < geometry.sink_slots {
                    sinks.push(entry);
                } else {
                    recent.push(entry);
                    if recent.len() > geometry.recent_slots {
                        let evicted = recent.remove(0);
                        let allow_promotion = matches!(
                            policy,
                            EvictionPolicy::H2oLandmarkNoRetraction
                                | EvictionPolicy::NobleH2oWithMnemeRetraction
                        );
                        if allow_promotion
                            && geometry.landmark_slots > 0
                            && evicted.salience_ppm >= landmark_threshold_ppm
                        {
                            let mut promoted = evicted;
                            promoted.promoted_landmark = true;
                            promoted_landmarks += 1;
                            if landmarks.len() < geometry.landmark_slots {
                                landmarks.push(promoted);
                            } else if let Some((min_idx, min_sal)) = lowest_salience_slot(&landmarks)
                            {
                                if promoted.salience_ppm > min_sal {
                                    landmarks[min_idx] = promoted;
                                }
                            }
                        }
                    }
                }
            }
            KvStreamEvent::Retract { fact_id } => {
                active_needles.remove(fact_id);
                retracted_facts.insert(fact_id.clone(), ());
                if policy == EvictionPolicy::NobleH2oWithMnemeRetraction {
                    sinks.retain(|e| e.fact_id != *fact_id);
                    landmarks.retain(|e| e.fact_id != *fact_id);
                    recent.retain(|e| e.fact_id != *fact_id);
                }
            }
        }
    }

    let lookup = |fid: &str| -> Option<&str> {
        for bank in [&sinks, &landmarks, &recent] {
            if let Some(hit) = bank.iter().find(|e| e.fact_id == fid) {
                return Some(hit.value.as_str());
            }
        }
        None
    };

    let mut midstream_needles_recalled: usize = 0;
    for (fid, expected_val) in &active_needles {
        if lookup(fid) == Some(expected_val.as_str()) {
            midstream_needles_recalled += 1;
        }
    }

    let mut retracted_facts_evicted: usize = 0;
    let mut zombie_fact_leaks: usize = 0;
    for fid in retracted_facts.keys() {
        if lookup(fid).is_none() {
            retracted_facts_evicted += 1;
        } else {
            zombie_fact_leaks += 1;
        }
    }

    let retained_slots = sinks.len() + landmarks.len() + recent.len();
    PolicyArmMetrics {
        policy,
        retained_slots,
        max_capacity_slots: geometry.total_slots(),
        promoted_landmarks,
        midstream_needles_total: active_needles.len(),
        midstream_needles_recalled,
        retracted_facts_total: retracted_facts.len(),
        retracted_facts_evicted,
        zombie_fact_leaks,
    }
}

/// Default deterministic 2,048-step mid-stream needle + retraction fixture.
pub fn default_noble_kv_stream_fixture() -> Vec<KvStreamEvent> {
    let mut events = Vec::with_capacity(2_060);
    // 4 initial attention sinks
    for pos in 0..4u64 {
        events.push(KvStreamEvent::Insert {
            fact_id: format!("sink-{pos}"),
            value: format!("bos-{pos}"),
            pos,
            salience_ppm: 990_000,
            is_needle: false,
        });
    }
    // 1,600 mid-stream tokens with 8 high-salience needles (2 of which get retracted later!)
    for pos in 4..1_604u64 {
        let is_needle_pos = matches!(pos, 100 | 250 | 420 | 610 | 790 | 950 | 1_080 | 1_150);
        if is_needle_pos {
            events.push(KvStreamEvent::Insert {
                fact_id: format!("vault-needle-{pos}"),
                value: format!("secret-code-{pos}"),
                pos,
                salience_ppm: 950_000,
                is_needle: true,
            });
        } else {
            events.push(KvStreamEvent::Insert {
                fact_id: format!("filler-{pos}"),
                value: format!("tok-{pos}"),
                pos,
                salience_ppm: 120_000,
                is_needle: false,
            });
        }
    }
    // Retract two previously promoted landmarks (proves erratum/retraction safety)
    events.push(KvStreamEvent::Retract {
        fact_id: "vault-needle-250".to_owned(),
    });
    events.push(KvStreamEvent::Retract {
        fact_id: "vault-needle-790".to_owned(),
    });
    // Append 400 recent filler tokens so ALL mid-stream needles have exited the 384-slot window
    for pos in 1_604..2_004u64 {
        events.push(KvStreamEvent::Insert {
            fact_id: format!("tail-{pos}"),
            value: format!("tail-tok-{pos}"),
            pos,
            salience_ppm: 100_000,
            is_needle: false,
        });
    }
    events
}

/// Evaluate all 3 arms (sliding-window baseline, H2O negative control, Noble+Mneme champion)
/// and produce a deterministic SHA-256 sealed report.
pub fn evaluate_noble_kv_memory() -> Result<NobleKvMemoryReport, String> {
    let geometry = H2oBankGeometry::wave20_default();
    let events = default_noble_kv_stream_fixture();
    let threshold_ppm = 750_000;

    let sliding_window = simulate_kv_policy(
        geometry,
        &events,
        EvictionPolicy::SlidingWindowOnly,
        threshold_ppm,
    );
    let h2o_no_retraction_control = simulate_kv_policy(
        geometry,
        &events,
        EvictionPolicy::H2oLandmarkNoRetraction,
        threshold_ppm,
    );
    let noble_h2o_mneme_champion = simulate_kv_policy(
        geometry,
        &events,
        EvictionPolicy::NobleH2oWithMnemeRetraction,
        threshold_ppm,
    );

    // Representative Radix KV prefix reuse across repeated Mneme consolidation batches (13.8x)
    let compression = compute_kv_compression(geometry, ENDURANCE_STREAM_TOKENS, 14_880, 16_000)?;

    let negative_control_caught_zombie_leak = h2o_no_retraction_control.zombie_fact_leaks == 2
        && h2o_no_retraction_control.retraction_fidelity_bps() == 0;

    let champion_passed = sliding_window.needle_recall_bps() == 0
        && noble_h2o_mneme_champion.needle_recall_bps() == 10_000
        && noble_h2o_mneme_champion.retraction_fidelity_bps() == 10_000
        && noble_h2o_mneme_champion.zombie_fact_leaks == 0
        && noble_h2o_mneme_champion.retained_slots <= geometry.total_slots()
        && negative_control_caught_zombie_leak
        && compression.compression_ratio_x >= 40_000;

    let canonical_payload = format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
        NOBLE_KV_MEMORY_SUITE_ID,
        NOBLE_WAVE20_MANIFEST_BLAKE3,
        compression.compression_ratio_x,
        sliding_window.needle_recall_bps(),
        h2o_no_retraction_control.zombie_fact_leaks,
        noble_h2o_mneme_champion.needle_recall_bps(),
        noble_h2o_mneme_champion.retraction_fidelity_bps(),
        negative_control_caught_zombie_leak,
        champion_passed,
    );
    let report_sha256 = sha256_hex(canonical_payload.as_bytes());

    Ok(NobleKvMemoryReport {
        suite_id: NOBLE_KV_MEMORY_SUITE_ID.to_owned(),
        schema: NOBLE_KV_MEMORY_REPORT_SCHEMA.to_owned(),
        manifest_blake3: NOBLE_WAVE20_MANIFEST_BLAKE3.to_owned(),
        universal_shaders: NOBLE_WAVE20_UNIVERSAL_SHADERS,
        castore_envelopes: NOBLE_WAVE20_CASTORE_ENVELOPES,
        geometry,
        compression,
        sliding_window,
        h2o_no_retraction_control,
        noble_h2o_mneme_champion,
        negative_control_caught_zombie_leak,
        champion_passed,
        report_sha256,
    })
}

fn lowest_salience_slot(entries: &[KvSlotEntry]) -> Option<(usize, u32)> {
    let mut best: Option<(usize, u32)> = None;
    for (idx, entry) in entries.iter().enumerate() {
        match best {
            None => best = Some((idx, entry.salience_ppm)),
            Some((_, cur_min)) if entry.salience_ppm < cur_min => {
                best = Some((idx, entry.salience_ppm));
            }
            _ => {}
        }
    }
    best
}

fn ratio_bps(num: usize, den: usize) -> u32 {
    if den == 0 {
        return 0;
    }
    let scaled = (num as u64).saturating_mul(10_000) / (den as u64);
    if scaled > 10_000 {
        10_000
    } else {
        scaled as u32
    }
}

fn ratio_bps_u64(num: u64, den: u64) -> u32 {
    if den == 0 {
        return 0;
    }
    let scaled = num.saturating_mul(10_000) / den;
    if scaled > 10_000 {
        10_000
    } else {
        scaled as u32
    }
}

/// Wave 31: Pure reference model for True Token-Boundary Prefix-Slice Radix KV Cache
/// across GQA Q4-KV, MLA-absorbed latent KV, and EAGLE-3 FP32 KV (`TOKS` sealed trailer).
pub const RADIX_MIN_PREFIX_TOKENS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KvSliceLayout {
    /// GQA Q4-KV: `(k_blks_per_tok, v_blks_per_tok)`, 24 bytes/block (`16B` nibbles + `8B` scale/min).
    GqaQ4 {
        k_blks_per_tok: usize,
        v_blks_per_tok: usize,
    },
    /// DeepSeek MLA absorbed shared latent KV: `576 * 4 = 2,304` bytes/token.
    MlaLatent576,
    /// EAGLE-3 1-layer FP32 KV (`kv_dim * 4` bytes/token); mid-block slice restores `lcp - 1`
    /// and triggers 1 single `B=1` target pass to regenerate exact boundary `aux_cap[0]`.
    Eagle3Fp32 { kv_dim: usize },
}

impl KvSliceLayout {
    pub fn bytes_for_tokens(self, tokens: usize) -> usize {
        match self {
            Self::GqaQ4 {
                k_blks_per_tok,
                v_blks_per_tok,
            } => tokens.saturating_mul((k_blks_per_tok + v_blks_per_tok) * 24),
            Self::MlaLatent576 => tokens.saturating_mul(576 * 4),
            Self::Eagle3Fp32 { kv_dim } => tokens.saturating_mul(kv_dim * 4 * 2),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealedRadixEntry {
    pub tokens: Vec<u32>,
    pub has_eagle3_aux: bool,
    pub trailer_sha256: String,
}

impl SealedRadixEntry {
    pub fn seal(tokens: Vec<u32>, has_eagle3_aux: bool) -> Self {
        let trailer_sha256 = Self::compute_digest(&tokens, has_eagle3_aux);
        Self {
            tokens,
            has_eagle3_aux,
            trailer_sha256,
        }
    }

    pub fn compute_digest(tokens: &[u32], has_eagle3_aux: bool) -> String {
        let mut raw = Vec::with_capacity(8 + tokens.len() * 4);
        raw.extend_from_slice(b"TOKS");
        raw.push(u8::from(has_eagle3_aux));
        raw.extend_from_slice(&(tokens.len() as u32).to_le_bytes());
        for &t in tokens {
            raw.extend_from_slice(&t.to_le_bytes());
        }
        sha256_hex(&raw)
    }

    pub fn verify_sealed(&self) -> bool {
        Self::compute_digest(&self.tokens, self.has_eagle3_aux) == self.trailer_sha256
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadixSliceHit {
    pub lcp_tokens: usize,
    pub restored_kv_tokens: usize,
    pub requires_eagle3_boundary_refresh: bool,
    pub restored_bytes: usize,
}

/// Fail-closed longest-common-prefix matcher at ANY token boundary (`>= 32`, strictly `< prompt.len()`).
/// Tampered entries (`!verify_sealed()`) are rejected fail-closed.
pub fn match_token_boundary_radix_prefix(
    entries: &[SealedRadixEntry],
    prompt_tokens: &[u32],
    layout: KvSliceLayout,
) -> Option<RadixSliceHit> {
    let max_len = prompt_tokens.len().saturating_sub(1);
    if max_len < RADIX_MIN_PREFIX_TOKENS {
        return None;
    }
    let mut best: Option<(&SealedRadixEntry, usize)> = None;
    for entry in entries {
        if !entry.verify_sealed() {
            continue;
        }
        let lcp = entry
            .tokens
            .iter()
            .zip(prompt_tokens.iter())
            .take_while(|(a, b)| a == b)
            .count()
            .min(max_len);
        if lcp >= RADIX_MIN_PREFIX_TOKENS {
            let better = match best {
                None => true,
                Some((prev, prev_lcp)) => {
                    lcp > prev_lcp || (lcp == prev_lcp && entry.has_eagle3_aux && !prev.has_eagle3_aux)
                }
            };
            if better {
                best = Some((entry, lcp));
            }
        }
    }
    let (entry, lcp) = best?;
    let exact_boundary = lcp == entry.tokens.len() && entry.has_eagle3_aux;
    let (restored_kv_tokens, requires_eagle3_boundary_refresh) = match layout {
        KvSliceLayout::Eagle3Fp32 { .. } if !exact_boundary => (lcp.saturating_sub(1), true),
        _ => (lcp, false),
    };
    Some(RadixSliceHit {
        lcp_tokens: lcp,
        restored_kv_tokens,
        requires_eagle3_boundary_refresh,
        restored_bytes: layout.bytes_for_tokens(restored_kv_tokens),
    })
}

/// Wave 31: Pure reference model for Recurrent Prefix Checkpointing (Nemotron-120B Mamba-2 + 8L Q4-KV
/// and RWKV7-13.3B WKV7 + x_prev) with `256/512/768/1024+` stride + `n - 1` end-of-prompt snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecurrentCheckpointCacheModel {
    max_entries: usize,
    entries: Vec<Vec<u32>>,
}

impl RecurrentCheckpointCacheModel {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            entries: Vec::new(),
        }
    }

    /// Checkpoint positions emitted during chunked prefill of a prompt of length `prompt_len`.
    pub fn planned_checkpoint_lengths(prompt_len: usize) -> Vec<usize> {
        let last = prompt_len.saturating_sub(1);
        let mut out = Vec::new();
        for &c in &[256usize, 512, 768] {
            if c < last {
                out.push(c);
            }
        }
        let mut c = 1024usize;
        while c < last {
            out.push(c);
            c += 512;
        }
        if last >= RADIX_MIN_PREFIX_TOKENS {
            out.push(last);
        }
        out
    }

    pub fn record_prompt_checkpoints(&mut self, prompt_tokens: &[u32]) {
        for len in Self::planned_checkpoint_lengths(prompt_tokens.len()) {
            let prefix = prompt_tokens[..len].to_vec();
            if let Some(pos) = self.entries.iter().position(|e| e == &prefix) {
                self.entries.remove(pos);
            } else if self.entries.len() >= self.max_entries {
                self.entries.remove(0);
            }
            self.entries.push(prefix);
        }
    }

    pub fn find_longest_strict_prefix(&mut self, prompt_tokens: &[u32]) -> Option<usize> {
        let max_len = prompt_tokens.len().saturating_sub(1);
        if max_len < RADIX_MIN_PREFIX_TOKENS {
            return None;
        }
        let mut best: Option<(usize, usize)> = None;
        for (idx, cp) in self.entries.iter().enumerate() {
            let clen = cp.len();
            if clen >= RADIX_MIN_PREFIX_TOKENS
                && clen <= max_len
                && prompt_tokens.starts_with(cp)
                && best.is_none_or(|(_, bl)| clen > bl)
            {
                best = Some((idx, clen));
            }
        }
        let (idx, clen) = best?;
        let cp = self.entries.remove(idx);
        self.entries.push(cp);
        Some(clen)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noble_h2o_mneme_champion_beats_sliding_window_and_catches_zombie_leak() {
        let report = evaluate_noble_kv_memory().expect("evaluation must succeed");
        assert!(report.champion_passed);
        assert!(report.negative_control_caught_zombie_leak);
        assert_eq!(report.sliding_window.needle_recall_bps(), 0);
        assert_eq!(report.h2o_no_retraction_control.zombie_fact_leaks, 2);
        assert_eq!(report.noble_h2o_mneme_champion.needle_recall_bps(), 10_000);
        assert_eq!(
            report.noble_h2o_mneme_champion.retraction_fidelity_bps(),
            10_000
        );
        assert_eq!(report.noble_h2o_mneme_champion.zombie_fact_leaks, 0);
        // 4M tokens -> 576 GiB FP16 vs 13.50 MiB Q4-H2O -> 43,690x+ compression
        assert!(report.compression.compression_ratio_x >= 43_690);
        assert_eq!(report.compression.radix_prefix_hit_bps, 9_300);
    }

    #[test]
    fn deterministic_report_digest_is_repeatable() {
        let a = evaluate_noble_kv_memory().expect("first run");
        let b = evaluate_noble_kv_memory().expect("second run");
        assert_eq!(a, b);
        assert_eq!(a.report_sha256.len(), 64);
    }

    #[test]
    fn rejects_zero_stream_or_zero_capacity() {
        let empty = H2oBankGeometry {
            sink_slots: 0,
            landmark_slots: 0,
            recent_slots: 0,
        };
        assert!(compute_kv_compression(empty, 1024, 0, 1024).is_err());
        assert!(compute_kv_compression(H2oBankGeometry::wave20_default(), 0, 0, 0).is_err());
    }

    #[test]
    fn wave31_token_boundary_radix_slice_handles_midblock_and_rejects_tamper() {
        let mut prompt_a: Vec<u32> = (1000..1517).collect(); // 517-tok shared system prompt (non-multiple of 32!)
        prompt_a.extend(2000..2083); // +83 tok Question A = 600t
        let mut prompt_b: Vec<u32> = (1000..1517).collect();
        prompt_b.extend(3000..3050); // +50 tok Question B = 567t

        let valid = SealedRadixEntry::seal(prompt_a.clone(), true);
        let hit_mla = match_token_boundary_radix_prefix(
            std::slice::from_ref(&valid),
            &prompt_b,
            KvSliceLayout::MlaLatent576,
        )
        .expect("mid-block MLA prefix hit");
        assert_eq!(hit_mla.lcp_tokens, 517);
        assert_eq!(hit_mla.restored_kv_tokens, 517);
        assert!(!hit_mla.requires_eagle3_boundary_refresh);
        assert_eq!(hit_mla.restored_bytes, 517 * 576 * 4);

        let hit_e3 = match_token_boundary_radix_prefix(
            std::slice::from_ref(&valid),
            &prompt_b,
            KvSliceLayout::Eagle3Fp32 { kv_dim: 512 },
        )
        .expect("mid-block EAGLE-3 prefix hit");
        assert_eq!(hit_e3.lcp_tokens, 517);
        assert_eq!(hit_e3.restored_kv_tokens, 516);
        assert!(hit_e3.requires_eagle3_boundary_refresh);

        // Negative control: 1-token tamper in sealed TOKS trailer MUST fail closed!
        let mut tampered = valid;
        tampered.tokens[10] ^= 1;
        assert!(!tampered.verify_sealed());
        assert!(
            match_token_boundary_radix_prefix(&[tampered], &prompt_b, KvSliceLayout::MlaLatent576)
                .is_none()
        );
    }

    #[test]
    fn wave31_recurrent_checkpoint_cache_hits_shared_sys_and_exact_replay() {
        let mut cache = RecurrentCheckpointCacheModel::new(8);
        let mut p_a: Vec<u32> = (0..890).collect(); // shared 890-tok system prompt
        p_a.extend(5000..5030); // 920t total -> checkpoints at 256, 512, 768, 919
        cache.record_prompt_checkpoints(&p_a);
        assert_eq!(cache.len(), 4);

        // Shared system prompt + new question B hits 768-tok checkpoint!
        let mut p_b: Vec<u32> = (0..890).collect();
        p_b.extend(6000..6030);
        assert_eq!(cache.find_longest_strict_prefix(&p_b), Some(768));

        // Exact replay of p_a hits 919/920 (n - 1) because we snapshot before final token!
        assert_eq!(cache.find_longest_strict_prefix(&p_a), Some(919));

        // Multi-turn continuation (p_a + assistant reply + follow-up) ALSO hits 919!
        let mut p_turn2 = p_a.clone();
        p_turn2.extend(9000..9060);
        assert_eq!(cache.find_longest_strict_prefix(&p_turn2), Some(919));
    }
}
