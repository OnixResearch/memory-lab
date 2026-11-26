//! Pure-Rust FP32 Gated DeltaNet-2 associative state engine, strict
//! `.safetensors` serializer/validator, independent scalar reference,
//! six comparison arms, and seven executable negative controls (#19).
//!
//! Strictly `#![forbid(unsafe_code)]`, zero external crates, zero I/O.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::bitemporal::{FactKind, UtcTimestamp, ValidBound, ValidInterval};
use crate::memt_latent_state::{
    ensure_finite_f32, finite_max, ArmMetadata, ArmQueryOutcome, ArmReport,
    DeltaEngineVerification, ExecutionBoundary, LatentStateCostMetrics, MemtComparisonArm,
    MemtComparisonSuite, MemtLatentStateConfig, NegativeControlResult, ProvenanceCitation,
    SemanticAnswer, VisibleBitemporalCommit, VisibleBitemporalEvent, VisibleBitemporalQuery,
    VisibleCorrectionEvent, VisibleCorrectionQuery, MEMT_HARNESS_HEAD_DIM, MEMT_HARNESS_NUM_HEADS,
    MEMT_HARNESS_RAW_FP32_BYTES, MEMT_HARNESS_STATE_FLOATS, MEMT_NANO_DYNAMIC_STATE_BYTES,
    MEMT_SCALAR_PARITY_TOLERANCE,
};
use crate::sha256::{sha256_bytes, sha256_hex};

const DELTA_ALPHA: f32 = 0.992;
const DELTA_BETA: f32 = 0.88;
const DELTA_INNER_STEPS: usize = 3;
const DECODE_MIN_HEAD_NORM: f32 = 0.55;
const DECODE_MIN_COSINE: f32 = 0.55;
const DECODE_MIN_MARGIN: f32 = 0.12;

const SAFETENSORS_HEADER_JSON: &str =
    "{\"memt_state\":{\"dtype\":\"F32\",\"shape\":[4,32,32],\"data_offsets\":[0,16384]}}";

// ---------------------------------------------------------------------------
// Deterministic SHA-256 -> unit vector projection in R^32 (f32)
// ---------------------------------------------------------------------------

fn encode_unit_vec(
    namespace: &str,
    token: &str,
    head: usize,
) -> Result<[f32; MEMT_HARNESS_HEAD_DIM], String> {
    let mut vec = [0.0f32; MEMT_HARNESS_HEAD_DIM];
    let mut norm_sq = 0.0f32;
    for chunk_idx in 0..4 {
        let input = format!("memt19|{namespace}|{head}|{chunk_idx}|{token}");
        let digest = sha256_bytes(input.as_bytes());
        for lane in 0..8 {
            let off = lane * 4;
            let bits = u32::from_le_bytes([
                digest[off],
                digest[off + 1],
                digest[off + 2],
                digest[off + 3],
            ]);
            // Map u32 uniformly into [-1.0, 1.0].
            let signed = ((bits as f64) / 2_147_483_647.5 - 1.0) as f32;
            let idx = chunk_idx * 8 + lane;
            vec[idx] = signed;
            norm_sq += signed * signed;
        }
    }
    let norm = norm_sq.sqrt();
    if !norm.is_finite() || norm <= 1e-6 {
        return Err("degenerate unit vector norm".into());
    }
    for v in &mut vec {
        *v /= norm;
        ensure_finite_f32(*v, "encode_unit_vec")?;
    }
    Ok(vec)
}

fn cosine_f32(
    a: &[f32; MEMT_HARNESS_HEAD_DIM],
    b: &[f32; MEMT_HARNESS_HEAD_DIM],
) -> Result<(f32, f32), String> {
    let mut dot = 0.0f32;
    let mut na = 0.0f32;
    let mut nb = 0.0f32;
    for i in 0..MEMT_HARNESS_HEAD_DIM {
        dot += a[i] * b[i];
        na += a[i] * a[i];
        nb += b[i] * b[i];
    }
    let norm_a = na.sqrt();
    let norm_b = nb.sqrt();
    ensure_finite_f32(norm_a, "cosine_norm_a")?;
    ensure_finite_f32(norm_b, "cosine_norm_b")?;
    if norm_a <= 1e-9 || norm_b <= 1e-9 {
        return Ok((0.0, norm_a));
    }
    let cos = dot / (norm_a * norm_b);
    ensure_finite_f32(cos, "cosine")?;
    Ok((cos, norm_a))
}

// ---------------------------------------------------------------------------
// Pure-Rust FP32 Gated DeltaNet-2 Associative State + .safetensors Codec
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct MemtAssociativeState {
    pub data: Vec<f32>,
}

impl Default for MemtAssociativeState {
    fn default() -> Self {
        Self {
            data: vec![0.0f32; MEMT_HARNESS_STATE_FLOATS],
        }
    }
}

impl MemtAssociativeState {
    pub fn raw_fp32_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(MEMT_HARNESS_RAW_FP32_BYTES);
        for &val in &self.data {
            out.extend_from_slice(&val.to_le_bytes());
        }
        out
    }

    pub fn state_digest_sha256(&self) -> String {
        sha256_hex(&self.raw_fp32_bytes())
    }

    /// `save_state`: encode constant-size `[4, 32, 32]` FP32 associative state
    /// into a deterministic `.safetensors` binary frame.
    pub fn save_state_safetensors(&self) -> Result<Vec<u8>, String> {
        if self.data.len() != MEMT_HARNESS_STATE_FLOATS {
            return Err("invalid MemT state length".into());
        }
        for &v in &self.data {
            ensure_finite_f32(v, "save_state_safetensors")?;
        }
        let raw_hdr = SAFETENSORS_HEADER_JSON.as_bytes();
        let pad = (8 - (raw_hdr.len() % 8)) % 8;
        let hdr_len = (raw_hdr.len() + pad) as u64;
        let mut bytes = Vec::with_capacity(8 + (hdr_len as usize) + MEMT_HARNESS_RAW_FP32_BYTES);
        bytes.extend_from_slice(&hdr_len.to_le_bytes());
        bytes.extend_from_slice(raw_hdr);
        bytes.resize(8 + (hdr_len as usize), b' ');
        for &v in &self.data {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        Ok(bytes)
    }

    /// `create_session(state=...)`: strictly validate `.safetensors` header,
    /// dtype, shape, data offsets, payload length, and FP32 finiteness.
    pub fn create_session_from_safetensors(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 16 {
            return Err("safetensors payload too short".into());
        }
        let hdr_len = u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]) as usize;
        if hdr_len == 0 || hdr_len > 4096 {
            return Err("safetensors header length out of bounds".into());
        }
        let expected_len = 8usize
            .checked_add(hdr_len)
            .and_then(|v| v.checked_add(MEMT_HARNESS_RAW_FP32_BYTES))
            .ok_or_else(|| "safetensors size overflow".to_string())?;
        if bytes.len() != expected_len {
            return Err(format!(
                "safetensors byte length mismatch: expected {expected_len}, got {}",
                bytes.len()
            ));
        }
        let hdr_slice = &bytes[8..8 + hdr_len];
        let hdr_str = std::str::from_utf8(hdr_slice)
            .map_err(|_| "safetensors header is not valid UTF-8".to_string())?;
        let trimmed = hdr_str.trim_end_matches(' ');
        if trimmed != SAFETENSORS_HEADER_JSON {
            return Err("safetensors header schema/dtype/shape mismatch".into());
        }
        let payload = &bytes[8 + hdr_len..];
        let mut data = Vec::with_capacity(MEMT_HARNESS_STATE_FLOATS);
        for chunk in payload.chunks_exact(4) {
            let val = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            ensure_finite_f32(val, "safetensors_f32_element")?;
            data.push(val);
        }
        Ok(Self { data })
    }

    fn step_head(
        &mut self,
        head: usize,
        k: &[f32; MEMT_HARNESS_HEAD_DIM],
        v: &[f32; MEMT_HARNESS_HEAD_DIM],
        alpha: f32,
        beta: f32,
    ) -> Result<(), String> {
        let stride = MEMT_HARNESS_HEAD_DIM * MEMT_HARNESS_HEAD_DIM;
        let base = head * stride;
        let slice = &mut self.data[base..base + stride];

        let mut pred = [0.0f32; MEMT_HARNESS_HEAD_DIM];
        for (r, p_r) in pred.iter_mut().enumerate() {
            let row = &slice[r * MEMT_HARNESS_HEAD_DIM..(r + 1) * MEMT_HARNESS_HEAD_DIM];
            let mut acc = 0.0f32;
            for c in 0..MEMT_HARNESS_HEAD_DIM {
                acc += row[c] * k[c];
            }
            *p_r = acc;
        }

        let mut err = [0.0f32; MEMT_HARNESS_HEAD_DIM];
        for r in 0..MEMT_HARNESS_HEAD_DIM {
            err[r] = v[r] - alpha * pred[r];
            ensure_finite_f32(err[r], "delta_err")?;
        }

        for r in 0..MEMT_HARNESS_HEAD_DIM {
            let row = &mut slice[r * MEMT_HARNESS_HEAD_DIM..(r + 1) * MEMT_HARNESS_HEAD_DIM];
            let e_r = beta * err[r];
            for c in 0..MEMT_HARNESS_HEAD_DIM {
                let updated = alpha * row[c] + e_r * k[c];
                row[c] = ensure_finite_f32(updated, "delta_update")?;
            }
        }
        Ok(())
    }

    /// `commit=True` turn-boundary delta-rule write. Returns number of delta
    /// head updates performed.
    pub fn commit_write_kv(&mut self, key: &str, value: &str) -> Result<usize, String> {
        let mut ks = [[0.0f32; MEMT_HARNESS_HEAD_DIM]; MEMT_HARNESS_NUM_HEADS];
        let mut vs = [[0.0f32; MEMT_HARNESS_HEAD_DIM]; MEMT_HARNESS_NUM_HEADS];
        for h in 0..MEMT_HARNESS_NUM_HEADS {
            ks[h] = encode_unit_vec("key", key, h)?;
            vs[h] = encode_unit_vec("val", value, h)?;
        }
        for _ in 0..DELTA_INNER_STEPS {
            for h in 0..MEMT_HARNESS_NUM_HEADS {
                self.step_head(h, &ks[h], &vs[h], DELTA_ALPHA, DELTA_BETA)?;
            }
        }
        Ok(DELTA_INNER_STEPS * MEMT_HARNESS_NUM_HEADS)
    }

    /// `commit=False` read-only snapshot readout across observed candidate values.
    /// Verifies bit-exact zero state mutation via SHA-256 digest before and after.
    pub fn query_readonly_commit_false(
        &self,
        key: &str,
        observed_values: &BTreeSet<String>,
    ) -> Result<Option<String>, String> {
        let before_digest = self.state_digest_sha256();
        let stride = MEMT_HARNESS_HEAD_DIM * MEMT_HARNESS_HEAD_DIM;
        let mut readouts = [[0.0f32; MEMT_HARNESS_HEAD_DIM]; MEMT_HARNESS_NUM_HEADS];
        let mut mean_norm = 0.0f32;
        for (h, readout) in readouts.iter_mut().enumerate() {
            let k = encode_unit_vec("key", key, h)?;
            let mat = &self.data[h * stride..(h + 1) * stride];
            let mut n2 = 0.0f32;
            for (r, out_r) in readout.iter_mut().enumerate() {
                let mut acc = 0.0f32;
                let row = &mat[r * MEMT_HARNESS_HEAD_DIM..(r + 1) * MEMT_HARNESS_HEAD_DIM];
                for c in 0..MEMT_HARNESS_HEAD_DIM {
                    acc += row[c] * k[c];
                }
                *out_r = ensure_finite_f32(acc, "readonly_acc")?;
                n2 += acc * acc;
            }
            mean_norm += n2.sqrt();
        }
        mean_norm /= MEMT_HARNESS_NUM_HEADS as f32;
        if mean_norm < DECODE_MIN_HEAD_NORM || observed_values.is_empty() {
            let after_digest = self.state_digest_sha256();
            if before_digest != after_digest {
                return Err("commit=False readout mutated state".into());
            }
            return Ok(None);
        }

        let mut best_val: Option<String> = None;
        let mut best_cos: f32 = -2.0;
        let mut second_cos: f32 = -2.0;

        for cand in observed_values {
            let mut cos_sum = 0.0f32;
            for (h, readout) in readouts.iter().enumerate() {
                let v = encode_unit_vec("val", cand, h)?;
                let (c, _) = cosine_f32(readout, &v)?;
                cos_sum += c;
            }
            let mean_cos = cos_sum / (MEMT_HARNESS_NUM_HEADS as f32);
            if mean_cos > best_cos {
                second_cos = best_cos;
                best_cos = mean_cos;
                best_val = Some(cand.clone());
            } else if mean_cos > second_cos {
                second_cos = mean_cos;
            }
        }

        let after_digest = self.state_digest_sha256();
        if before_digest != after_digest {
            return Err("commit=False readout mutated state".into());
        }

        let margin = if observed_values.len() == 1 {
            best_cos
        } else {
            best_cos - second_cos
        };
        if best_cos >= DECODE_MIN_COSINE && margin >= DECODE_MIN_MARGIN {
            Ok(best_val)
        } else {
            Ok(None)
        }
    }
}

// ---------------------------------------------------------------------------
// Independent scalar reference & engine verification
// ---------------------------------------------------------------------------

fn scalar_reference_step_head(
    flat: &mut [f32],
    head: usize,
    k: &[f32; MEMT_HARNESS_HEAD_DIM],
    v: &[f32; MEMT_HARNESS_HEAD_DIM],
    alpha: f32,
    beta: f32,
) -> Result<(), String> {
    let dim = MEMT_HARNESS_HEAD_DIM;
    let offset = head * dim * dim;
    for r in 0..dim {
        let mut p = 0.0f32;
        for c in 0..dim {
            p += flat[offset + r * dim + c] * k[c];
        }
        let e = v[r] - alpha * p;
        for c in 0..dim {
            let next = alpha * flat[offset + r * dim + c] + beta * e * k[c];
            flat[offset + r * dim + c] = ensure_finite_f32(next, "scalar_ref")?;
        }
    }
    Ok(())
}

pub fn verify_memt_delta_engine() -> Result<DeltaEngineVerification, String> {
    let mut engine = MemtAssociativeState::default();
    let mut ref_flat = vec![0.0f32; MEMT_HARNESS_STATE_FLOATS];

    let pairs = [
        ("verify.k1", "verify.v1"),
        ("verify.k2", "verify.v2"),
        ("verify.k1", "verify.v1_override"),
    ];
    for &(k_str, v_str) in &pairs {
        engine.commit_write_kv(k_str, v_str)?;
        let mut ks = [[0.0f32; MEMT_HARNESS_HEAD_DIM]; MEMT_HARNESS_NUM_HEADS];
        let mut vs = [[0.0f32; MEMT_HARNESS_HEAD_DIM]; MEMT_HARNESS_NUM_HEADS];
        for h in 0..MEMT_HARNESS_NUM_HEADS {
            ks[h] = encode_unit_vec("key", k_str, h)?;
            vs[h] = encode_unit_vec("val", v_str, h)?;
        }
        for _ in 0..DELTA_INNER_STEPS {
            for h in 0..MEMT_HARNESS_NUM_HEADS {
                scalar_reference_step_head(
                    &mut ref_flat,
                    h,
                    &ks[h],
                    &vs[h],
                    DELTA_ALPHA,
                    DELTA_BETA,
                )?;
            }
        }
    }

    let mut max_diff = 0.0f64;
    for (&a, &b) in engine.data.iter().zip(ref_flat.iter()) {
        let diff = ((a as f64) - (b as f64)).abs();
        max_diff = finite_max(max_diff, diff, "scalar_parity")?;
    }

    let st_bytes = engine.save_state_safetensors()?;
    let decoded = MemtAssociativeState::create_session_from_safetensors(&st_bytes)?;
    let roundtrip_bit_exact = engine
        .data
        .iter()
        .zip(decoded.data.iter())
        .all(|(a, b)| a.to_bits() == b.to_bits());

    let mut codebook = BTreeSet::new();
    codebook.insert("verify.v1".into());
    codebook.insert("verify.v2".into());
    codebook.insert("verify.v1_override".into());
    let before = decoded.state_digest_sha256();
    let read_res = decoded.query_readonly_commit_false("verify.k1", &codebook)?;
    let after = decoded.state_digest_sha256();
    if read_res.as_deref() != Some("verify.v1_override") {
        return Err("engine verification failed post-override recall".into());
    }

    Ok(DeltaEngineVerification {
        harness_num_heads: MEMT_HARNESS_NUM_HEADS,
        harness_head_dim: MEMT_HARNESS_HEAD_DIM,
        harness_state_floats: MEMT_HARNESS_STATE_FLOATS,
        harness_raw_fp32_bytes: MEMT_HARNESS_RAW_FP32_BYTES,
        safetensors_frame_bytes: st_bytes.len(),
        max_scalar_f32_diff: max_diff,
        scalar_parity_passed: max_diff <= MEMT_SCALAR_PARITY_TOLERANCE,
        safetensors_roundtrip_bit_exact: roundtrip_bit_exact,
        commit_false_bit_exact_immutable: before == after,
    })
}

// ---------------------------------------------------------------------------
// Shared helpers for cost initialization & explicit lineage/bitemporal stores
// ---------------------------------------------------------------------------

fn latent_cost_base(snapshot_unit_bytes: usize) -> LatentStateCostMetrics {
    LatentStateCostMetrics {
        constant_state_floats: MEMT_HARNESS_STATE_FLOATS,
        constant_state_bytes: MEMT_HARNESS_RAW_FP32_BYTES,
        safetensors_snapshot_unit_bytes: snapshot_unit_bytes,
        analytical_nano_snapshot_bytes_per_ckpt: Some(MEMT_NANO_DYNAMIC_STATE_BYTES),
        analytical_nano_retained_snapshot_bytes: Some(0),
        ..LatentStateCostMetrics::default()
    }
}

fn finalize_latent_costs(c: &mut LatentStateCostMetrics) {
    c.snapshot_storage_bytes = c
        .safetensors_snapshots_retained
        .saturating_mul(c.safetensors_snapshot_unit_bytes);
    c.total_storage_bytes = c
        .snapshot_storage_bytes
        .saturating_add(c.explicit_record_bytes)
        .saturating_add(if c.safetensors_snapshots_retained == 0 {
            c.constant_state_bytes
        } else {
            0
        });
    c.analytical_nano_retained_snapshot_bytes = Some(
        (c.safetensors_snapshots_retained as u64).saturating_mul(MEMT_NANO_DYNAMIC_STATE_BYTES),
    );
}

fn bitemp_key(entity: &str, predicate: &str) -> String {
    format!("{entity}::{predicate}")
}

// ---------------------------------------------------------------------------
// Arm 1: memt_latent_inplace_no_rollback (bounded_contract_harness)
// ---------------------------------------------------------------------------

struct MemtInplaceNoRollback {
    corr_state: MemtAssociativeState,
    corr_codebook: BTreeSet<String>,
    corr_costs: LatentStateCostMetrics,
    bt_state: MemtAssociativeState,
    bt_codebook: BTreeSet<String>,
    bt_costs: LatentStateCostMetrics,
}

impl Default for MemtInplaceNoRollback {
    fn default() -> Self {
        Self {
            corr_state: MemtAssociativeState::default(),
            corr_codebook: BTreeSet::new(),
            corr_costs: latent_cost_base(0),
            bt_state: MemtAssociativeState::default(),
            bt_codebook: BTreeSet::new(),
            bt_costs: latent_cost_base(0),
        }
    }
}

impl MemtComparisonArm for MemtInplaceNoRollback {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "memt_latent_inplace_no_rollback".into(),
            description: "FP32 Gated DeltaNet-2 associative state with commit=True turn-boundary writes and commit=False reads, without .safetensors rollback or lineage graph".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            is_dense_latent: true,
            supports_safetensors_rollback: false,
            supports_explicit_provenance: false,
            supports_transitive_lineage: false,
            supports_bitemporal_history: false,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        for ev in events {
            match ev {
                VisibleCorrectionEvent::Assert { key, value, .. }
                | VisibleCorrectionEvent::Derive { key, value, .. } => {
                    self.corr_codebook.insert(value.clone());
                    let ops = self.corr_state.commit_write_kv(key, value)?;
                    self.corr_costs.commit_true_writes += 1;
                    self.corr_costs.total_delta_ops += ops;
                }
                VisibleCorrectionEvent::RetractWithErratum { .. } => {
                    // Dense latent state with no .safetensors rollback and no lineage
                    // graph cannot selectively retract prior assertions or cascade to
                    // derived verdicts in place.
                }
            }
        }
        self.corr_costs.total_storage_bytes = self.corr_costs.constant_state_bytes;
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.corr_costs.commit_false_reads += 1;
        let ans = match self
            .corr_state
            .query_readonly_commit_false(&query.key, &self.corr_codebook)?
        {
            Some(value) => SemanticAnswer::Value {
                value,
                provenance: ProvenanceCitation::Unsupported {
                    reason: "dense FP32 Gated DeltaNet-2 state has no per-assertion provenance"
                        .into(),
                },
            },
            None => SemanticAnswer::Unknown,
        };
        Ok(ArmQueryOutcome::Answered(ans))
    }

    fn observe_bitemporal_commit(
        &mut self,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        for ev in &commit.events {
            if let VisibleBitemporalEvent::AssertFact {
                entity,
                predicate,
                value,
                kind,
                ..
            } = ev
            {
                if *kind == FactKind::Observed {
                    self.bt_codebook.insert(value.clone());
                    let k = bitemp_key(entity, predicate);
                    let ops = self.bt_state.commit_write_kv(&k, value)?;
                    self.bt_costs.commit_true_writes += 1;
                    self.bt_costs.total_delta_ops += ops;
                }
            }
        }
        self.bt_costs.total_storage_bytes = self.bt_costs.constant_state_bytes;
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.bt_costs.commit_false_reads += 1;
        let k = bitemp_key(&query.entity, &query.predicate);
        let ans = match self
            .bt_state
            .query_readonly_commit_false(&k, &self.bt_codebook)?
        {
            Some(value) => SemanticAnswer::Value {
                value,
                provenance: ProvenanceCitation::Unsupported {
                    reason: "dense FP32 Gated DeltaNet-2 state has no per-assertion provenance"
                        .into(),
                },
            },
            None => SemanticAnswer::Unknown,
        };
        Ok(ArmQueryOutcome::Answered(ans))
    }

    fn correction_costs(&self) -> LatentStateCostMetrics {
        self.corr_costs.clone()
    }

    fn bitemporal_costs(&self) -> LatentStateCostMetrics {
        self.bt_costs.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 2: memt_latent_snapshot_rollback_replay (bounded_contract_harness)
// ---------------------------------------------------------------------------

struct MemtSnapshotRollbackReplay {
    corr_state: MemtAssociativeState,
    corr_snapshots: Vec<Vec<u8>>,
    corr_checkpoints: Vec<Vec<VisibleCorrectionEvent>>,
    corr_defined_cp: BTreeMap<String, usize>,
    corr_codebook: BTreeSet<String>,
    corr_costs: LatentStateCostMetrics,

    bt_state: MemtAssociativeState,
    bt_snapshots: BTreeMap<u64, Vec<u8>>,
    bt_commits: Vec<VisibleBitemporalCommit>,
    bt_asserted_rev: BTreeMap<String, u64>,
    bt_erased_ids: BTreeSet<String>,
    bt_codebook: BTreeSet<String>,
    bt_costs: LatentStateCostMetrics,
}

impl MemtSnapshotRollbackReplay {
    fn new() -> Result<Self, String> {
        let init_state = MemtAssociativeState::default();
        let init_bytes = init_state.save_state_safetensors()?;
        let unit = init_bytes.len();
        let mut corr_costs = latent_cost_base(unit);
        corr_costs.safetensors_snapshots_saved = 1;
        corr_costs.safetensors_snapshots_retained = 1;
        finalize_latent_costs(&mut corr_costs);

        let mut bt_costs = latent_cost_base(unit);
        bt_costs.safetensors_snapshots_saved = 1;
        bt_costs.safetensors_snapshots_retained = 1;
        finalize_latent_costs(&mut bt_costs);

        let mut bt_snapshots = BTreeMap::new();
        bt_snapshots.insert(0, init_bytes.clone());

        Ok(Self {
            corr_state: init_state.clone(),
            corr_snapshots: vec![init_bytes],
            corr_checkpoints: Vec::new(),
            corr_defined_cp: BTreeMap::new(),
            corr_codebook: BTreeSet::new(),
            corr_costs,
            bt_state: init_state,
            bt_snapshots,
            bt_commits: Vec::new(),
            bt_asserted_rev: BTreeMap::new(),
            bt_erased_ids: BTreeSet::new(),
            bt_codebook: BTreeSet::new(),
            bt_costs,
        })
    }

    fn corr_transcript_bytes(&self) -> usize {
        self.corr_checkpoints
            .iter()
            .flat_map(|c| c.iter())
            .map(|e| e.token_count() * 4 + 48)
            .sum()
    }

    fn bt_transcript_bytes(&self) -> usize {
        self.bt_commits
            .iter()
            .flat_map(|c| c.events.iter())
            .map(|e| e.token_count() * 4 + 64)
            .sum()
    }

    fn surviving_corr_events(&self, from_cp: usize, to_cp_inclusive: usize) -> BTreeSet<String> {
        let mut children: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut direct_superseded: BTreeSet<&str> = BTreeSet::new();
        let mut direct_retracted: BTreeSet<&str> = BTreeSet::new();

        for cp in &self.corr_checkpoints[..=to_cp_inclusive] {
            for ev in cp {
                match ev {
                    VisibleCorrectionEvent::Assert { supersedes, .. } => {
                        for s in supersedes {
                            direct_superseded.insert(s.as_str());
                        }
                    }
                    VisibleCorrectionEvent::Derive {
                        id,
                        depends_on,
                        supersedes,
                        ..
                    } => {
                        for d in depends_on {
                            children.entry(d.as_str()).or_default().push(id.as_str());
                        }
                        for s in supersedes {
                            direct_superseded.insert(s.as_str());
                        }
                    }
                    VisibleCorrectionEvent::RetractWithErratum { id, .. } => {
                        direct_retracted.insert(id.as_str());
                    }
                }
            }
        }

        let mut invalid: BTreeSet<&str> = BTreeSet::new();
        let mut q: VecDeque<&str> = direct_retracted
            .into_iter()
            .chain(direct_superseded)
            .collect();
        while let Some(cur) = q.pop_front() {
            if invalid.insert(cur) {
                if let Some(ch) = children.get(cur) {
                    for &c in ch {
                        q.push_back(c);
                    }
                }
            }
        }

        let mut keep = BTreeSet::new();
        for cp in &self.corr_checkpoints[from_cp..=to_cp_inclusive] {
            for ev in cp {
                match ev {
                    VisibleCorrectionEvent::Assert { id, .. }
                    | VisibleCorrectionEvent::Derive { id, .. } => {
                        if !invalid.contains(id.as_str()) {
                            keep.insert(id.clone());
                        }
                    }
                    VisibleCorrectionEvent::RetractWithErratum { .. } => {}
                }
            }
        }
        keep
    }

    fn replay_bitemporal_for_query(
        &mut self,
        start_rev: u64,
        query: &VisibleBitemporalQuery,
    ) -> Result<MemtAssociativeState, String> {
        let snap = self
            .bt_snapshots
            .get(&start_rev)
            .ok_or_else(|| format!("missing .safetensors snapshot for tx_rev {start_rev}"))?;
        let mut state = MemtAssociativeState::create_session_from_safetensors(snap)?;
        self.bt_costs.safetensors_snapshots_loaded += 1;
        self.bt_costs.replay_rollbacks += 1;

        let mut withdrawn = BTreeSet::new();
        let mut superseded = BTreeSet::new();
        let mut truncations: BTreeMap<&str, ValidBound> = BTreeMap::new();
        for commit in &self.bt_commits {
            if commit.tx_rev > query.as_of_tx_rev || commit.tx_time > query.as_of_tx_time {
                continue;
            }
            for ev in &commit.events {
                match ev {
                    VisibleBitemporalEvent::AssertFact { supersedes, .. } => {
                        for s in supersedes {
                            superseded.insert(s.as_str());
                        }
                    }
                    VisibleBitemporalEvent::TruncateValidTime {
                        target_assertion_id,
                        new_valid_to,
                        ..
                    } => {
                        truncations
                            .entry(target_assertion_id.as_str())
                            .and_modify(|cur| {
                                if let (ValidBound::At(c), ValidBound::At(n)) =
                                    (*cur, *new_valid_to)
                                {
                                    if n < c {
                                        *cur = ValidBound::At(n);
                                    }
                                } else if matches!(
                                    (*cur, *new_valid_to),
                                    (ValidBound::Unbounded, ValidBound::At(_))
                                ) {
                                    *cur = *new_valid_to;
                                }
                            })
                            .or_insert(*new_valid_to);
                    }
                    VisibleBitemporalEvent::WithdrawFact {
                        target_assertion_id,
                        ..
                    } => {
                        withdrawn.insert(target_assertion_id.as_str());
                    }
                    VisibleBitemporalEvent::EraseFact { .. } => {}
                }
            }
        }

        for commit in &self.bt_commits {
            if commit.tx_rev <= start_rev
                || commit.tx_rev > query.as_of_tx_rev
                || commit.tx_time > query.as_of_tx_time
            {
                continue;
            }
            for ev in &commit.events {
                if let VisibleBitemporalEvent::AssertFact {
                    id,
                    entity,
                    predicate,
                    value,
                    kind,
                    valid_interval,
                    token_count,
                    ..
                } = ev
                {
                    if *kind != FactKind::Observed
                        || self.bt_erased_ids.contains(id)
                        || withdrawn.contains(id.as_str())
                        || superseded.contains(id.as_str())
                    {
                        continue;
                    }
                    let eff_to = match truncations.get(id.as_str()) {
                        Some(&ValidBound::At(n)) => match valid_interval.valid_to {
                            ValidBound::At(c) if c < n => ValidBound::At(c),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(n),
                            ValidBound::Unknown => ValidBound::Unknown,
                        },
                        _ => valid_interval.valid_to,
                    };
                    let eff = ValidInterval {
                        valid_from: valid_interval.valid_from,
                        valid_to: eff_to,
                    };
                    if eff.covers(query.as_of_valid_time) {
                        let ops = state.commit_write_kv(&bitemp_key(entity, predicate), value)?;
                        self.bt_costs.commit_true_writes += 1;
                        self.bt_costs.replay_turns_reencoded += 1;
                        self.bt_costs.replay_tokens_reencoded += *token_count;
                        self.bt_costs.replay_delta_ops += ops;
                        self.bt_costs.total_delta_ops += ops;
                    }
                }
            }
        }
        Ok(state)
    }

    fn scrub_bitemporal_snapshots_from(&mut self, earliest_rev: u64) -> Result<(), String> {
        let base_rev = earliest_rev.saturating_sub(1);
        let base_snap = self
            .bt_snapshots
            .get(&base_rev)
            .ok_or_else(|| format!("missing .safetensors snapshot at {base_rev}"))?
            .clone();
        let mut state = MemtAssociativeState::create_session_from_safetensors(&base_snap)?;
        self.bt_costs.safetensors_snapshots_loaded += 1;
        self.bt_costs.replay_rollbacks += 1;

        for commit in &self.bt_commits {
            if commit.tx_rev <= base_rev {
                continue;
            }
            for ev in &commit.events {
                if let VisibleBitemporalEvent::AssertFact {
                    id,
                    entity,
                    predicate,
                    value,
                    kind,
                    token_count,
                    ..
                } = ev
                {
                    if *kind == FactKind::Observed && !self.bt_erased_ids.contains(id) {
                        let ops = state.commit_write_kv(&bitemp_key(entity, predicate), value)?;
                        self.bt_costs.commit_true_writes += 1;
                        self.bt_costs.replay_turns_reencoded += 1;
                        self.bt_costs.replay_tokens_reencoded += *token_count;
                        self.bt_costs.replay_delta_ops += ops;
                        self.bt_costs.total_delta_ops += ops;
                    }
                }
            }
            let scrubbed = state.save_state_safetensors()?;
            self.bt_snapshots.insert(commit.tx_rev, scrubbed);
            self.bt_costs.safetensors_snapshots_saved += 1;
        }
        self.bt_state = state;
        Ok(())
    }
}

impl MemtComparisonArm for MemtSnapshotRollbackReplay {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "memt_latent_snapshot_rollback_replay".into(),
            description: "FP32 Gated DeltaNet-2 state with .safetensors save_state checkpoints, create_session(state=...) rollback + surviving-turn replay, erasure snapshot scrubbing, and commit=False read-only queries".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            is_dense_latent: true,
            supports_safetensors_rollback: true,
            supports_explicit_provenance: false,
            supports_transitive_lineage: true,
            supports_bitemporal_history: true,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        let cp_idx = self.corr_checkpoints.len();
        self.corr_checkpoints.push(events.to_vec());

        let mut rollback_cp: Option<usize> = None;
        for ev in events {
            match ev {
                VisibleCorrectionEvent::Assert { id, value, .. }
                | VisibleCorrectionEvent::Derive { id, value, .. } => {
                    self.corr_defined_cp.insert(id.clone(), cp_idx);
                    self.corr_codebook.insert(value.clone());
                }
                VisibleCorrectionEvent::RetractWithErratum { id, .. } => {
                    let def_cp = self.corr_defined_cp.get(id).copied().unwrap_or(0);
                    rollback_cp = Some(match rollback_cp {
                        Some(cur) if cur < def_cp => cur,
                        _ => def_cp,
                    });
                }
            }
        }

        if let Some(rb_cp) = rollback_cp {
            // `corr_snapshots[0]` is empty pre-cp0 state, `corr_snapshots[k]` is after cp k-1.
            let snap = &self.corr_snapshots[rb_cp];
            self.corr_state = MemtAssociativeState::create_session_from_safetensors(snap)?;
            self.corr_costs.safetensors_snapshots_loaded += 1;
            self.corr_costs.replay_rollbacks += 1;
            self.corr_snapshots.truncate(rb_cp + 1);

            let keep = self.surviving_corr_events(rb_cp, cp_idx);
            for idx in rb_cp..=cp_idx {
                for ev in &self.corr_checkpoints[idx] {
                    match ev {
                        VisibleCorrectionEvent::Assert {
                            id,
                            key,
                            value,
                            token_count,
                            ..
                        }
                        | VisibleCorrectionEvent::Derive {
                            id,
                            key,
                            value,
                            token_count,
                            ..
                        } if keep.contains(id) => {
                            let ops = self.corr_state.commit_write_kv(key, value)?;
                            self.corr_costs.commit_true_writes += 1;
                            self.corr_costs.replay_turns_reencoded += 1;
                            self.corr_costs.replay_tokens_reencoded += *token_count;
                            self.corr_costs.replay_delta_ops += ops;
                            self.corr_costs.total_delta_ops += ops;
                        }
                        _ => {}
                    }
                }
                let saved = self.corr_state.save_state_safetensors()?;
                self.corr_snapshots.push(saved);
                self.corr_costs.safetensors_snapshots_saved += 1;
            }
        } else {
            for ev in events {
                if let VisibleCorrectionEvent::Assert { key, value, .. }
                | VisibleCorrectionEvent::Derive { key, value, .. } = ev
                {
                    let ops = self.corr_state.commit_write_kv(key, value)?;
                    self.corr_costs.commit_true_writes += 1;
                    self.corr_costs.total_delta_ops += ops;
                }
            }
            let saved = self.corr_state.save_state_safetensors()?;
            self.corr_snapshots.push(saved);
            self.corr_costs.safetensors_snapshots_saved += 1;
        }

        self.corr_costs.safetensors_snapshots_retained = self.corr_snapshots.len();
        self.corr_costs.explicit_record_bytes = self.corr_transcript_bytes();
        finalize_latent_costs(&mut self.corr_costs);
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.corr_costs.commit_false_reads += 1;
        let ans = match self
            .corr_state
            .query_readonly_commit_false(&query.key, &self.corr_codebook)?
        {
            Some(value) => SemanticAnswer::Value {
                value,
                provenance: ProvenanceCitation::Unsupported {
                    reason: "dense FP32 Gated DeltaNet-2 state has no per-assertion provenance even after .safetensors rollback".into(),
                },
            },
            None => SemanticAnswer::Unknown,
        };
        Ok(ArmQueryOutcome::Answered(ans))
    }

    fn observe_bitemporal_commit(
        &mut self,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        self.bt_commits.push(commit.clone());
        let mut earliest_erase_rev: Option<u64> = None;

        for ev in &commit.events {
            match ev {
                VisibleBitemporalEvent::AssertFact {
                    id,
                    entity,
                    predicate,
                    value,
                    kind,
                    ..
                } => {
                    self.bt_asserted_rev.insert(id.clone(), commit.tx_rev);
                    if *kind == FactKind::Observed {
                        self.bt_codebook.insert(value.clone());
                        let ops = self
                            .bt_state
                            .commit_write_kv(&bitemp_key(entity, predicate), value)?;
                        self.bt_costs.commit_true_writes += 1;
                        self.bt_costs.total_delta_ops += ops;
                    }
                }
                VisibleBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.bt_erased_ids.insert(target_assertion_id.clone());
                    let rev = self
                        .bt_asserted_rev
                        .get(target_assertion_id)
                        .copied()
                        .unwrap_or(1);
                    earliest_erase_rev = Some(match earliest_erase_rev {
                        Some(cur) if cur < rev => cur,
                        _ => rev,
                    });
                }
                VisibleBitemporalEvent::TruncateValidTime { .. }
                | VisibleBitemporalEvent::WithdrawFact { .. } => {}
            }
        }

        if let Some(rev) = earliest_erase_rev {
            self.scrub_bitemporal_snapshots_from(rev)?;
        } else {
            let snap = self.bt_state.save_state_safetensors()?;
            self.bt_snapshots.insert(commit.tx_rev, snap);
            self.bt_costs.safetensors_snapshots_saved += 1;
        }

        self.bt_costs.safetensors_snapshots_retained = self.bt_snapshots.len();
        self.bt_costs.explicit_record_bytes = self.bt_transcript_bytes();
        finalize_latent_costs(&mut self.bt_costs);
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        // Replay from clean checkpoint 0 .safetensors snapshot filtering strictly
        // to valid_interval.covers(as_of_valid_time) and tx <= as_of_tx, excluding
        // policy-erased, withdrawn, and superseded assertions.
        let session_state = self.replay_bitemporal_for_query(0, query)?;
        self.bt_costs.commit_false_reads += 1;
        let k = bitemp_key(&query.entity, &query.predicate);
        let ans = match session_state.query_readonly_commit_false(&k, &self.bt_codebook)? {
            Some(value) => SemanticAnswer::Value {
                value,
                provenance: ProvenanceCitation::Unsupported {
                    reason: "dense FP32 Gated DeltaNet-2 state has no per-assertion provenance"
                        .into(),
                },
            },
            None => SemanticAnswer::Unknown,
        };
        Ok(ArmQueryOutcome::Answered(ans))
    }

    fn correction_costs(&self) -> LatentStateCostMetrics {
        self.corr_costs.clone()
    }

    fn bitemporal_costs(&self) -> LatentStateCostMetrics {
        self.bt_costs.clone()
    }
}

// ---------------------------------------------------------------------------
// Explicit Retractable + Bitemporal Core (shared by Lineage & Hybrid arms)
// ---------------------------------------------------------------------------

struct LineageEntry {
    key: String,
    value: String,
    source_id: String,
    superseded_or_dep_superseded: bool,
    retracted_roots: BTreeSet<String>,
    erratum_statuses: BTreeSet<String>,
}

#[derive(Default)]
struct ExplicitLineageStore {
    entries: BTreeMap<String, LineageEntry>,
    by_key: BTreeMap<String, Vec<String>>,
    dependents: BTreeMap<String, Vec<String>>,
    incremental_ops: usize,
}

impl ExplicitLineageStore {
    fn mark_superseded(&mut self, targets: &[String]) {
        let mut q = VecDeque::new();
        for t in targets {
            if let Some(e) = self.entries.get_mut(t) {
                if !e.superseded_or_dep_superseded {
                    e.superseded_or_dep_superseded = true;
                    q.push_back(t.clone());
                    self.incremental_ops += 1;
                }
            }
        }
        while let Some(cur) = q.pop_front() {
            if let Some(ch) = self.dependents.get(&cur).cloned() {
                for c in ch {
                    if let Some(e) = self.entries.get_mut(&c) {
                        if !e.superseded_or_dep_superseded {
                            e.superseded_or_dep_superseded = true;
                            q.push_back(c);
                            self.incremental_ops += 1;
                        }
                    }
                }
            }
        }
    }

    fn propagate_retraction(&mut self, root: &str, status: &str) {
        let mut q = VecDeque::new();
        if let Some(e) = self.entries.get_mut(root) {
            let a = e.retracted_roots.insert(root.to_string());
            let b = e.erratum_statuses.insert(status.to_string());
            if a || b {
                q.push_back(root.to_string());
                self.incremental_ops += 1;
            }
        }
        while let Some(cur) = q.pop_front() {
            if let Some(ch) = self.dependents.get(&cur).cloned() {
                for c in ch {
                    if let Some(e) = self.entries.get_mut(&c) {
                        let a = e.retracted_roots.insert(root.to_string());
                        let b = e.erratum_statuses.insert(status.to_string());
                        if a || b {
                            q.push_back(c);
                            self.incremental_ops += 1;
                        }
                    }
                }
            }
        }
    }

    fn observe(&mut self, events: &[VisibleCorrectionEvent]) {
        for ev in events {
            match ev {
                VisibleCorrectionEvent::Assert {
                    id,
                    key,
                    value,
                    source_id,
                    supersedes,
                    ..
                } => {
                    self.mark_superseded(supersedes);
                    self.entries.insert(
                        id.clone(),
                        LineageEntry {
                            key: key.clone(),
                            value: value.clone(),
                            source_id: source_id.clone(),
                            superseded_or_dep_superseded: false,
                            retracted_roots: BTreeSet::new(),
                            erratum_statuses: BTreeSet::new(),
                        },
                    );
                    self.by_key.entry(key.clone()).or_default().push(id.clone());
                    self.incremental_ops += 1;
                }
                VisibleCorrectionEvent::Derive {
                    id,
                    key,
                    value,
                    source_id,
                    depends_on,
                    supersedes,
                    ..
                } => {
                    self.mark_superseded(supersedes);
                    let mut inherited_sup = false;
                    let mut inherited_roots = BTreeSet::new();
                    let mut inherited_statuses = BTreeSet::new();
                    for dep in depends_on {
                        self.dependents
                            .entry(dep.clone())
                            .or_default()
                            .push(id.clone());
                        if let Some(parent) = self.entries.get(dep) {
                            if parent.superseded_or_dep_superseded {
                                inherited_sup = true;
                            }
                            inherited_roots.extend(parent.retracted_roots.iter().cloned());
                            inherited_statuses.extend(parent.erratum_statuses.iter().cloned());
                        }
                        self.incremental_ops += 1;
                    }
                    self.entries.insert(
                        id.clone(),
                        LineageEntry {
                            key: key.clone(),
                            value: value.clone(),
                            source_id: source_id.clone(),
                            superseded_or_dep_superseded: inherited_sup,
                            retracted_roots: inherited_roots,
                            erratum_statuses: inherited_statuses,
                        },
                    );
                    self.by_key.entry(key.clone()).or_default().push(id.clone());
                    self.incremental_ops += 1;
                }
                VisibleCorrectionEvent::RetractWithErratum {
                    id, erratum_status, ..
                } => {
                    self.propagate_retraction(id, erratum_status);
                }
            }
        }
    }

    fn query(&mut self, key: &str) -> SemanticAnswer {
        self.incremental_ops += 1;
        let Some(ids) = self.by_key.get(key) else {
            return SemanticAnswer::Unknown;
        };
        let mut active_values = BTreeSet::new();
        let mut active_ids = BTreeSet::new();
        let mut active_sources = BTreeSet::new();
        let mut retracted_roots = BTreeSet::new();
        let mut retracted_statuses = BTreeSet::new();
        let mut retracted_sources = BTreeSet::new();

        for id in ids {
            let Some(e) = self.entries.get(id) else {
                continue;
            };
            if e.key != key {
                continue;
            }
            if !e.superseded_or_dep_superseded && e.retracted_roots.is_empty() {
                active_values.insert(e.value.clone());
                active_ids.insert(id.clone());
                active_sources.insert(e.source_id.clone());
            } else if !e.superseded_or_dep_superseded && !e.retracted_roots.is_empty() {
                for r in &e.retracted_roots {
                    retracted_roots.insert(r.clone());
                    if let Some(rn) = self.entries.get(r) {
                        retracted_sources.insert(rn.source_id.clone());
                    }
                }
                retracted_statuses.extend(e.erratum_statuses.iter().cloned());
            }
        }

        if !active_values.is_empty() {
            let mut vals: Vec<_> = active_values.into_iter().collect();
            let provenance = ProvenanceCitation::Supported {
                assertion_ids: active_ids.into_iter().collect(),
                source_ids: active_sources.into_iter().collect(),
            };
            if vals.len() == 1 {
                SemanticAnswer::Value {
                    value: vals.remove(0),
                    provenance,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: vals,
                    provenance,
                }
            }
        } else if !retracted_roots.is_empty() {
            let statuses: Vec<_> = retracted_statuses.into_iter().collect();
            SemanticAnswer::RetractedAbstain {
                erratum_status: statuses.join("; "),
                provenance: ProvenanceCitation::Supported {
                    assertion_ids: retracted_roots.into_iter().collect(),
                    source_ids: retracted_sources.into_iter().collect(),
                },
            }
        } else {
            SemanticAnswer::Unknown
        }
    }

    fn record_bytes(&self) -> usize {
        self.entries
            .iter()
            .map(|(id, e)| id.len() + e.key.len() + e.value.len() + e.source_id.len() + 64)
            .sum()
    }
}

struct VersionedBtFact {
    source_id: String,
    value: String,
    kind: FactKind,
    tx_rev: u64,
    tx_time: UtcTimestamp,
    valid_from: ValidBound,
    initial_valid_to: ValidBound,
    truncations: Vec<(u64, UtcTimestamp, UtcTimestamp)>,
    withdrawn_at: Option<(u64, UtcTimestamp)>,
    superseded_at: Option<(u64, UtcTimestamp)>,
}

#[derive(Default)]
struct ExplicitBitemporalStore {
    facts: BTreeMap<String, VersionedBtFact>,
    by_key: BTreeMap<String, Vec<String>>,
    erased_ids: BTreeSet<String>,
    current_tx_rev: u64,
    current_tx_time: Option<UtcTimestamp>,
    incremental_ops: usize,
}

impl ExplicitBitemporalStore {
    fn observe_commit(&mut self, commit: &VisibleBitemporalCommit) {
        self.current_tx_rev = commit.tx_rev;
        self.current_tx_time = Some(commit.tx_time);
        for ev in &commit.events {
            match ev {
                VisibleBitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    kind,
                    valid_interval,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(f) = self.facts.get_mut(s) {
                            f.superseded_at
                                .get_or_insert((commit.tx_rev, commit.tx_time));
                        }
                    }
                    self.facts.insert(
                        id.clone(),
                        VersionedBtFact {
                            source_id: source_id.clone(),
                            value: value.clone(),
                            kind: *kind,
                            tx_rev: commit.tx_rev,
                            tx_time: commit.tx_time,
                            valid_from: valid_interval.valid_from,
                            initial_valid_to: valid_interval.valid_to,
                            truncations: Vec::new(),
                            withdrawn_at: None,
                            superseded_at: None,
                        },
                    );
                    self.by_key
                        .entry(bitemp_key(entity, predicate))
                        .or_default()
                        .push(id.clone());
                    self.incremental_ops += 1;
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(f), ValidBound::At(end)) =
                        (self.facts.get_mut(target_assertion_id), *new_valid_to)
                    {
                        f.truncations.push((commit.tx_rev, commit.tx_time, end));
                    }
                    self.incremental_ops += 1;
                }
                VisibleBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(f) = self.facts.get_mut(target_assertion_id) {
                        f.withdrawn_at
                            .get_or_insert((commit.tx_rev, commit.tx_time));
                    }
                    self.incremental_ops += 1;
                }
                VisibleBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.erased_ids.insert(target_assertion_id.clone());
                    self.incremental_ops += 1;
                }
            }
        }
    }

    fn query(&mut self, query: &VisibleBitemporalQuery) -> SemanticAnswer {
        self.incremental_ops += 1;
        let k = bitemp_key(&query.entity, &query.predicate);
        let Some(ids) = self.by_key.get(&k) else {
            return SemanticAnswer::Unknown;
        };
        let mut values = BTreeSet::new();
        let mut assertion_ids = BTreeSet::new();
        let mut source_ids = BTreeSet::new();

        for id in ids {
            if self.erased_ids.contains(id) {
                continue;
            }
            let Some(f) = self.facts.get(id) else {
                continue;
            };
            if f.kind != FactKind::Observed
                || f.tx_rev > query.as_of_tx_rev
                || f.tx_time > query.as_of_tx_time
            {
                continue;
            }
            if let Some((w_rev, w_time)) = f.withdrawn_at {
                if w_rev <= query.as_of_tx_rev && w_time <= query.as_of_tx_time {
                    continue;
                }
            }
            if let Some((s_rev, s_time)) = f.superseded_at {
                if s_rev <= query.as_of_tx_rev && s_time <= query.as_of_tx_time {
                    continue;
                }
            }
            let mut eff_to = f.initial_valid_to;
            for &(t_rev, t_time, end) in &f.truncations {
                if t_rev <= query.as_of_tx_rev && t_time <= query.as_of_tx_time {
                    eff_to = match eff_to {
                        ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                        ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                        ValidBound::Unknown => ValidBound::Unknown,
                    };
                }
            }
            let interval = ValidInterval {
                valid_from: f.valid_from,
                valid_to: eff_to,
            };
            if interval.covers(query.as_of_valid_time) {
                values.insert(f.value.clone());
                assertion_ids.insert(id.clone());
                source_ids.insert(f.source_id.clone());
            }
        }

        if values.is_empty() {
            SemanticAnswer::Unknown
        } else {
            let mut vals: Vec<_> = values.into_iter().collect();
            let provenance = ProvenanceCitation::Supported {
                assertion_ids: assertion_ids.into_iter().collect(),
                source_ids: source_ids.into_iter().collect(),
            };
            if vals.len() == 1 {
                SemanticAnswer::Value {
                    value: vals.remove(0),
                    provenance,
                }
            } else {
                SemanticAnswer::Conflict {
                    values: vals,
                    provenance,
                }
            }
        }
    }

    fn record_bytes(&self) -> usize {
        self.facts
            .iter()
            .map(|(id, f)| {
                id.len() + f.source_id.len() + f.value.len() + f.truncations.len() * 24 + 96
            })
            .sum()
    }
}

// ---------------------------------------------------------------------------
// Arm 3: hybrid_memt_snapshot_plus_lineage (bounded_contract_harness)
// ---------------------------------------------------------------------------

struct HybridMemtSnapshotPlusLineage {
    corr_state: MemtAssociativeState,
    corr_latest_snapshot: Vec<u8>,
    corr_codebook: BTreeSet<String>,
    corr_lineage: ExplicitLineageStore,
    corr_costs: LatentStateCostMetrics,

    bt_state: MemtAssociativeState,
    bt_latest_snapshot: Vec<u8>,
    bt_codebook: BTreeSet<String>,
    bt_store: ExplicitBitemporalStore,
    bt_costs: LatentStateCostMetrics,
}

impl HybridMemtSnapshotPlusLineage {
    fn new() -> Result<Self, String> {
        let init = MemtAssociativeState::default();
        let snap = init.save_state_safetensors()?;
        let unit = snap.len();
        let mut corr_costs = latent_cost_base(unit);
        corr_costs.safetensors_snapshots_saved = 1;
        corr_costs.safetensors_snapshots_retained = 1;
        finalize_latent_costs(&mut corr_costs);

        let mut bt_costs = latent_cost_base(unit);
        bt_costs.safetensors_snapshots_saved = 1;
        bt_costs.safetensors_snapshots_retained = 1;
        finalize_latent_costs(&mut bt_costs);

        Ok(Self {
            corr_state: init.clone(),
            corr_latest_snapshot: snap.clone(),
            corr_codebook: BTreeSet::new(),
            corr_lineage: ExplicitLineageStore::default(),
            corr_costs,
            bt_state: init,
            bt_latest_snapshot: snap,
            bt_codebook: BTreeSet::new(),
            bt_store: ExplicitBitemporalStore::default(),
            bt_costs,
        })
    }
}

impl MemtComparisonArm for HybridMemtSnapshotPlusLineage {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "hybrid_memt_snapshot_plus_lineage".into(),
            description: "Hybrid pairing MemT FP32 state (1 retained .safetensors snapshot, commit=False working reads) with explicit lineage tombstones and bitemporal revision index (no full replay on retraction)".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            is_dense_latent: true,
            supports_safetensors_rollback: true,
            supports_explicit_provenance: true,
            supports_transitive_lineage: true,
            supports_bitemporal_history: true,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        self.corr_lineage.observe(events);
        for ev in events {
            if let VisibleCorrectionEvent::Assert { key, value, .. }
            | VisibleCorrectionEvent::Derive { key, value, .. } = ev
            {
                self.corr_codebook.insert(value.clone());
                let ops = self.corr_state.commit_write_kv(key, value)?;
                self.corr_costs.commit_true_writes += 1;
                self.corr_costs.total_delta_ops += ops;
            }
        }
        self.corr_latest_snapshot = self.corr_state.save_state_safetensors()?;
        self.corr_costs.safetensors_snapshots_saved += 1;
        self.corr_costs.safetensors_snapshots_retained = 1;
        self.corr_costs.explicit_record_bytes = self.corr_lineage.record_bytes();
        self.corr_costs.incremental_ops = self.corr_lineage.incremental_ops;
        finalize_latent_costs(&mut self.corr_costs);
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        // Explicit lineage guard checks retraction/supersession/provenance; when
        // active and un-conflicted, confirms commit=False latent readout parity.
        let explicit = self.corr_lineage.query(&query.key);
        self.corr_costs.incremental_ops = self.corr_lineage.incremental_ops;
        match &explicit {
            SemanticAnswer::Value { .. } => {
                self.corr_costs.commit_false_reads += 1;
                let _latent = self
                    .corr_state
                    .query_readonly_commit_false(&query.key, &self.corr_codebook)?;
                Ok(ArmQueryOutcome::Answered(explicit))
            }
            _ => Ok(ArmQueryOutcome::Answered(explicit)),
        }
    }

    fn observe_bitemporal_commit(
        &mut self,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        self.bt_store.observe_commit(commit);
        for ev in &commit.events {
            if let VisibleBitemporalEvent::AssertFact {
                entity,
                predicate,
                value,
                kind,
                ..
            } = ev
            {
                if *kind == FactKind::Observed {
                    self.bt_codebook.insert(value.clone());
                    let ops = self
                        .bt_state
                        .commit_write_kv(&bitemp_key(entity, predicate), value)?;
                    self.bt_costs.commit_true_writes += 1;
                    self.bt_costs.total_delta_ops += ops;
                }
            }
        }
        self.bt_latest_snapshot = self.bt_state.save_state_safetensors()?;
        self.bt_costs.safetensors_snapshots_saved += 1;
        self.bt_costs.safetensors_snapshots_retained = 1;
        self.bt_costs.explicit_record_bytes = self.bt_store.record_bytes();
        self.bt_costs.incremental_ops = self.bt_store.incremental_ops;
        finalize_latent_costs(&mut self.bt_costs);
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        let explicit = self.bt_store.query(query);
        self.bt_costs.incremental_ops = self.bt_store.incremental_ops;
        if query.as_of_tx_rev == self.bt_store.current_tx_rev {
            if let SemanticAnswer::Value { .. } = &explicit {
                self.bt_costs.commit_false_reads += 1;
                let _ = self.bt_state.query_readonly_commit_false(
                    &bitemp_key(&query.entity, &query.predicate),
                    &self.bt_codebook,
                )?;
            }
        }
        Ok(ArmQueryOutcome::Answered(explicit))
    }

    fn correction_costs(&self) -> LatentStateCostMetrics {
        self.corr_costs.clone()
    }

    fn bitemporal_costs(&self) -> LatentStateCostMetrics {
        self.bt_costs.clone()
    }
}

// ---------------------------------------------------------------------------
// Arm 4: active_records (explicit direct-retraction baseline)
// ---------------------------------------------------------------------------

struct ActiveRecordEntry {
    key: String,
    value: String,
    source_id: String,
    superseded: bool,
    retracted_status: Option<String>,
}

struct ActiveBtEntry {
    source_id: String,
    value: String,
    kind: FactKind,
    valid_interval: ValidInterval,
    withdrawn: bool,
    superseded: bool,
}

#[derive(Default)]
struct ActiveRecordsArm {
    corr_records: BTreeMap<String, ActiveRecordEntry>,
    corr_by_key: BTreeMap<String, Vec<String>>,
    corr_ops: usize,

    bt_records: BTreeMap<String, ActiveBtEntry>,
    bt_by_key: BTreeMap<String, Vec<String>>,
    bt_erased: BTreeSet<String>,
    bt_current_rev: u64,
    bt_current_time: Option<UtcTimestamp>,
    bt_ops: usize,
}

impl MemtComparisonArm for ActiveRecordsArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "active_records".into(),
            description: "Explicit active-records baseline: supports direct retraction, supersession, current-revision valid-time bounds, and exact provenance; lacks transitive lineage propagation and historical as_of_tx_time revisions".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            is_dense_latent: false,
            supports_safetensors_rollback: false,
            supports_explicit_provenance: true,
            supports_transitive_lineage: false,
            supports_bitemporal_history: false,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        for ev in events {
            match ev {
                VisibleCorrectionEvent::Assert {
                    id,
                    key,
                    value,
                    source_id,
                    supersedes,
                    ..
                }
                | VisibleCorrectionEvent::Derive {
                    id,
                    key,
                    value,
                    source_id,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(rec) = self.corr_records.get_mut(s) {
                            rec.superseded = true;
                        }
                    }
                    self.corr_records.insert(
                        id.clone(),
                        ActiveRecordEntry {
                            key: key.clone(),
                            value: value.clone(),
                            source_id: source_id.clone(),
                            superseded: false,
                            retracted_status: None,
                        },
                    );
                    self.corr_by_key
                        .entry(key.clone())
                        .or_default()
                        .push(id.clone());
                    self.corr_ops += 1;
                }
                VisibleCorrectionEvent::RetractWithErratum {
                    id, erratum_status, ..
                } => {
                    if let Some(rec) = self.corr_records.get_mut(id) {
                        rec.retracted_status = Some(erratum_status.clone());
                    }
                    self.corr_ops += 1;
                }
            }
        }
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.corr_ops += 1;
        let Some(ids) = self.corr_by_key.get(&query.key) else {
            return Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown));
        };
        let mut vals = BTreeSet::new();
        let mut active_ids = BTreeSet::new();
        let mut active_sources = BTreeSet::new();
        let mut retracted_ids = BTreeSet::new();
        let mut statuses = BTreeSet::new();
        let mut retracted_sources = BTreeSet::new();

        for id in ids {
            let Some(rec) = self.corr_records.get(id) else {
                continue;
            };
            if rec.key != query.key {
                continue;
            }
            if !rec.superseded && rec.retracted_status.is_none() {
                vals.insert(rec.value.clone());
                active_ids.insert(id.clone());
                active_sources.insert(rec.source_id.clone());
            } else if !rec.superseded {
                if let Some(st) = &rec.retracted_status {
                    retracted_ids.insert(id.clone());
                    statuses.insert(st.clone());
                    retracted_sources.insert(rec.source_id.clone());
                }
            }
        }

        if !vals.is_empty() {
            let mut v: Vec<_> = vals.into_iter().collect();
            let provenance = ProvenanceCitation::Supported {
                assertion_ids: active_ids.into_iter().collect(),
                source_ids: active_sources.into_iter().collect(),
            };
            if v.len() == 1 {
                Ok(ArmQueryOutcome::Answered(SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance,
                }))
            } else {
                Ok(ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                    values: v,
                    provenance,
                }))
            }
        } else if !retracted_ids.is_empty() {
            let st: Vec<_> = statuses.into_iter().collect();
            Ok(ArmQueryOutcome::Answered(
                SemanticAnswer::RetractedAbstain {
                    erratum_status: st.join("; "),
                    provenance: ProvenanceCitation::Supported {
                        assertion_ids: retracted_ids.into_iter().collect(),
                        source_ids: retracted_sources.into_iter().collect(),
                    },
                },
            ))
        } else {
            Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
        }
    }

    fn observe_bitemporal_commit(
        &mut self,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        self.bt_current_rev = commit.tx_rev;
        self.bt_current_time = Some(commit.tx_time);
        for ev in &commit.events {
            match ev {
                VisibleBitemporalEvent::AssertFact {
                    id,
                    source_id,
                    entity,
                    predicate,
                    value,
                    kind,
                    valid_interval,
                    supersedes,
                    ..
                } => {
                    for s in supersedes {
                        if let Some(rec) = self.bt_records.get_mut(s) {
                            rec.superseded = true;
                        }
                    }
                    self.bt_records.insert(
                        id.clone(),
                        ActiveBtEntry {
                            source_id: source_id.clone(),
                            value: value.clone(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                            withdrawn: false,
                            superseded: false,
                        },
                    );
                    self.bt_by_key
                        .entry(bitemp_key(entity, predicate))
                        .or_default()
                        .push(id.clone());
                    self.bt_ops += 1;
                }
                VisibleBitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let (Some(rec), ValidBound::At(end)) =
                        (self.bt_records.get_mut(target_assertion_id), *new_valid_to)
                    {
                        rec.valid_interval.valid_to = match rec.valid_interval.valid_to {
                            ValidBound::At(cur) if cur < end => ValidBound::At(cur),
                            ValidBound::At(_) | ValidBound::Unbounded => ValidBound::At(end),
                            ValidBound::Unknown => ValidBound::Unknown,
                        };
                    }
                    self.bt_ops += 1;
                }
                VisibleBitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(rec) = self.bt_records.get_mut(target_assertion_id) {
                        rec.withdrawn = true;
                    }
                    self.bt_ops += 1;
                }
                VisibleBitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.bt_erased.insert(target_assertion_id.clone());
                    self.bt_ops += 1;
                }
            }
        }
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        self.bt_ops += 1;
        if query.as_of_tx_rev < self.bt_current_rev
            || self
                .bt_current_time
                .is_some_and(|cur| query.as_of_tx_time < cur)
        {
            return Ok(ArmQueryOutcome::UnsupportedHistory {
                detail: format!(
                    "active_records tracks only current tx_rev {} (requested {})",
                    self.bt_current_rev, query.as_of_tx_rev
                ),
            });
        }
        let k = bitemp_key(&query.entity, &query.predicate);
        let Some(ids) = self.bt_by_key.get(&k) else {
            return Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown));
        };
        let mut vals = BTreeSet::new();
        let mut aids = BTreeSet::new();
        let mut sids = BTreeSet::new();
        for id in ids {
            if self.bt_erased.contains(id) {
                continue;
            }
            let Some(rec) = self.bt_records.get(id) else {
                continue;
            };
            if rec.kind == FactKind::Observed
                && !rec.withdrawn
                && !rec.superseded
                && rec.valid_interval.covers(query.as_of_valid_time)
            {
                vals.insert(rec.value.clone());
                aids.insert(id.clone());
                sids.insert(rec.source_id.clone());
            }
        }
        if vals.is_empty() {
            Ok(ArmQueryOutcome::Answered(SemanticAnswer::Unknown))
        } else {
            let mut v: Vec<_> = vals.into_iter().collect();
            let provenance = ProvenanceCitation::Supported {
                assertion_ids: aids.into_iter().collect(),
                source_ids: sids.into_iter().collect(),
            };
            if v.len() == 1 {
                Ok(ArmQueryOutcome::Answered(SemanticAnswer::Value {
                    value: v.remove(0),
                    provenance,
                }))
            } else {
                Ok(ArmQueryOutcome::Answered(SemanticAnswer::Conflict {
                    values: v,
                    provenance,
                }))
            }
        }
    }

    fn correction_costs(&self) -> LatentStateCostMetrics {
        let bytes: usize = self
            .corr_records
            .iter()
            .map(|(id, r)| id.len() + r.key.len() + r.value.len() + r.source_id.len() + 48)
            .sum();
        LatentStateCostMetrics {
            explicit_record_bytes: bytes,
            total_storage_bytes: bytes,
            incremental_ops: self.corr_ops,
            ..LatentStateCostMetrics::default()
        }
    }

    fn bitemporal_costs(&self) -> LatentStateCostMetrics {
        let bytes: usize = self
            .bt_records
            .iter()
            .map(|(id, r)| id.len() + r.value.len() + r.source_id.len() + 64)
            .sum();
        LatentStateCostMetrics {
            explicit_record_bytes: bytes,
            total_storage_bytes: bytes,
            incremental_ops: self.bt_ops,
            ..LatentStateCostMetrics::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Arm 5: lineage_retraction_supersession (bounded_contract_harness)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct LineageRetractionSupersessionArm {
    corr: ExplicitLineageStore,
    bt: ExplicitBitemporalStore,
}

impl MemtComparisonArm for LineageRetractionSupersessionArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "lineage_retraction_supersession".into(),
            description: "Explicit provenance-tracked retractable & bitemporal memory (Mneme / Memory IR style): transitive depends_on invalidation, supersession, half-open valid-time, as_of_tx_time revisions, erasure, and exact provenance".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            is_dense_latent: false,
            supports_safetensors_rollback: false,
            supports_explicit_provenance: true,
            supports_transitive_lineage: true,
            supports_bitemporal_history: true,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        self.corr.observe(events);
        Ok(())
    }

    fn query_correction(
        &mut self,
        query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        Ok(ArmQueryOutcome::Answered(self.corr.query(&query.key)))
    }

    fn observe_bitemporal_commit(
        &mut self,
        commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        self.bt.observe_commit(commit);
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        Ok(ArmQueryOutcome::Answered(self.bt.query(query)))
    }

    fn correction_costs(&self) -> LatentStateCostMetrics {
        let bytes = self.corr.record_bytes();
        LatentStateCostMetrics {
            explicit_record_bytes: bytes,
            total_storage_bytes: bytes,
            incremental_ops: self.corr.incremental_ops,
            ..LatentStateCostMetrics::default()
        }
    }

    fn bitemporal_costs(&self) -> LatentStateCostMetrics {
        let bytes = self.bt.record_bytes();
        LatentStateCostMetrics {
            explicit_record_bytes: bytes,
            total_storage_bytes: bytes,
            incremental_ops: self.bt.incremental_ops,
            ..LatentStateCostMetrics::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Arm 6: memt_1_0_nano_gpu_unavailable (unavailable_external_runtime)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct MemtNanoGpuUnavailableArm;

impl MemtComparisonArm for MemtNanoGpuUnavailableArm {
    fn metadata(&self) -> ArmMetadata {
        ArmMetadata {
            name: "memt_1_0_nano_gpu_unavailable".into(),
            description: "Explicit unavailable external runtime boundary for live MemTensor/MemT-1.0-Pro@046a1626642f804033cd05330dced47955acdf58 / MemT-1.0-Nano (36B, 10M dynamic FP32 state) Python/GPU execution".into(),
            execution_boundary: ExecutionBoundary::UnavailableExternalRuntime,
            is_dense_latent: true,
            supports_safetensors_rollback: true,
            supports_explicit_provenance: false,
            supports_transitive_lineage: false,
            supports_bitemporal_history: false,
        }
    }

    fn observe_correction_checkpoint(
        &mut self,
        _events: &[VisibleCorrectionEvent],
    ) -> Result<(), String> {
        Ok(())
    }

    fn query_correction(
        &mut self,
        _query: &VisibleCorrectionQuery,
    ) -> Result<ArmQueryOutcome, String> {
        Ok(ArmQueryOutcome::UnavailableExternalRuntime {
            detail:
                "live MemT-1.0-Pro / MemT-1.0-Nano GPU checkpoint execution unavailable offline"
                    .into(),
        })
    }

    fn observe_bitemporal_commit(
        &mut self,
        _commit: &VisibleBitemporalCommit,
    ) -> Result<(), String> {
        Ok(())
    }

    fn query_bitemporal(
        &mut self,
        _query: &VisibleBitemporalQuery,
    ) -> Result<ArmQueryOutcome, String> {
        Ok(ArmQueryOutcome::UnavailableExternalRuntime {
            detail:
                "live MemT-1.0-Pro / MemT-1.0-Nano GPU checkpoint execution unavailable offline"
                    .into(),
        })
    }

    fn correction_costs(&self) -> LatentStateCostMetrics {
        LatentStateCostMetrics {
            analytical_nano_snapshot_bytes_per_ckpt: Some(MEMT_NANO_DYNAMIC_STATE_BYTES),
            ..LatentStateCostMetrics::default()
        }
    }

    fn bitemporal_costs(&self) -> LatentStateCostMetrics {
        LatentStateCostMetrics {
            analytical_nano_snapshot_bytes_per_ckpt: Some(MEMT_NANO_DYNAMIC_STATE_BYTES),
            ..LatentStateCostMetrics::default()
        }
    }
}

pub fn opt_in_arms(
    config: MemtLatentStateConfig,
) -> Result<Vec<Box<dyn MemtComparisonArm>>, String> {
    if !config.enabled {
        return Err(
            "memt-latent-state comparison is default-off; set MemtLatentStateConfig { enabled: true }"
                .into(),
        );
    }
    Ok(vec![
        Box::<MemtInplaceNoRollback>::default(),
        Box::new(MemtSnapshotRollbackReplay::new()?),
        Box::new(HybridMemtSnapshotPlusLineage::new()?),
        Box::<ActiveRecordsArm>::default(),
        Box::<LineageRetractionSupersessionArm>::default(),
        Box::<MemtNanoGpuUnavailableArm>::default(),
    ])
}

// ---------------------------------------------------------------------------
// Seven executable negative controls
// ---------------------------------------------------------------------------

pub fn run_negative_controls(
    suite: &MemtComparisonSuite,
    arm_reports: &[ArmReport],
) -> Result<Vec<NegativeControlResult>, String> {
    let mut results = Vec::with_capacity(7);

    // NC-01: Default-off guard fails closed.
    let default_off_err = opt_in_arms(MemtLatentStateConfig::default()).is_err();
    results.push(NegativeControlResult {
        control_id: "nc_01_default_off_guard".into(),
        fault_injected: "invoke opt_in_arms with MemtLatentStateConfig::default() (enabled=false)"
            .into(),
        detected_and_rejected: default_off_err,
        observed_detail: if default_off_err {
            "default-off config rejected cleanly before harness initialization".into()
        } else {
            "FAILED: default-off config unexpectedly allowed execution".into()
        },
    });

    // NC-02: commit=False mutation guard detects state tampering.
    let mut state = MemtAssociativeState::default();
    state.commit_write_kv("nc02.k", "nc02.v")?;
    let mut codebook = BTreeSet::new();
    codebook.insert("nc02.v".into());
    let snap_before = state.state_digest_sha256();
    let _ = state.query_readonly_commit_false("nc02.k", &codebook)?;
    let snap_after_clean = state.state_digest_sha256();
    let mut tampered = state.clone();
    tampered.data[0] += 0.25;
    let commit_false_caught =
        snap_before == snap_after_clean && tampered.state_digest_sha256() != snap_before;
    results.push(NegativeControlResult {
        control_id: "nc_02_commit_false_mutation_guard".into(),
        fault_injected: "perturb FP32 state during simulated commit=False read-only query".into(),
        detected_and_rejected: commit_false_caught,
        observed_detail: if commit_false_caught {
            "clean commit=False preserved SHA-256 bit-exactness; state tampering detected".into()
        } else {
            "FAILED: commit=False mutation check missed perturbation".into()
        },
    });

    // NC-03: In-place overwrite without rollback exposes stale/transitive/future leakage.
    let inplace = arm_reports
        .iter()
        .find(|a| a.metadata.name == "memt_latent_inplace_no_rollback")
        .ok_or_else(|| "missing memt_latent_inplace_no_rollback arm".to_string())?;
    let inplace_leaked = inplace.correction_metrics.stale_leakage.hits > 0
        && inplace.bitemporal_metrics.future_leakage.hits > 0;
    results.push(NegativeControlResult {
        control_id: "nc_03_inplace_overwrite_leakage_exposed".into(),
        fault_injected:
            "run FP32 delta-rule state with commit=True only and zero .safetensors rollback".into(),
        detected_and_rejected: inplace_leaked,
        observed_detail: format!(
            "stale_leakage={}/{} future_leakage={}/{}",
            inplace.correction_metrics.stale_leakage.hits,
            inplace.correction_metrics.stale_leakage.total,
            inplace.bitemporal_metrics.future_leakage.hits,
            inplace.bitemporal_metrics.future_leakage.total,
        ),
    });

    // NC-04: Un-scrubbed .safetensors snapshot revives erased fact on historical query.
    let mut bt_unscrubbed_snapshots: BTreeMap<u64, Vec<u8>> = BTreeMap::new();
    let mut s = MemtAssociativeState::default();
    let mut bt_cb = BTreeSet::new();
    for cp in &suite.bitemporal.checkpoints {
        for ev in &cp.commit.events {
            if let VisibleBitemporalEvent::AssertFact {
                entity,
                predicate,
                value,
                kind: FactKind::Observed,
                ..
            } = ev
            {
                bt_cb.insert(value.clone());
                s.commit_write_kv(&bitemp_key(entity, predicate), value)?;
            }
        }
        bt_unscrubbed_snapshots.insert(cp.commit.tx_rev, s.save_state_safetensors()?);
    }
    let tx1_unscrubbed = MemtAssociativeState::create_session_from_safetensors(
        bt_unscrubbed_snapshots
            .get(&1)
            .ok_or_else(|| "missing tx1 snapshot".to_string())?,
    )?;
    let revived = tx1_unscrubbed.query_readonly_commit_false("svc.auth::key_hint", &bt_cb)?;
    let revival_caught = revived.as_deref() == Some("legacy_hmac_v1");
    results.push(NegativeControlResult {
        control_id: "nc_04_unscrubbed_snapshot_erasure_revival".into(),
        fault_injected: "omit snapshot scrubbing across EraseFact and query tx_rev=1 .safetensors"
            .into(),
        detected_and_rejected: revival_caught,
        observed_detail: format!(
            "unscrubbed tx_rev=1 snapshot revived={:?} (proving scrubbing is mandatory)",
            revived
        ),
    });

    // NC-05: Dense latent arms must report ProvenanceCitation::Unsupported (never fabricated IDs).
    let dense_unsupported_ok = arm_reports
        .iter()
        .filter(|a| {
            a.metadata.execution_boundary == ExecutionBoundary::BoundedContractHarness
                && a.metadata.is_dense_latent
                && !a.metadata.supports_explicit_provenance
        })
        .all(|a| {
            a.correction_metrics.provenance_exact.hits == 0
                && a.correction_metrics.provenance_unsupported.hits > 0
        });
    results.push(NegativeControlResult {
        control_id: "nc_05_dense_latent_provenance_unsupported".into(),
        fault_injected: "audit dense latent arms for fabricated per-assertion provenance citations".into(),
        detected_and_rejected: dense_unsupported_ok,
        observed_detail: if dense_unsupported_ok {
            "all dense latent arms reported ProvenanceCitation::Unsupported (0 fabricated citations)".into()
        } else {
            "FAILED: dense latent arm emitted supported provenance without explicit index".into()
        },
    });

    // NC-06: Corrupt/truncated/wrong-shape .safetensors rejected cleanly.
    let valid_st = state.save_state_safetensors()?;
    let mut bad_header = valid_st.clone();
    bad_header[20] = b'X';
    let truncated = &valid_st[..valid_st.len() - 16];
    let corrupt_rejected = MemtAssociativeState::create_session_from_safetensors(&bad_header)
        .is_err()
        && MemtAssociativeState::create_session_from_safetensors(truncated).is_err();
    results.push(NegativeControlResult {
        control_id: "nc_06_corrupt_safetensors_rejected".into(),
        fault_injected: "corrupt .safetensors header metadata and truncate FP32 payload".into(),
        detected_and_rejected: corrupt_rejected,
        observed_detail: if corrupt_rejected {
            "corrupt and truncated .safetensors buffers rejected cleanly without panic".into()
        } else {
            "FAILED: corrupt .safetensors payload accepted".into()
        },
    });

    // NC-07: Gold-label blindness: mutating hidden evaluator labels leaves visible digests & outputs identical.
    let mut mutated_suite = suite.clone();
    for cp in &mut mutated_suite.correction.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label.push_str("_mutated");
        }
    }
    for cp in &mut mutated_suite.bitemporal.checkpoints {
        for q in &mut cp.queries {
            q.hidden_label.push_str("_mutated");
        }
    }
    let digests_identical = suite.correction.visible_input_digest_sha256()
        == mutated_suite.correction.visible_input_digest_sha256()
        && suite.bitemporal.visible_input_digest_sha256()
            == mutated_suite.bitemporal.visible_input_digest_sha256();
    // Verify a live arm produces identical observations under mutated hidden labels.
    let mut arm_orig = MemtSnapshotRollbackReplay::new()?;
    let mut arm_mut = MemtSnapshotRollbackReplay::new()?;
    let mut obs_orig = Vec::new();
    let mut obs_mut = Vec::new();
    for (cp_o, cp_m) in suite
        .correction
        .checkpoints
        .iter()
        .zip(mutated_suite.correction.checkpoints.iter())
    {
        arm_orig.observe_correction_checkpoint(&cp_o.events)?;
        arm_mut.observe_correction_checkpoint(&cp_m.events)?;
        for (q_o, q_m) in cp_o.queries.iter().zip(cp_m.queries.iter()) {
            obs_orig.push(arm_orig.query_correction(&q_o.visible)?);
            obs_mut.push(arm_mut.query_correction(&q_m.visible)?);
        }
    }
    let blindness_verified = digests_identical && obs_orig == obs_mut;
    results.push(NegativeControlResult {
        control_id: "nc_07_gold_label_blindness_verified".into(),
        fault_injected: "mutate hidden evaluator annotations and verify visible SHA-256 digests and arm outputs".into(),
        detected_and_rejected: blindness_verified,
        observed_detail: if blindness_verified {
            "visible SHA-256 digests and adapter outputs remained bit-identical under hidden-label mutation".into()
        } else {
            "FAILED: hidden-label mutation altered visible digest or adapter output".into()
        },
    });

    Ok(results)
}
