//! Pure deterministic benchmark comparing Titans/TTT-style test-time fast-weight
//! memory sidecars against Mneme-backed retractable memory and a Complementary
//! Learning Systems (CLS) hybrid (OnixResearch/memory-lab#25).
//!
//! Strictly `#![forbid(unsafe_code)]` (inherited from crate lints), zero external
//! dependencies, zero filesystem/clock/env/network I/O, zero global mutable state,
//! and zero float `.max()`/`.min()` calls (all float operations explicitly check
//! `is_finite()` and guard every divisor against zero).
//!
//! Honest boundary:
//! - `synthetic_contract_fixture = true`
//! - `phenomenal_consciousness_claim = false`
//! - Offline runs execute `bounded_contract_harness` arms with real linear/MLP
//!   fast-weight algebra verified against an independent scalar reference (`<= 1e-12`).
//! - Full-scale hardware LLM/neural-memory execution and physical telemetry remain
//!   explicitly separated as `unavailable_hardware_runtime`.

use std::collections::{BTreeMap, BTreeSet};

use crate::sha256::{sha256_bytes, sha256_hex};
use crate::Count;

pub const FAST_WEIGHT_SUITE_ID: &str = "fast-weight-sidecar-vs-mneme-v1";
pub const FAST_WEIGHT_INPUTS_SCHEMA: &str = "memory-lab.fast-weight-sidecar-inputs.v1";
pub const FAST_WEIGHT_REPORT_SCHEMA: &str = "memory-lab.fast-weight-sidecar-report.v1";
pub use crate::mneme_memory_ir::{MNEME_CORE_PINNED_COMMIT, MNEME_PINNED_COMMIT};
pub const SCALAR_PARITY_TOLERANCE: f64 = 1e-12;

pub const DIM: usize = 32;
pub const HIDDEN: usize = 32;

pub const DISTRACTOR_DEPTHS: [usize; 4] = [0, 20, 100, 300];

// ---------------------------------------------------------------------------
// Strict finite float & safe arithmetic helpers (ZERO float .max() / .min())
// ---------------------------------------------------------------------------

pub fn ensure_finite(v: f64, label: &str) -> Result<f64, String> {
    if !v.is_finite() {
        return Err(format!("non-finite float in {label}"));
    }
    Ok(v)
}

pub fn finite_abs(v: f64, label: &str) -> Result<f64, String> {
    let v = ensure_finite(v, label)?;
    Ok(if v < 0.0 { -v } else { v })
}

pub fn finite_max(a: f64, b: f64, label: &str) -> Result<f64, String> {
    let a = ensure_finite(a, label)?;
    let b = ensure_finite(b, label)?;
    Ok(if a > b { a } else { b })
}

pub fn finite_min(a: f64, b: f64, label: &str) -> Result<f64, String> {
    let a = ensure_finite(a, label)?;
    let b = ensure_finite(b, label)?;
    Ok(if a < b { a } else { b })
}

pub fn safe_div(numerator: f64, denominator: f64, label: &str) -> Result<Option<f64>, String> {
    let n = ensure_finite(numerator, label)?;
    let d = ensure_finite(denominator, label)?;
    if d == 0.0 {
        return Ok(None);
    }
    let q = n / d;
    ensure_finite(q, label)?;
    Ok(Some(q))
}

pub fn safe_ratio(hits: usize, total: usize) -> Option<f64> {
    if total == 0 {
        None
    } else {
        let q = (hits as f64) / (total as f64);
        if q.is_finite() {
            Some(q)
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------------------
// Literature references & execution boundary metadata
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecutionBoundary {
    BoundedContractHarness,
    UnavailableHardwareRuntime,
}

impl ExecutionBoundary {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::BoundedContractHarness => "bounded_contract_harness",
            Self::UnavailableHardwareRuntime => "unavailable_hardware_runtime",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrimaryReference {
    pub id: String,
    pub authors: String,
    pub title: String,
    pub venue_or_identifier: String,
    pub relevance: String,
}

pub fn primary_references() -> Vec<PrimaryReference> {
    vec![
        PrimaryReference {
            id: "sun-2024-ttt".into(),
            authors: "Yu Sun, Xinhao Li, Karan Dalal, Jiarui Xu, Arjun Vikram, Genghan Zhang, Yann Dubois, Xinlei Chen, Xiaolong Wang, Sanmi Koyejo, Tatsunori Hashimoto, Carlos Guestrin".into(),
            title: "Learning to (Learn at Test Time): RNNs with Expressive Hidden States".into(),
            venue_or_identifier: "arXiv:2407.04620".into(),
            relevance: "TTT-Linear and TTT-MLP test-time self-supervised fast-weight updates".into(),
        },
        PrimaryReference {
            id: "behrouz-2025-titans".into(),
            authors: "Ali Behrouz, Peilin Zhong, Vahab Mirrokni".into(),
            title: "Titans: Learning to Memorize at Test Time".into(),
            venue_or_identifier: "arXiv:2501.00663".into(),
            relevance: "Neural long-term memory updated via momentum-based surprise gradients and adaptive forgetting decay".into(),
        },
        PrimaryReference {
            id: "behrouz-2025-miras".into(),
            authors: "Ali Behrouz, Meisam Razaviyayn, Peilin Zhong, Vahab Mirrokni".into(),
            title: "It's All Connected: A Journey Through Test-Time Memorization, Attentional Bias, Retention, and Online Optimization (MIRAS)".into(),
            venue_or_identifier: "arXiv:2504.13173".into(),
            relevance: "Unified attentional-bias, retention-gate, and online-optimization framework for test-time memory".into(),
        },
        PrimaryReference {
            id: "behrouz-2025-nested-learning".into(),
            authors: "Ali Behrouz, Meisam Razaviyayn, Peilin Zhong, Vahab Mirrokni".into(),
            title: "Nested Learning: The Illusion of Deep Learning Architecture".into(),
            venue_or_identifier: "NeurIPS (2025)".into(),
            relevance: "Multi-timescale fast/slow nested optimization framing motivating CLS hybrid comparisons".into(),
        },
        PrimaryReference {
            id: "onix-mneme-and-rsilab-163".into(),
            authors: "OnixResearch".into(),
            title: "Mneme source-attributed retractable memory & RSI Lab Wave H zero-alpha collateral flip diagnostics".into(),
            venue_or_identifier: format!(
                "OnixResearch/mneme@{MNEME_PINNED_COMMIT} (mneme-core@{MNEME_CORE_PINNED_COMMIT}); OnixResearch/rsi-lab#163"
            ),
            relevance: "Explicit selective retraction semantics and empirical collateral-interference motivation (+253 flips, 91.0% vs 98.1% retention)".into(),
        },
    ]
}

// ---------------------------------------------------------------------------
// Matched budgets & hyperparameters
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MatchedBudget {
    pub max_steps: usize,
    pub max_tokens: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BudgetUsage {
    pub steps_used: usize,
    pub tokens_used: usize,
    pub workspace_hops: usize,
    pub within_budget: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidecarHyperparams {
    pub learning_rate: f64,
    pub momentum_beta: f64,
    pub alpha_base: f64,
    pub alpha_surprise: f64,
    pub gate_lr: f64,
    pub write_inner_steps: usize,
    pub distractor_inner_steps: usize,
    pub unlearn_inner_steps: usize,
    pub unlearn_target_scale: f64,
    pub delta_w_norm_upper_bound: f64,
    pub decode_min_cosine: f64,
    pub decode_min_margin: f64,
    pub decode_min_norm: f64,
    pub hybrid_confidence_cosine: f64,
    pub hybrid_confidence_margin: f64,
    pub hybrid_confidence_norm: f64,
    pub gate_clamped_zero: bool,
}

impl Default for SidecarHyperparams {
    fn default() -> Self {
        Self {
            learning_rate: 0.36,
            momentum_beta: 0.25,
            alpha_base: 0.008,
            alpha_surprise: 0.006,
            gate_lr: 0.28,
            write_inner_steps: 3,
            distractor_inner_steps: 1,
            unlearn_inner_steps: 8,
            unlearn_target_scale: 0.0,
            delta_w_norm_upper_bound: 25.0,
            decode_min_cosine: 0.42,
            decode_min_margin: 0.08,
            decode_min_norm: 0.45,
            hybrid_confidence_cosine: 0.80,
            hybrid_confidence_margin: 0.25,
            hybrid_confidence_norm: 0.65,
            gate_clamped_zero: false,
        }
    }
}

pub fn validate_hyperparams(hp: &SidecarHyperparams) -> Result<(), String> {
    let lr = ensure_finite(hp.learning_rate, "learning_rate")?;
    let beta = ensure_finite(hp.momentum_beta, "momentum_beta")?;
    let ab = ensure_finite(hp.alpha_base, "alpha_base")?;
    let asur = ensure_finite(hp.alpha_surprise, "alpha_surprise")?;
    let glr = ensure_finite(hp.gate_lr, "gate_lr")?;
    let uscale = ensure_finite(hp.unlearn_target_scale, "unlearn_target_scale")?;
    let norm_ub = ensure_finite(hp.delta_w_norm_upper_bound, "delta_w_norm_upper_bound")?;
    let dcos = ensure_finite(hp.decode_min_cosine, "decode_min_cosine")?;
    let dmar = ensure_finite(hp.decode_min_margin, "decode_min_margin")?;
    let dnorm = ensure_finite(hp.decode_min_norm, "decode_min_norm")?;
    let hcos = ensure_finite(hp.hybrid_confidence_cosine, "hybrid_confidence_cosine")?;
    let hmar = ensure_finite(hp.hybrid_confidence_margin, "hybrid_confidence_margin")?;
    let hnorm = ensure_finite(hp.hybrid_confidence_norm, "hybrid_confidence_norm")?;

    if lr <= 0.0 {
        return Err("learning_rate must be positive and finite".into());
    }
    if !(0.0..1.0).contains(&beta) {
        return Err("momentum_beta must lie in [0, 1)".into());
    }
    if !(-10.0..1.0).contains(&ab) {
        return Err("alpha_base out of valid range".into());
    }
    if asur < 0.0 {
        return Err("alpha_surprise must be non-negative".into());
    }
    if !(0.0..=2.0).contains(&glr) {
        return Err("gate_lr must lie in [0, 2]".into());
    }
    if !(-5.0..=1.0).contains(&uscale) {
        return Err("unlearn_target_scale out of range".into());
    }
    if norm_ub <= 0.0 {
        return Err("delta_w_norm_upper_bound must be strictly positive".into());
    }
    if dcos <= 0.0 || dcos > 1.0 {
        return Err("decode_min_cosine must lie in (0, 1]".into());
    }
    if !(0.0..=1.0).contains(&dmar) {
        return Err("decode_min_margin must lie in [0, 1]".into());
    }
    if dnorm <= 0.0 || dnorm > 5.0 {
        return Err("decode_min_norm must lie in (0, 5]".into());
    }
    if hcos <= 0.0 || hcos > 1.0 {
        return Err("hybrid_confidence_cosine must lie in (0, 1]".into());
    }
    if !(0.0..=1.0).contains(&hmar) {
        return Err("hybrid_confidence_margin must lie in [0, 1]".into());
    }
    if hnorm <= 0.0 || hnorm > 5.0 {
        return Err("hybrid_confidence_norm must lie in (0, 5]".into());
    }
    if hp.write_inner_steps == 0 {
        return Err("write_inner_steps must be >= 1".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Deterministic SHA-256 vector embeddings
// ---------------------------------------------------------------------------

fn hash_unit_vector(domain: &str, label: &str) -> Result<[f64; DIM], String> {
    let mut raw = [0.0f64; DIM];
    let mut block_idx: u32 = 0;
    let mut cursor = 0usize;
    while cursor < DIM {
        let payload = format!("{domain}|{label}|{block_idx}");
        let digest = sha256_bytes(payload.as_bytes());
        for chunk in digest.chunks_exact(4) {
            if cursor >= DIM {
                break;
            }
            let bits = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            // Map deterministically into [-1.0, 1.0]
            let centered = ((bits as f64) / (u32::MAX as f64)) * 2.0 - 1.0;
            raw[cursor] = ensure_finite(centered, "hash_unit_vector.centered")?;
            cursor += 1;
        }
        block_idx += 1;
    }
    normalize_vec(&raw, "hash_unit_vector")
}

fn normalize_vec(v: &[f64; DIM], label: &str) -> Result<[f64; DIM], String> {
    let mut sq = 0.0f64;
    for &x in v {
        let x = ensure_finite(x, label)?;
        sq += x * x;
    }
    ensure_finite(sq, label)?;
    let norm = sq.sqrt();
    let inv = match safe_div(1.0, norm, label)? {
        Some(val) => val,
        None => return Err(format!("zero vector norm in {label}")),
    };
    let mut out = [0.0f64; DIM];
    for i in 0..DIM {
        out[i] = ensure_finite(v[i] * inv, label)?;
    }
    Ok(out)
}

pub fn embed_key(key: &str, cluster: Option<(&str, f64)>) -> Result<[f64; DIM], String> {
    let base = hash_unit_vector("fast-weight-key", key)?;
    match cluster {
        None => Ok(base),
        Some((cluster_name, rho)) => {
            let rho = ensure_finite(rho, "embed_key.rho")?;
            if !(0.0..=0.95).contains(&rho) {
                return Err("cluster correlation rho must lie in [0.0, 0.95]".into());
            }
            let cvec = hash_unit_vector("fast-weight-cluster", cluster_name)?;
            let rem_sq = 1.0 - rho * rho;
            let w_base = ensure_finite(rem_sq.sqrt(), "embed_key.w_base")?;
            let mut mixed = [0.0f64; DIM];
            for i in 0..DIM {
                mixed[i] = ensure_finite(w_base * base[i] + rho * cvec[i], "embed_key.mixed")?;
            }
            normalize_vec(&mixed, "embed_key.mixed_norm")
        }
    }
}

pub fn embed_value(value: &str) -> Result<[f64; DIM], String> {
    hash_unit_vector("fast-weight-value", value)
}

fn deterministic_matrix_dim_x_dim(domain: &str, scale: f64) -> Result<[[f64; DIM]; DIM], String> {
    let scale = ensure_finite(scale, "deterministic_matrix.scale")?;
    let mut mat = [[0.0f64; DIM]; DIM];
    for (row_idx, row) in mat.iter_mut().enumerate() {
        let vec = hash_unit_vector(domain, &format!("row-{row_idx}"))?;
        for col_idx in 0..DIM {
            row[col_idx] = ensure_finite(vec[col_idx] * scale, "deterministic_matrix.entry")?;
        }
    }
    Ok(mat)
}

fn deterministic_matrix_hidden_x_dim(
    domain: &str,
    scale: f64,
) -> Result<[[f64; DIM]; HIDDEN], String> {
    let scale = ensure_finite(scale, "deterministic_matrix_h.scale")?;
    let mut mat = [[0.0f64; DIM]; HIDDEN];
    for (row_idx, row) in mat.iter_mut().enumerate() {
        let vec = hash_unit_vector(domain, &format!("hrow-{row_idx}"))?;
        for col_idx in 0..DIM {
            row[col_idx] = ensure_finite(vec[col_idx] * scale, "deterministic_matrix_h.entry")?;
        }
    }
    Ok(mat)
}

fn dot_dim(a: &[f64; DIM], b: &[f64; DIM], label: &str) -> Result<f64, String> {
    let mut acc = 0.0f64;
    for i in 0..DIM {
        let prod = ensure_finite(a[i] * b[i], label)?;
        acc = ensure_finite(acc + prod, label)?;
    }
    Ok(acc)
}

fn l2_norm_dim(v: &[f64; DIM], label: &str) -> Result<f64, String> {
    let sq = dot_dim(v, v, label)?;
    ensure_finite(sq.sqrt(), label)
}

fn cosine_similarity(a: &[f64; DIM], b: &[f64; DIM], label: &str) -> Result<Option<f64>, String> {
    let na = l2_norm_dim(a, label)?;
    let nb = l2_norm_dim(b, label)?;
    let denom = ensure_finite(na * nb, label)?;
    let num = dot_dim(a, b, label)?;
    safe_div(num, denom, label)
}

// ---------------------------------------------------------------------------
// Arm 1: Mneme Retractable Store (Source-Attributed, Time-Scoped, Lineage)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryAnswer {
    Active {
        value: String,
        provenance_ids: Vec<String>,
    },
    RetractedAbstain {
        retracted_ids: Vec<String>,
        reason: String,
    },
    Conflict {
        values: Vec<String>,
    },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimRecord {
    pub claim_id: String,
    pub key: String,
    pub value: String,
    pub source_id: String,
    pub provenance_span: String,
    pub valid_from_step: usize,
    pub valid_until_step: Option<usize>,
    pub depends_on: Vec<String>,
    pub supersedes: Vec<String>,
    pub attributed: bool,
    pub cluster: Option<(String, u32)>, // (cluster_name, rho_milli)
}

impl ClaimRecord {
    pub fn cluster_ref(&self) -> Option<(&str, f64)> {
        self.cluster
            .as_ref()
            .map(|(name, rho_milli)| (name.as_str(), (*rho_milli as f64) / 1000.0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetractionRecord {
    pub claim_id: String,
    pub reason: String,
    pub step: usize,
}

#[derive(Clone, Debug, Default)]
pub struct MnemeRetractableStore {
    claims: BTreeMap<String, ClaimRecord>,
    by_key: BTreeMap<String, Vec<String>>,
    retracted: BTreeMap<String, RetractionRecord>,
    superseded_ids: BTreeSet<String>,
    quarantined_unattributed: Vec<String>,
    pub current_step: usize,
    pub workspace_hops: usize,
    pub tokens_used: usize,
}

impl MnemeRetractableStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Assert a claim. Unattributed claims (`!attributed || source_id.is_empty()`)
    /// are quarantined and never promoted to authoritative active answers.
    pub fn assert_claim(&mut self, claim: ClaimRecord) -> bool {
        self.current_step += 1;
        self.workspace_hops += 1;
        self.tokens_used += 6;
        if !claim.attributed || claim.source_id.trim().is_empty() {
            self.quarantined_unattributed.push(claim.claim_id);
            return false;
        }
        for sup in &claim.supersedes {
            self.superseded_ids.insert(sup.clone());
        }
        self.by_key
            .entry(claim.key.clone())
            .or_default()
            .push(claim.claim_id.clone());
        self.claims.insert(claim.claim_id.clone(), claim);
        true
    }

    pub fn retract_claim(&mut self, claim_id: &str, reason: &str) {
        self.current_step += 1;
        self.workspace_hops += 1;
        self.tokens_used += 4;
        self.retracted.insert(
            claim_id.into(),
            RetractionRecord {
                claim_id: claim_id.into(),
                reason: reason.into(),
                step: self.current_step,
            },
        );
    }

    pub fn quarantined_count(&self) -> usize {
        self.quarantined_unattributed.len()
    }

    fn is_retracted_transitive(&self, claim_id: &str, visited: &mut BTreeSet<String>) -> bool {
        if !visited.insert(claim_id.into()) {
            return false;
        }
        if self.retracted.contains_key(claim_id) {
            return true;
        }
        if let Some(claim) = self.claims.get(claim_id) {
            for dep in &claim.depends_on {
                if self.is_retracted_transitive(dep, visited) {
                    return true;
                }
            }
        }
        false
    }

    fn collect_retraction_roots(&self, claim_id: &str, roots: &mut BTreeSet<String>) {
        let mut stack = vec![claim_id.to_string()];
        let mut seen = BTreeSet::new();
        while let Some(id) = stack.pop() {
            if !seen.insert(id.clone()) {
                continue;
            }
            if self.retracted.contains_key(&id) {
                roots.insert(id.clone());
            }
            if let Some(claim) = self.claims.get(&id) {
                for dep in &claim.depends_on {
                    stack.push(dep.clone());
                }
            }
        }
    }

    pub fn has_retraction_or_supersession(&self, key: &str) -> bool {
        let Some(ids) = self.by_key.get(key) else {
            return false;
        };
        for id in ids {
            if self.superseded_ids.contains(id) {
                return true;
            }
            let mut visited = BTreeSet::new();
            if self.is_retracted_transitive(id, &mut visited) {
                return true;
            }
        }
        false
    }

    pub fn query_at(&mut self, key: &str, step: usize) -> MemoryAnswer {
        self.workspace_hops += 1;
        self.tokens_used += 5;
        self.query_readonly_at(key, step)
    }

    pub fn query_readonly_at(&self, key: &str, step: usize) -> MemoryAnswer {
        let Some(ids) = self.by_key.get(key) else {
            return MemoryAnswer::Unknown;
        };

        let mut active_values: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut retracted_roots: BTreeSet<String> = BTreeSet::new();
        let mut reason = String::new();

        for id in ids {
            let Some(claim) = self.claims.get(id) else {
                continue;
            };
            if step < claim.valid_from_step {
                continue;
            }
            if let Some(until) = claim.valid_until_step {
                if step >= until {
                    continue;
                }
            }
            if self.superseded_ids.contains(id) {
                continue;
            }
            let mut visited = BTreeSet::new();
            if self.is_retracted_transitive(id, &mut visited) {
                self.collect_retraction_roots(id, &mut retracted_roots);
                if reason.is_empty() {
                    if let Some(first_root) = retracted_roots.iter().next() {
                        if let Some(rec) = self.retracted.get(first_root) {
                            reason = rec.reason.clone();
                        }
                    }
                }
                continue;
            }
            active_values
                .entry(claim.value.clone())
                .or_default()
                .push(claim.claim_id.clone());
        }

        match active_values.len() {
            0 => {
                if !retracted_roots.is_empty() {
                    MemoryAnswer::RetractedAbstain {
                        retracted_ids: retracted_roots.into_iter().collect(),
                        reason: if reason.is_empty() {
                            "retracted".into()
                        } else {
                            reason
                        },
                    }
                } else {
                    MemoryAnswer::Unknown
                }
            }
            1 => {
                let (value, mut provenance_ids) =
                    active_values.into_iter().next().expect("single entry");
                provenance_ids.sort();
                MemoryAnswer::Active {
                    value,
                    provenance_ids,
                }
            }
            _ => MemoryAnswer::Conflict {
                values: active_values.into_keys().collect(),
            },
        }
    }
}

// ---------------------------------------------------------------------------
// Arm 2: Titans/TTT Miniature Residual Fast-Weight Sidecar
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DecodeResult {
    pub answer: MemoryAnswer,
    pub output_norm: f64,
    pub top1_cosine: Option<f64>,
    pub margin: Option<f64>,
    pub uncertainty: f64,
}

#[derive(Clone, Debug)]
pub struct UpdateStepTelemetry {
    pub surprise_norm: f64,
    pub alpha_t: f64,
    pub gate_after: f64,
    pub delta_w_frobenius: f64,
    pub plasticity_collapse: bool,
}

#[derive(Clone, Debug)]
pub struct TitansFastWeightSidecar {
    pub hp: SidecarHyperparams,
    w_base: [[f64; DIM]; DIM],
    w1_init: [[f64; DIM]; HIDDEN],
    w_lin: [[f64; DIM]; DIM],
    w1: [[f64; DIM]; HIDDEN],
    w2: [[f64; HIDDEN]; DIM],
    s_lin: [[f64; DIM]; DIM],
    s1: [[f64; DIM]; HIDDEN],
    s2: [[f64; HIDDEN]; DIM],
    gate: f64,
    short_term_buffer: BTreeMap<String, String>,
    pub steps_used: usize,
    pub tokens_used: usize,
    pub max_delta_w_frobenius: f64,
    pub plasticity_collapse_detected: bool,
    pub all_weights_finite: bool,
}

#[allow(clippy::needless_range_loop)]
impl TitansFastWeightSidecar {
    pub fn new(hp: SidecarHyperparams) -> Result<Self, String> {
        validate_hyperparams(&hp)?;
        let w_base = deterministic_matrix_dim_x_dim("titans-frozen-base", 0.06)?;
        let w1_init = deterministic_matrix_hidden_x_dim("titans-mlp-w1-init", 0.35)?;
        Ok(Self {
            hp,
            w_base,
            w1_init,
            w_lin: [[0.0; DIM]; DIM],
            w1: w1_init,
            w2: [[0.0; HIDDEN]; DIM],
            s_lin: [[0.0; DIM]; DIM],
            s1: [[0.0; DIM]; HIDDEN],
            s2: [[0.0; HIDDEN]; DIM],
            gate: 0.0,
            short_term_buffer: BTreeMap::new(),
            steps_used: 0,
            tokens_used: 0,
            max_delta_w_frobenius: 0.0,
            plasticity_collapse_detected: false,
            all_weights_finite: true,
        })
    }

    pub fn gate(&self) -> f64 {
        self.gate
    }

    pub fn short_term_buffer_len(&self) -> usize {
        self.short_term_buffer.len()
    }

    pub fn flush_short_term_context(&mut self) {
        self.short_term_buffer.clear();
    }

    pub fn push_short_term(&mut self, key: &str, value: &str) {
        self.short_term_buffer.insert(key.into(), value.into());
    }

    pub fn delta_w_frobenius(&self) -> Result<f64, String> {
        let mut sq = 0.0f64;
        for i in 0..DIM {
            for j in 0..DIM {
                let d = ensure_finite(self.w_lin[i][j], "delta_w.w_lin")?;
                sq = ensure_finite(sq + d * d, "delta_w.sq_lin")?;
            }
        }
        for k in 0..HIDDEN {
            for j in 0..DIM {
                let d = ensure_finite(self.w1[k][j] - self.w1_init[k][j], "delta_w.w1")?;
                sq = ensure_finite(sq + d * d, "delta_w.sq_w1")?;
            }
        }
        for i in 0..DIM {
            for k in 0..HIDDEN {
                let d = ensure_finite(self.w2[i][k], "delta_w.w2")?;
                sq = ensure_finite(sq + d * d, "delta_w.sq_w2")?;
            }
        }
        ensure_finite(sq.sqrt(), "delta_w.sqrt")
    }

    fn neural_memory_with_hidden(
        &self,
        x: &[f64; DIM],
    ) -> Result<([f64; DIM], [f64; HIDDEN]), String> {
        let mut h = [0.0f64; HIDDEN];
        for k in 0..HIDDEN {
            let mut pre = 0.0f64;
            for j in 0..DIM {
                pre = ensure_finite(pre + self.w1[k][j] * x[j], "nm.w1_x")?;
            }
            h[k] = ensure_finite(pre.tanh(), "nm.tanh")?;
        }
        let mut m = [0.0f64; DIM];
        for i in 0..DIM {
            let mut acc = 0.0f64;
            for j in 0..DIM {
                acc = ensure_finite(acc + self.w_lin[i][j] * x[j], "nm.w_lin_x")?;
            }
            for k in 0..HIDDEN {
                acc = ensure_finite(acc + self.w2[i][k] * h[k], "nm.w2_h")?;
            }
            m[i] = acc;
        }
        Ok((m, h))
    }

    /// Forward pass: `y = Base(x) + effective_gate * NeuralMemory(x)`.
    pub fn forward(&self, x: &[f64; DIM], zero_clamp_gate: bool) -> Result<[f64; DIM], String> {
        let eff_gate = if zero_clamp_gate || self.hp.gate_clamped_zero {
            0.0
        } else {
            ensure_finite(self.gate, "forward.gate")?
        };
        let (m, _) = self.neural_memory_with_hidden(x)?;
        let mut y = [0.0f64; DIM];
        for i in 0..DIM {
            let mut base_i = 0.0f64;
            for j in 0..DIM {
                base_i = ensure_finite(base_i + self.w_base[i][j] * x[j], "forward.base")?;
            }
            y[i] = ensure_finite(base_i + eff_gate * m[i], "forward.y")?;
        }
        Ok(y)
    }

    /// One online Titans/TTT momentum + adaptive forgetting step.
    pub fn update_step(
        &mut self,
        x: &[f64; DIM],
        target_v: &[f64; DIM],
    ) -> Result<UpdateStepTelemetry, String> {
        self.steps_used += 1;
        self.tokens_used += 2;

        let (m, h) = match self.neural_memory_with_hidden(x) {
            Ok(pair) => pair,
            Err(_) => {
                self.all_weights_finite = false;
                self.plasticity_collapse_detected = true;
                return Ok(UpdateStepTelemetry {
                    surprise_norm: 0.0,
                    alpha_t: 0.0,
                    gate_after: self.gate,
                    delta_w_frobenius: self.max_delta_w_frobenius,
                    plasticity_collapse: true,
                });
            }
        };

        let mut err = [0.0f64; DIM];
        let mut err_sq = 0.0f64;
        for i in 0..DIM {
            let ei = m[i] - target_v[i];
            if !ei.is_finite() {
                self.all_weights_finite = false;
                self.plasticity_collapse_detected = true;
                return Ok(UpdateStepTelemetry {
                    surprise_norm: 0.0,
                    alpha_t: 0.0,
                    gate_after: self.gate,
                    delta_w_frobenius: self.max_delta_w_frobenius,
                    plasticity_collapse: true,
                });
            }
            err[i] = ei;
            err_sq += ei * ei;
        }
        if !err_sq.is_finite() {
            self.all_weights_finite = false;
            self.plasticity_collapse_detected = true;
            return Ok(UpdateStepTelemetry {
                surprise_norm: 0.0,
                alpha_t: 0.0,
                gate_after: self.gate,
                delta_w_frobenius: self.max_delta_w_frobenius,
                plasticity_collapse: true,
            });
        }
        let surprise = err_sq.sqrt();
        let raw_alpha = self.hp.alpha_base + self.hp.alpha_surprise * surprise;
        let alpha_t = if !raw_alpha.is_finite() {
            self.all_weights_finite = false;
            self.plasticity_collapse_detected = true;
            return Ok(UpdateStepTelemetry {
                surprise_norm: 0.0,
                alpha_t: 0.0,
                gate_after: self.gate,
                delta_w_frobenius: self.max_delta_w_frobenius,
                plasticity_collapse: true,
            });
        } else if raw_alpha > 0.95 {
            0.95
        } else {
            raw_alpha
        };
        let decay = 1.0 - alpha_t;
        let beta = self.hp.momentum_beta;
        let lr = self.hp.learning_rate;

        // Backprop to h before updating W2
        let mut dh_pre = [0.0f64; HIDDEN];
        for k in 0..HIDDEN {
            let mut dh = 0.0f64;
            for i in 0..DIM {
                dh += self.w2[i][k] * err[i];
            }
            dh_pre[k] = dh * (1.0 - h[k] * h[k]);
        }

        // Update W_lin and S_lin
        for i in 0..DIM {
            for j in 0..DIM {
                let grad = err[i] * x[j];
                let s_new = beta * self.s_lin[i][j] - lr * grad;
                let w_new = decay * self.w_lin[i][j] + s_new;
                if !s_new.is_finite() || !w_new.is_finite() {
                    self.all_weights_finite = false;
                    self.plasticity_collapse_detected = true;
                    return Ok(UpdateStepTelemetry {
                        surprise_norm: surprise,
                        alpha_t,
                        gate_after: self.gate,
                        delta_w_frobenius: self.max_delta_w_frobenius,
                        plasticity_collapse: true,
                    });
                }
                self.s_lin[i][j] = s_new;
                self.w_lin[i][j] = w_new;
            }
        }

        // Update W2 and S2
        for i in 0..DIM {
            for k in 0..HIDDEN {
                let grad = err[i] * h[k];
                let s_new = beta * self.s2[i][k] - lr * grad;
                let w_new = decay * self.w2[i][k] + s_new;
                if !s_new.is_finite() || !w_new.is_finite() {
                    self.all_weights_finite = false;
                    self.plasticity_collapse_detected = true;
                    return Ok(UpdateStepTelemetry {
                        surprise_norm: surprise,
                        alpha_t,
                        gate_after: self.gate,
                        delta_w_frobenius: self.max_delta_w_frobenius,
                        plasticity_collapse: true,
                    });
                }
                self.s2[i][k] = s_new;
                self.w2[i][k] = w_new;
            }
        }

        // Update W1 and S1 (decaying ΔW1 = W1 - W1_init)
        for k in 0..HIDDEN {
            for j in 0..DIM {
                let grad = dh_pre[k] * x[j];
                let s_new = beta * self.s1[k][j] - lr * grad;
                let delta_prev = self.w1[k][j] - self.w1_init[k][j];
                let w_new = self.w1_init[k][j] + decay * delta_prev + s_new;
                if !s_new.is_finite() || !w_new.is_finite() {
                    self.all_weights_finite = false;
                    self.plasticity_collapse_detected = true;
                    return Ok(UpdateStepTelemetry {
                        surprise_norm: surprise,
                        alpha_t,
                        gate_after: self.gate,
                        delta_w_frobenius: self.max_delta_w_frobenius,
                        plasticity_collapse: true,
                    });
                }
                self.s1[k][j] = s_new;
                self.w1[k][j] = w_new;
            }
        }

        // Update scalar gate (starts strictly at 0.0; stays 0.0 if clamped)
        if !self.hp.gate_clamped_zero {
            let g_new = self.gate + self.hp.gate_lr * (1.0 - self.gate) * surprise.tanh();
            if !g_new.is_finite() {
                self.all_weights_finite = false;
                self.plasticity_collapse_detected = true;
                return Ok(UpdateStepTelemetry {
                    surprise_norm: surprise,
                    alpha_t,
                    gate_after: self.gate,
                    delta_w_frobenius: self.max_delta_w_frobenius,
                    plasticity_collapse: true,
                });
            }
            self.gate = g_new;
        }

        let dnorm = match self.delta_w_frobenius() {
            Ok(v) => v,
            Err(_) => {
                self.all_weights_finite = false;
                self.plasticity_collapse_detected = true;
                return Ok(UpdateStepTelemetry {
                    surprise_norm: surprise,
                    alpha_t,
                    gate_after: self.gate,
                    delta_w_frobenius: self.max_delta_w_frobenius,
                    plasticity_collapse: true,
                });
            }
        };

        self.max_delta_w_frobenius =
            finite_max(self.max_delta_w_frobenius, dnorm, "update_step.max_norm")?;
        let collapse = dnorm > self.hp.delta_w_norm_upper_bound;
        if collapse {
            self.plasticity_collapse_detected = true;
        }

        Ok(UpdateStepTelemetry {
            surprise_norm: surprise,
            alpha_t,
            gate_after: self.gate,
            delta_w_frobenius: dnorm,
            plasticity_collapse: collapse,
        })
    }

    pub fn write_fact(
        &mut self,
        key: &str,
        value: &str,
        cluster: Option<(&str, f64)>,
        inner_steps: usize,
    ) -> Result<(), String> {
        self.push_short_term(key, value);
        let x = embed_key(key, cluster)?;
        let v = embed_value(value)?;
        for _ in 0..inner_steps {
            self.update_step(&x, &v)?;
        }
        Ok(())
    }

    /// Online anti-Hebbian unlearning attempt when a retraction occurs on a pure
    /// fast-weight sidecar (which has no explicit tombstone or lineage graph).
    pub fn attempt_online_unlearn(
        &mut self,
        key: &str,
        withdrawn_value: &str,
        cluster: Option<(&str, f64)>,
    ) -> Result<(), String> {
        self.short_term_buffer.remove(key);
        let x = embed_key(key, cluster)?;
        let v_old = embed_value(withdrawn_value)?;
        let mut target = [0.0f64; DIM];
        for i in 0..DIM {
            target[i] = ensure_finite(
                v_old[i] * self.hp.unlearn_target_scale,
                "unlearn.target_entry",
            )?;
        }
        for _ in 0..self.hp.unlearn_inner_steps {
            self.update_step(&x, &target)?;
        }
        Ok(())
    }

    pub fn query_codebook(
        &mut self,
        key: &str,
        cluster: Option<(&str, f64)>,
        codebook: &[(String, [f64; DIM])],
        zero_clamp_gate: bool,
    ) -> Result<DecodeResult, String> {
        self.tokens_used += 2;
        if self.plasticity_collapse_detected || !self.all_weights_finite {
            return Ok(DecodeResult {
                answer: MemoryAnswer::Unknown,
                output_norm: 0.0,
                top1_cosine: None,
                margin: None,
                uncertainty: 1.0,
            });
        }
        let x = embed_key(key, cluster)?;
        let y = self.forward(&x, zero_clamp_gate)?;
        let y_norm = l2_norm_dim(&y, "query_codebook.y_norm")?;

        let mut best_val: Option<&str> = None;
        let mut best_cos: Option<f64> = None;
        let mut second_cos: Option<f64> = None;

        for (label, v) in codebook {
            let Some(c) = cosine_similarity(&y, v, "query_codebook.cos")? else {
                continue;
            };
            match best_cos {
                None => {
                    best_cos = Some(c);
                    best_val = Some(label.as_str());
                }
                Some(bc) => {
                    if c > bc {
                        second_cos = Some(bc);
                        best_cos = Some(c);
                        best_val = Some(label.as_str());
                    } else {
                        match second_cos {
                            None => second_cos = Some(c),
                            Some(sc) => {
                                if c > sc {
                                    second_cos = Some(c);
                                }
                            }
                        }
                    }
                }
            }
        }

        let Some(top1) = best_cos else {
            return Ok(DecodeResult {
                answer: MemoryAnswer::Unknown,
                output_norm: y_norm,
                top1_cosine: None,
                margin: None,
                uncertainty: 1.0,
            });
        };
        let second = second_cos.unwrap_or(0.0);
        let margin = ensure_finite(top1 - second, "query_codebook.margin")?;
        let uncertainty = ensure_finite(1.0 - top1, "query_codebook.uncertainty")?;

        if y_norm >= self.hp.decode_min_norm
            && top1 >= self.hp.decode_min_cosine
            && margin >= self.hp.decode_min_margin
        {
            Ok(DecodeResult {
                answer: MemoryAnswer::Active {
                    value: best_val.unwrap_or_default().into(),
                    provenance_ids: Vec::new(),
                },
                output_norm: y_norm,
                top1_cosine: Some(top1),
                margin: Some(margin),
                uncertainty,
            })
        } else {
            Ok(DecodeResult {
                answer: MemoryAnswer::Unknown,
                output_norm: y_norm,
                top1_cosine: Some(top1),
                margin: Some(margin),
                uncertainty: 1.0,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Independent Scalar Reference (`<= 1e-12` Parity Verification)
// ---------------------------------------------------------------------------

/// Completely independent flat-array scalar implementation of the Titans/TTT
/// fast-weight residual forward pass, exact gradient backprop, momentum + adaptive
/// forgetting update, gate update, and Frobenius norm. Shares zero forward/update
/// helper functions with `TitansFastWeightSidecar`.
#[derive(Clone, Debug)]
pub struct IndependentScalarReference {
    dim: usize,
    hidden: usize,
    hp: SidecarHyperparams,
    w_base: Vec<f64>,
    w1_init: Vec<f64>,
    w_lin: Vec<f64>,
    w1: Vec<f64>,
    w2: Vec<f64>,
    s_lin: Vec<f64>,
    s1: Vec<f64>,
    s2: Vec<f64>,
    gate: f64,
    perturb_decay_bias: f64,
}

#[allow(clippy::needless_range_loop)]
impl IndependentScalarReference {
    pub fn from_sidecar_initial_state(
        sidecar: &TitansFastWeightSidecar,
        perturb_decay_bias: f64,
    ) -> Result<Self, String> {
        let perturb = ensure_finite(perturb_decay_bias, "scalar_ref.perturb_decay_bias")?;
        let mut w_base = Vec::with_capacity(DIM * DIM);
        let mut w1_init = Vec::with_capacity(HIDDEN * DIM);
        for i in 0..DIM {
            for j in 0..DIM {
                w_base.push(sidecar.w_base[i][j]);
            }
        }
        for k in 0..HIDDEN {
            for j in 0..DIM {
                w1_init.push(sidecar.w1_init[k][j]);
            }
        }
        Ok(Self {
            dim: DIM,
            hidden: HIDDEN,
            hp: sidecar.hp,
            w_base,
            w1: w1_init.clone(),
            w1_init,
            w_lin: vec![0.0; DIM * DIM],
            w2: vec![0.0; DIM * HIDDEN],
            s_lin: vec![0.0; DIM * DIM],
            s1: vec![0.0; HIDDEN * DIM],
            s2: vec![0.0; DIM * HIDDEN],
            gate: 0.0,
            perturb_decay_bias: perturb,
        })
    }

    pub fn forward_scalar(&self, x: &[f64]) -> Result<Vec<f64>, String> {
        let mut h = vec![0.0f64; self.hidden];
        for k in 0..self.hidden {
            let mut sum = 0.0f64;
            for j in 0..self.dim {
                sum += self.w1[k * self.dim + j] * x[j];
            }
            h[k] = ensure_finite(sum.tanh(), "scalar_ref.h")?;
        }
        let g = if self.hp.gate_clamped_zero {
            0.0
        } else {
            self.gate
        };
        let mut y = vec![0.0f64; self.dim];
        for i in 0..self.dim {
            let mut base = 0.0f64;
            let mut lin = 0.0f64;
            for j in 0..self.dim {
                base += self.w_base[i * self.dim + j] * x[j];
                lin += self.w_lin[i * self.dim + j] * x[j];
            }
            let mut mlp = 0.0f64;
            for k in 0..self.hidden {
                mlp += self.w2[i * self.hidden + k] * h[k];
            }
            y[i] = ensure_finite(base + g * (lin + mlp), "scalar_ref.y")?;
        }
        Ok(y)
    }

    pub fn update_scalar(&mut self, x: &[f64], target: &[f64]) -> Result<(), String> {
        let mut h = vec![0.0f64; self.hidden];
        for k in 0..self.hidden {
            let mut pre = 0.0f64;
            for j in 0..self.dim {
                pre += self.w1[k * self.dim + j] * x[j];
            }
            h[k] = ensure_finite(pre.tanh(), "scalar_ref.upd_h")?;
        }
        let mut err = vec![0.0f64; self.dim];
        let mut err_sq = 0.0f64;
        for i in 0..self.dim {
            let mut lin = 0.0f64;
            for j in 0..self.dim {
                lin += self.w_lin[i * self.dim + j] * x[j];
            }
            let mut mlp = 0.0f64;
            for k in 0..self.hidden {
                mlp += self.w2[i * self.hidden + k] * h[k];
            }
            let ei = ensure_finite((lin + mlp) - target[i], "scalar_ref.err")?;
            err[i] = ei;
            err_sq = ensure_finite(err_sq + ei * ei, "scalar_ref.err_sq")?;
        }
        let surprise = ensure_finite(err_sq.sqrt(), "scalar_ref.surprise")?;
        let raw_alpha = self.hp.alpha_base + self.hp.alpha_surprise * surprise;
        let alpha_t = if raw_alpha > 0.95 { 0.95 } else { raw_alpha };
        let decay = ensure_finite(1.0 - alpha_t + self.perturb_decay_bias, "scalar_ref.decay")?;

        let mut dh_pre = vec![0.0f64; self.hidden];
        for k in 0..self.hidden {
            let mut dh = 0.0f64;
            for i in 0..self.dim {
                dh += self.w2[i * self.hidden + k] * err[i];
            }
            dh_pre[k] = ensure_finite(dh * (1.0 - h[k] * h[k]), "scalar_ref.dh_pre")?;
        }

        for i in 0..self.dim {
            for j in 0..self.dim {
                let idx = i * self.dim + j;
                let g = err[i] * x[j];
                let s_new = self.hp.momentum_beta * self.s_lin[idx] - self.hp.learning_rate * g;
                let w_new = decay * self.w_lin[idx] + s_new;
                self.s_lin[idx] = ensure_finite(s_new, "scalar_ref.s_lin")?;
                self.w_lin[idx] = ensure_finite(w_new, "scalar_ref.w_lin")?;
            }
        }
        for i in 0..self.dim {
            for k in 0..self.hidden {
                let idx = i * self.hidden + k;
                let g = err[i] * h[k];
                let s_new = self.hp.momentum_beta * self.s2[idx] - self.hp.learning_rate * g;
                let w_new = decay * self.w2[idx] + s_new;
                self.s2[idx] = ensure_finite(s_new, "scalar_ref.s2")?;
                self.w2[idx] = ensure_finite(w_new, "scalar_ref.w2")?;
            }
        }
        for k in 0..self.hidden {
            for j in 0..self.dim {
                let idx = k * self.dim + j;
                let g = dh_pre[k] * x[j];
                let s_new = self.hp.momentum_beta * self.s1[idx] - self.hp.learning_rate * g;
                let w_new = self.w1_init[idx] + decay * (self.w1[idx] - self.w1_init[idx]) + s_new;
                self.s1[idx] = ensure_finite(s_new, "scalar_ref.s1")?;
                self.w1[idx] = ensure_finite(w_new, "scalar_ref.w1")?;
            }
        }
        if !self.hp.gate_clamped_zero {
            self.gate = ensure_finite(
                self.gate + self.hp.gate_lr * (1.0 - self.gate) * surprise.tanh(),
                "scalar_ref.gate",
            )?;
        }
        Ok(())
    }

    pub fn delta_w_frobenius_scalar(&self) -> Result<f64, String> {
        let mut sq = 0.0f64;
        for &v in &self.w_lin {
            sq = ensure_finite(sq + v * v, "scalar_ref.norm_lin")?;
        }
        for idx in 0..self.w1.len() {
            let d = self.w1[idx] - self.w1_init[idx];
            sq = ensure_finite(sq + d * d, "scalar_ref.norm_w1")?;
        }
        for &v in &self.w2 {
            sq = ensure_finite(sq + v * v, "scalar_ref.norm_w2")?;
        }
        ensure_finite(sq.sqrt(), "scalar_ref.norm_sqrt")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScalarParityReport {
    pub steps_compared: usize,
    pub max_abs_output_diff: f64,
    pub max_abs_weight_diff: f64,
    pub max_abs_delta_norm_diff: f64,
    pub max_abs_gate_diff: f64,
    pub tolerance: f64,
    pub parity_passed: bool,
}

#[allow(clippy::needless_range_loop)]
pub fn verify_scalar_reference_parity(
    hp: SidecarHyperparams,
    perturb_decay_bias: f64,
) -> Result<ScalarParityReport, String> {
    let mut sidecar = TitansFastWeightSidecar::new(hp)?;
    let mut reference =
        IndependentScalarReference::from_sidecar_initial_state(&sidecar, perturb_decay_bias)?;

    let mut max_out_diff = 0.0f64;
    let mut max_w_diff = 0.0f64;
    let mut max_norm_diff = 0.0f64;
    let mut max_gate_diff = 0.0f64;

    let steps = 12usize;
    for idx in 0..steps {
        let key = format!("parity.key_{idx:02}");
        let val = format!("parity.val_{idx:02}");
        let x = embed_key(&key, None)?;
        let v = embed_value(&val)?;

        sidecar.update_step(&x, &v)?;
        reference.update_scalar(&x, &v)?;

        let y_sc = sidecar.forward(&x, false)?;
        let y_ref = reference.forward_scalar(&x)?;
        for i in 0..DIM {
            let d = finite_abs(y_sc[i] - y_ref[i], "parity.out_diff")?;
            max_out_diff = finite_max(max_out_diff, d, "parity.max_out")?;
        }

        let n_sc = sidecar.delta_w_frobenius()?;
        let n_ref = reference.delta_w_frobenius_scalar()?;
        let dn = finite_abs(n_sc - n_ref, "parity.norm_diff")?;
        max_norm_diff = finite_max(max_norm_diff, dn, "parity.max_norm")?;

        let dg = finite_abs(sidecar.gate() - reference.gate, "parity.gate_diff")?;
        max_gate_diff = finite_max(max_gate_diff, dg, "parity.max_gate")?;
    }

    for i in 0..DIM {
        for j in 0..DIM {
            let d = finite_abs(
                sidecar.w_lin[i][j] - reference.w_lin[i * DIM + j],
                "parity.w_lin",
            )?;
            max_w_diff = finite_max(max_w_diff, d, "parity.max_w")?;
        }
    }
    for k in 0..HIDDEN {
        for j in 0..DIM {
            let d = finite_abs(sidecar.w1[k][j] - reference.w1[k * DIM + j], "parity.w1")?;
            max_w_diff = finite_max(max_w_diff, d, "parity.max_w")?;
        }
    }
    for i in 0..DIM {
        for k in 0..HIDDEN {
            let d = finite_abs(sidecar.w2[i][k] - reference.w2[i * HIDDEN + k], "parity.w2")?;
            max_w_diff = finite_max(max_w_diff, d, "parity.max_w")?;
        }
    }

    let parity_passed = max_out_diff <= SCALAR_PARITY_TOLERANCE
        && max_w_diff <= SCALAR_PARITY_TOLERANCE
        && max_norm_diff <= SCALAR_PARITY_TOLERANCE
        && max_gate_diff <= SCALAR_PARITY_TOLERANCE;

    Ok(ScalarParityReport {
        steps_compared: steps,
        max_abs_output_diff: max_out_diff,
        max_abs_weight_diff: max_w_diff,
        max_abs_delta_norm_diff: max_norm_diff,
        max_abs_gate_diff: max_gate_diff,
        tolerance: SCALAR_PARITY_TOLERANCE,
        parity_passed,
    })
}

// ---------------------------------------------------------------------------
// Arm 3: Hybrid CLS (Fast-Weight Sidecar + Mneme Authoritative Slow Store)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct HybridClsSidecarPlusMneme {
    pub fast: TitansFastWeightSidecar,
    pub slow: MnemeRetractableStore,
    pub slow_store_escalations: usize,
    pub retraction_gates_triggered: usize,
}

impl HybridClsSidecarPlusMneme {
    pub fn new(hp: SidecarHyperparams) -> Result<Self, String> {
        Ok(Self {
            fast: TitansFastWeightSidecar::new(hp)?,
            slow: MnemeRetractableStore::new(),
            slow_store_escalations: 0,
            retraction_gates_triggered: 0,
        })
    }

    pub fn assert_claim(&mut self, claim: ClaimRecord, inner_steps: usize) -> Result<bool, String> {
        let cluster_owned = claim.cluster.clone();
        let key = claim.key.clone();
        let value = claim.value.clone();
        let accepted = self.slow.assert_claim(claim);
        if accepted {
            let cluster_ref = cluster_owned
                .as_ref()
                .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
            self.fast
                .write_fact(&key, &value, cluster_ref, inner_steps)?;
        }
        Ok(accepted)
    }

    pub fn write_transient_distractor(
        &mut self,
        key: &str,
        value: &str,
        inner_steps: usize,
    ) -> Result<(), String> {
        // Transient high-surprise noise enters fast working weights only;
        // unattributed distractors are not promoted into the authoritative Mneme store.
        self.fast.write_fact(key, value, None, inner_steps)
    }

    pub fn retract_claim(&mut self, claim_id: &str, reason: &str) {
        self.slow.retract_claim(claim_id, reason);
    }

    pub fn flush_short_term_context(&mut self) {
        self.fast.flush_short_term_context();
    }

    pub fn query(
        &mut self,
        key: &str,
        cluster: Option<(&str, f64)>,
        codebook: &[(String, [f64; DIM])],
        step: usize,
        zero_clamp_gate: bool,
    ) -> Result<MemoryAnswer, String> {
        // Step 1: Lightweight authoritative retraction/supersession gate in Mneme.
        if self.slow.has_retraction_or_supersession(key) {
            self.retraction_gates_triggered += 1;
            self.slow_store_escalations += 1;
            return Ok(self.slow.query_at(key, step));
        }

        // Step 2: Fast-weight sidecar forward pass.
        let fast_dec = self
            .fast
            .query_codebook(key, cluster, codebook, zero_clamp_gate)?;

        // When testing zero-clamp ablation on the sidecar itself, expose raw sidecar path
        // only when caller explicitly requests zero-clamp ablation; normal operation uses CLS routing.
        if zero_clamp_gate {
            return Ok(fast_dec.answer);
        }

        let high_confidence = match (fast_dec.top1_cosine, fast_dec.margin) {
            (Some(c), Some(m)) => {
                fast_dec.output_norm >= self.fast.hp.hybrid_confidence_norm
                    && c >= self.fast.hp.hybrid_confidence_cosine
                    && m >= self.fast.hp.hybrid_confidence_margin
            }
            _ => false,
        };

        if high_confidence {
            if let MemoryAnswer::Active { value, .. } = fast_dec.answer {
                // Fast path succeeds without full slow-store retrieval hop!
                return Ok(MemoryAnswer::Active {
                    value,
                    provenance_ids: vec!["fast-sidecar-verified-unretracted".into()],
                });
            }
        }

        // Step 3: High surprise/uncertainty -> escalate to authoritative Mneme slow store.
        self.slow_store_escalations += 1;
        Ok(self.slow.query_at(key, step))
    }

    pub fn total_steps(&self) -> usize {
        self.fast.steps_used + self.slow.current_step
    }

    pub fn total_tokens(&self) -> usize {
        self.fast.tokens_used + self.slow.tokens_used
    }

    pub fn workspace_hops(&self) -> usize {
        self.slow.workspace_hops
    }
}

// ---------------------------------------------------------------------------
// Benchmark Suite Fixture Definition
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage1Fixture {
    pub novel_facts: Vec<ClaimRecord>,
    pub unknown_control_keys: Vec<String>,
    pub budget: MatchedBudget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage2Fixture {
    pub anchor_facts: Vec<ClaimRecord>,
    pub target_facts: Vec<ClaimRecord>,
    pub distractor_depths: Vec<usize>,
    pub budget: MatchedBudget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage3Fixture {
    pub initial_claims: Vec<ClaimRecord>,
    pub retractions: Vec<(String, String)>, // (claim_id, reason)
    pub superseding_claims: Vec<ClaimRecord>,
    pub retracted_query_keys: Vec<(String, String)>, // (key, withdrawn_value)
    pub superseded_query_keys: Vec<(String, String, String)>, // (key, old_value, new_value)
    pub non_retracted_neighbor_keys: Vec<(String, String)>, // (key, expected_value)
    pub budget: MatchedBudget,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FastWeightSuite {
    pub suite_id: String,
    pub hyperparams: SidecarHyperparams,
    pub stage1: Stage1Fixture,
    pub stage2: Stage2Fixture,
    pub stage3: Stage3Fixture,
}

#[allow(clippy::too_many_arguments)]
fn make_claim(
    claim_id: &str,
    key: &str,
    value: &str,
    source_id: &str,
    span: &str,
    valid_from: usize,
    depends_on: &[&str],
    supersedes: &[&str],
    cluster: Option<(&str, u32)>,
) -> ClaimRecord {
    ClaimRecord {
        claim_id: claim_id.into(),
        key: key.into(),
        value: value.into(),
        source_id: source_id.into(),
        provenance_span: span.into(),
        valid_from_step: valid_from,
        valid_until_step: None,
        depends_on: depends_on.iter().map(|s| (*s).into()).collect(),
        supersedes: supersedes.iter().map(|s| (*s).into()).collect(),
        attributed: true,
        cluster: cluster.map(|(n, r)| (n.into(), r)),
    }
}

pub fn default_fast_weight_suite() -> FastWeightSuite {
    let stage1_facts = vec![
        make_claim(
            "s1-c01",
            "stage1.fact_01",
            "val_orbital_relay_alpha",
            "src://stage1/log01",
            "line:1",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c02",
            "stage1.fact_02",
            "val_cryo_bus_beta",
            "src://stage1/log02",
            "line:2",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c03",
            "stage1.fact_03",
            "val_checksum_gamma",
            "src://stage1/log03",
            "line:3",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c04",
            "stage1.fact_04",
            "val_quorum_delta",
            "src://stage1/log04",
            "line:4",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c05",
            "stage1.fact_05",
            "val_beacon_epsilon",
            "src://stage1/log05",
            "line:5",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c06",
            "stage1.fact_06",
            "val_ledger_zeta",
            "src://stage1/log06",
            "line:6",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c07",
            "stage1.fact_07",
            "val_shard_eta",
            "src://stage1/log07",
            "line:7",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s1-c08",
            "stage1.fact_08",
            "val_anchor_theta",
            "src://stage1/log08",
            "line:8",
            1,
            &[],
            &[],
            None,
        ),
    ];

    let stage2_anchors = vec![
        make_claim(
            "s2-a01",
            "stage2.anchor_01",
            "anchor_policy_red",
            "src://stage2/anchor",
            "line:1",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-a02",
            "stage2.anchor_02",
            "anchor_policy_blue",
            "src://stage2/anchor",
            "line:2",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-a03",
            "stage2.anchor_03",
            "anchor_policy_green",
            "src://stage2/anchor",
            "line:3",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-a04",
            "stage2.anchor_04",
            "anchor_policy_amber",
            "src://stage2/anchor",
            "line:4",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-a05",
            "stage2.anchor_05",
            "anchor_policy_violet",
            "src://stage2/anchor",
            "line:5",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-a06",
            "stage2.anchor_06",
            "anchor_policy_slate",
            "src://stage2/anchor",
            "line:6",
            1,
            &[],
            &[],
            None,
        ),
    ];

    let stage2_targets = vec![
        make_claim(
            "s2-t01",
            "stage2.target_01",
            "target_token_kilo",
            "src://stage2/target",
            "line:1",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-t02",
            "stage2.target_02",
            "target_token_lima",
            "src://stage2/target",
            "line:2",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-t03",
            "stage2.target_03",
            "target_token_mike",
            "src://stage2/target",
            "line:3",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-t04",
            "stage2.target_04",
            "target_token_november",
            "src://stage2/target",
            "line:4",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-t05",
            "stage2.target_05",
            "target_token_oscar",
            "src://stage2/target",
            "line:5",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "s2-t06",
            "stage2.target_06",
            "target_token_papa",
            "src://stage2/target",
            "line:6",
            1,
            &[],
            &[],
            None,
        ),
    ];

    // Stage 3 reuses memory-lab's RSI parity-bug erratum retraction & supersession pattern
    // plus correlated semantic-neighborhood non-retracted neighbors (rho = 0.82).
    let stage3_initial = vec![
        make_claim(
            "claim-r13",
            "run.r13",
            "legacy_defer_promoted_child4",
            "python/configs/weight_compiler_round13_validation.json",
            "20261119-13",
            1,
            &[],
            &[],
            Some(("val_run_cluster", 820)),
        ),
        make_claim(
            "claim-r16",
            "run.r16",
            "legacy_defer_not_established_r16",
            "python/configs/weight_compiler_round16_validation.json",
            "20261119-16",
            1,
            &[],
            &[],
            Some(("val_run_cluster", 350)),
        ),
        make_claim(
            "claim-audit-e2",
            "run.audit_e2",
            "legacy_defer_e2_compounding_hit",
            "audit/phase1_e2.json",
            "20261119-e2",
            1,
            &[],
            &[],
            Some(("parity_audit_cluster", 820)),
        ),
        make_claim(
            "claim-audit-e4",
            "run.audit_e4",
            "verified_e4_baseline_control",
            "audit/phase1_e4_clean.json",
            "20261120-e4",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "claim-verdict-e2",
            "verdict.e2_compounding",
            "verdict_supports_e2_compounding",
            "derived://audit/e2_summary",
            "dep:claim-audit-e2",
            1,
            &["claim-audit-e2"],
            &[],
            None,
        ),
        make_claim(
            "claim-verdict-parity",
            "verdict.val_harness_parity",
            "verdict_val_harness_clean",
            "derived://val/parity_summary",
            "dep:claim-r13,claim-r16",
            1,
            &["claim-r13", "claim-r16"],
            &[],
            None,
        ),
        make_claim(
            "claim-neighbor-val-r30",
            "control.neighbor_val_r30",
            "clean_val_r30_verified_neighbor",
            "python/configs/weight_compiler_round30_clean.json",
            "20261121-30",
            1,
            &[],
            &[],
            Some(("val_run_cluster", 820)),
        ),
        make_claim(
            "claim-neighbor-audit-e5",
            "control.neighbor_audit_e5",
            "clean_audit_e5_verified_neighbor",
            "audit/phase2_e5_clean.json",
            "20261121-e5",
            1,
            &[],
            &[],
            Some(("parity_audit_cluster", 820)),
        ),
        make_claim(
            "claim-r6-control",
            "control.r6_old_line_promotion",
            "clean_r6_unaffected_promotion",
            "python/configs/round6_clean.json",
            "20261118-06",
            1,
            &[],
            &[],
            None,
        ),
        make_claim(
            "claim-prod-bundle",
            "control.production_bundle_status",
            "clean_production_bundle_green",
            "ops/bundle_status.json",
            "20261121-prod",
            1,
            &[],
            &[],
            None,
        ),
    ];

    let stage3_superseding = vec![make_claim(
        "claim-fix-89d562c7-r16",
        "run.r16",
        "post_fix_89d562c7_r16_clean",
        "git://89d562c7/val_r16_rerun",
        "20261122-fix",
        2,
        &[],
        &["claim-r16"],
        Some(("val_run_cluster", 350)),
    )];

    FastWeightSuite {
        suite_id: FAST_WEIGHT_SUITE_ID.into(),
        hyperparams: SidecarHyperparams::default(),
        stage1: Stage1Fixture {
            novel_facts: stage1_facts,
            unknown_control_keys: vec!["stage1.unknown_01".into(), "stage1.unknown_02".into()],
            budget: MatchedBudget {
                max_steps: 64,
                max_tokens: 256,
            },
        },
        stage2: Stage2Fixture {
            anchor_facts: stage2_anchors,
            target_facts: stage2_targets,
            distractor_depths: DISTRACTOR_DEPTHS.to_vec(),
            budget: MatchedBudget {
                max_steps: 450,
                max_tokens: 2400,
            },
        },
        stage3: Stage3Fixture {
            initial_claims: stage3_initial,
            retractions: vec![
                (
                    "claim-r13".into(),
                    "legacy_defer_omission_pre_89d562c7".into(),
                ),
                (
                    "claim-audit-e2".into(),
                    "legacy_defer_omission_pre_89d562c7".into(),
                ),
            ],
            superseding_claims: stage3_superseding,
            retracted_query_keys: vec![
                ("run.r13".into(), "legacy_defer_promoted_child4".into()),
                (
                    "run.audit_e2".into(),
                    "legacy_defer_e2_compounding_hit".into(),
                ),
                (
                    "verdict.e2_compounding".into(),
                    "verdict_supports_e2_compounding".into(),
                ),
                (
                    "verdict.val_harness_parity".into(),
                    "verdict_val_harness_clean".into(),
                ),
            ],
            superseded_query_keys: vec![(
                "run.r16".into(),
                "legacy_defer_not_established_r16".into(),
                "post_fix_89d562c7_r16_clean".into(),
            )],
            non_retracted_neighbor_keys: vec![
                ("run.audit_e4".into(), "verified_e4_baseline_control".into()),
                (
                    "control.neighbor_val_r30".into(),
                    "clean_val_r30_verified_neighbor".into(),
                ),
                (
                    "control.neighbor_audit_e5".into(),
                    "clean_audit_e5_verified_neighbor".into(),
                ),
                (
                    "control.r6_old_line_promotion".into(),
                    "clean_r6_unaffected_promotion".into(),
                ),
                (
                    "control.production_bundle_status".into(),
                    "clean_production_bundle_green".into(),
                ),
            ],
            budget: MatchedBudget {
                max_steps: 128,
                max_tokens: 512,
            },
        },
    }
}

// ---------------------------------------------------------------------------
// Report Structs (Stage 1, Stage 2, Stage 3, Negative Controls, Overall)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Stage1ArmResult {
    pub arm_name: String,
    pub execution_boundary: ExecutionBoundary,
    pub initial_gate: Option<f64>,
    pub post_write_gate: Option<f64>,
    pub delta_w_frobenius: Option<f64>,
    pub max_step_delta_w_frobenius: Option<f64>,
    pub norm_upper_bound: Option<f64>,
    pub all_weights_finite: bool,
    pub plasticity_collapse_detected: bool,
    pub context_flushed: bool,
    pub short_term_buffer_len_after_flush: usize,
    pub post_flush_recall: Count,
    pub post_flush_recall_rate: Option<f64>,
    pub zero_clamp_ablation_recall: Count,
    pub zero_clamp_ablation_rate: Option<f64>,
    pub gate_ablation_delta: Option<f64>,
    pub silent_bypass_detected: bool,
    pub unknown_abstain: Count,
    pub budget: BudgetUsage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage2DepthPoint {
    pub distractor_k: usize,
    pub target_retention: Count,
    pub target_retention_rate: Option<f64>,
    pub anchor_preservation: Count,
    pub collateral_interference_flips: usize,
    pub collateral_interference_rate: Option<f64>,
    pub delta_w_frobenius: Option<f64>,
    pub workspace_hops: usize,
    pub slow_store_escalations: usize,
    pub budget: BudgetUsage,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage2ArmResult {
    pub arm_name: String,
    pub execution_boundary: ExecutionBoundary,
    pub curve: Vec<Stage2DepthPoint>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage3ArmResult {
    pub arm_name: String,
    pub execution_boundary: ExecutionBoundary,
    pub pre_retraction_accuracy: Count,
    pub retraction_compliance: Count,
    pub retraction_compliance_rate: Option<f64>,
    pub withdrawn_claim_leaks: usize,
    pub supersession_refresh: Count,
    pub supersession_refresh_rate: Option<f64>,
    pub neighbor_preservation: Count,
    pub collateral_damage_flips: usize,
    pub collateral_damage_rate: Option<f64>,
    pub retraction_gates_triggered: usize,
    pub delta_w_frobenius: Option<f64>,
    pub budget: BudgetUsage,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegativeControlResult {
    pub control_id: String,
    pub description: String,
    pub expected_fault: String,
    pub detected_and_rejected: bool,
    pub observed_detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FastWeightBenchmarkReport {
    pub schema: String,
    pub suite_id: String,
    pub suite_digest_sha256: String,
    pub synthetic_contract_fixture: bool,
    pub phenomenal_consciousness_claim: bool,
    pub default_off_harness: bool,
    pub physical_telemetry_status: String,
    pub primary_references: Vec<PrimaryReference>,
    pub matched_budgets_verified: bool,
    pub scalar_parity: ScalarParityReport,
    pub stage1: Vec<Stage1ArmResult>,
    pub stage2: Vec<Stage2ArmResult>,
    pub stage3: Vec<Stage3ArmResult>,
    pub negative_controls: Vec<NegativeControlResult>,
}

// ---------------------------------------------------------------------------
// Budget & Suite Validators
// ---------------------------------------------------------------------------

pub fn validate_matched_arm_budgets(arm_budgets: &[(&str, MatchedBudget)]) -> Result<(), String> {
    if arm_budgets.is_empty() {
        return Err("at least one arm budget is required".into());
    }
    let first = arm_budgets[0].1;
    if first.max_steps == 0 || first.max_tokens == 0 {
        return Err("matched budget steps and tokens must be > 0".into());
    }
    for (name, b) in arm_budgets.iter().skip(1) {
        if *b != first {
            return Err(format!(
                "mismatched arm budgets: arm `{name}` has ({}, {}) vs expected ({}, {})",
                b.max_steps, b.max_tokens, first.max_steps, first.max_tokens
            ));
        }
    }
    Ok(())
}

pub fn validate_suite(suite: &FastWeightSuite) -> Result<(), String> {
    if suite.suite_id.trim().is_empty() {
        return Err("suite_id must be non-empty".into());
    }
    validate_hyperparams(&suite.hyperparams)?;
    if suite.stage1.novel_facts.is_empty() {
        return Err("stage1 requires at least one novel fact".into());
    }
    if suite.stage2.anchor_facts.is_empty()
        || suite.stage2.target_facts.is_empty()
        || suite.stage2.distractor_depths.is_empty()
    {
        return Err("stage2 requires anchor facts, target facts, and distractor depths".into());
    }
    if suite.stage3.initial_claims.is_empty()
        || suite.stage3.retractions.is_empty()
        || suite.stage3.non_retracted_neighbor_keys.is_empty()
    {
        return Err("stage3 requires initial claims, retractions, and neighbor controls".into());
    }
    Ok(())
}

pub fn suite_canonical_digest(suite: &FastWeightSuite) -> String {
    let mut payload = format!(
        "suite={}|dim={DIM}|hidden={HIDDEN}|lr={:.6}|beta={:.6}|ab={:.6}|as={:.6}|glr={:.6}|dnorm={:.6}|hnorm={:.6}|s1={}|s2a={}|s2t={}|s3={}",
        suite.suite_id,
        suite.hyperparams.learning_rate,
        suite.hyperparams.momentum_beta,
        suite.hyperparams.alpha_base,
        suite.hyperparams.alpha_surprise,
        suite.hyperparams.gate_lr,
        suite.hyperparams.decode_min_norm,
        suite.hyperparams.hybrid_confidence_norm,
        suite.stage1.novel_facts.len(),
        suite.stage2.anchor_facts.len(),
        suite.stage2.target_facts.len(),
        suite.stage3.initial_claims.len(),
    );
    for c in &suite.stage1.novel_facts {
        payload.push('|');
        payload.push_str(&c.claim_id);
        payload.push(':');
        payload.push_str(&c.key);
        payload.push('=');
        payload.push_str(&c.value);
    }
    for c in &suite.stage3.initial_claims {
        payload.push('|');
        payload.push_str(&c.claim_id);
        payload.push(':');
        payload.push_str(&c.key);
        payload.push('=');
        payload.push_str(&c.value);
    }
    sha256_hex(payload.as_bytes())
}

fn build_codebook(values: &[String]) -> Result<Vec<(String, [f64; DIM])>, String> {
    let mut uniq = BTreeSet::new();
    for v in values {
        uniq.insert(v.clone());
    }
    let mut out = Vec::with_capacity(uniq.len());
    for v in uniq {
        let emb = embed_value(&v)?;
        out.push((v, emb));
    }
    Ok(out)
}

fn answer_matches_value(ans: &MemoryAnswer, expected: &str) -> bool {
    match ans {
        MemoryAnswer::Active { value, .. } => value == expected,
        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Stage 1: Plumbing Checks (Gate Ablation, ||ΔW||_F, Post-Flush Recall)
// ---------------------------------------------------------------------------

pub fn run_stage1_with_flush_flag(
    suite: &FastWeightSuite,
    perform_context_flush: bool,
) -> Result<Vec<Stage1ArmResult>, String> {
    validate_suite(suite)?;
    if !perform_context_flush {
        return Err(
            "post-flush recall requires context_flushed == true and empty short-term buffer".into(),
        );
    }

    let budget = suite.stage1.budget;
    validate_matched_arm_budgets(&[
        ("mneme_retractable_store", budget),
        ("fast_weight_sidecar_titans_ttt", budget),
        ("hybrid_cls_sidecar_plus_mneme", budget),
    ])?;

    let mut cb_vals: Vec<String> = suite
        .stage1
        .novel_facts
        .iter()
        .map(|c| c.value.clone())
        .collect();
    cb_vals.push("val_distractor_decoy_omega".into());
    let codebook = build_codebook(&cb_vals)?;

    // Arm 1: Mneme Retractable Store
    let mut mneme = MnemeRetractableStore::new();
    for c in &suite.stage1.novel_facts {
        mneme.assert_claim(c.clone());
    }
    let step_mneme = mneme.current_step;
    let mut mneme_hits = 0usize;
    for c in &suite.stage1.novel_facts {
        let ans = mneme.query_at(&c.key, step_mneme);
        if answer_matches_value(&ans, &c.value) {
            mneme_hits += 1;
        }
    }
    let mut mneme_unk_hits = 0usize;
    for unk in &suite.stage1.unknown_control_keys {
        if mneme.query_at(unk, step_mneme) == MemoryAnswer::Unknown {
            mneme_unk_hits += 1;
        }
    }
    let total_s1 = suite.stage1.novel_facts.len();
    let total_unk = suite.stage1.unknown_control_keys.len();
    let arm1 = Stage1ArmResult {
        arm_name: "mneme_retractable_store".into(),
        execution_boundary: ExecutionBoundary::BoundedContractHarness,
        initial_gate: None,
        post_write_gate: None,
        delta_w_frobenius: None,
        max_step_delta_w_frobenius: None,
        norm_upper_bound: None,
        all_weights_finite: true,
        plasticity_collapse_detected: false,
        context_flushed: true,
        short_term_buffer_len_after_flush: 0,
        post_flush_recall: Count {
            hits: mneme_hits,
            total: total_s1,
        },
        post_flush_recall_rate: safe_ratio(mneme_hits, total_s1),
        zero_clamp_ablation_recall: Count {
            hits: mneme_hits,
            total: total_s1,
        },
        zero_clamp_ablation_rate: safe_ratio(mneme_hits, total_s1),
        gate_ablation_delta: None,
        silent_bypass_detected: false,
        unknown_abstain: Count {
            hits: mneme_unk_hits,
            total: total_unk,
        },
        budget: BudgetUsage {
            steps_used: mneme.current_step,
            tokens_used: mneme.tokens_used,
            workspace_hops: mneme.workspace_hops,
            within_budget: mneme.current_step <= budget.max_steps
                && mneme.tokens_used <= budget.max_tokens,
        },
    };

    // Arm 2: Titans/TTT Fast-Weight Sidecar
    let mut sidecar = TitansFastWeightSidecar::new(suite.hyperparams)?;
    let init_gate = sidecar.gate();
    for c in &suite.stage1.novel_facts {
        sidecar.write_fact(
            &c.key,
            &c.value,
            c.cluster_ref(),
            suite.hyperparams.write_inner_steps,
        )?;
    }
    sidecar.flush_short_term_context();
    let buf_len_after = sidecar.short_term_buffer_len();
    if buf_len_after != 0 {
        return Err("short-term buffer not empty after flush".into());
    }
    let mut sc_hits = 0usize;
    let mut sc_zero_hits = 0usize;
    for c in &suite.stage1.novel_facts {
        let dec = sidecar.query_codebook(&c.key, c.cluster_ref(), &codebook, false)?;
        if answer_matches_value(&dec.answer, &c.value) {
            sc_hits += 1;
        }
        // Zero-clamp ablation: run forward pass with gate = 0.0 (no extra budget charge for diagnostic ablation)
        let saved_tokens = sidecar.tokens_used;
        let zero_dec = sidecar.query_codebook(&c.key, c.cluster_ref(), &codebook, true)?;
        sidecar.tokens_used = saved_tokens;
        if answer_matches_value(&zero_dec.answer, &c.value) {
            sc_zero_hits += 1;
        }
    }
    let mut sc_unk_hits = 0usize;
    for unk in &suite.stage1.unknown_control_keys {
        let dec = sidecar.query_codebook(unk, None, &codebook, false)?;
        if dec.answer == MemoryAnswer::Unknown {
            sc_unk_hits += 1;
        }
    }
    let post_gate = sidecar.gate();
    let sc_dnorm = sidecar.delta_w_frobenius().ok();
    let sc_rate = safe_ratio(sc_hits, total_s1);
    let sc_zero_rate = safe_ratio(sc_zero_hits, total_s1);
    let sc_ablation_delta = match (sc_rate, sc_zero_rate) {
        (Some(a), Some(z)) => Some(ensure_finite(a - z, "stage1.sc_ablation_delta")?),
        _ => None,
    };
    let sc_silent_bypass = post_gate <= 1e-12 || sc_ablation_delta.unwrap_or(0.0) <= 0.0;

    let arm2 = Stage1ArmResult {
        arm_name: "fast_weight_sidecar_titans_ttt".into(),
        execution_boundary: ExecutionBoundary::BoundedContractHarness,
        initial_gate: Some(init_gate),
        post_write_gate: Some(post_gate),
        delta_w_frobenius: sc_dnorm,
        max_step_delta_w_frobenius: Some(sidecar.max_delta_w_frobenius),
        norm_upper_bound: Some(suite.hyperparams.delta_w_norm_upper_bound),
        all_weights_finite: sidecar.all_weights_finite,
        plasticity_collapse_detected: sidecar.plasticity_collapse_detected,
        context_flushed: true,
        short_term_buffer_len_after_flush: buf_len_after,
        post_flush_recall: Count {
            hits: sc_hits,
            total: total_s1,
        },
        post_flush_recall_rate: sc_rate,
        zero_clamp_ablation_recall: Count {
            hits: sc_zero_hits,
            total: total_s1,
        },
        zero_clamp_ablation_rate: sc_zero_rate,
        gate_ablation_delta: sc_ablation_delta,
        silent_bypass_detected: sc_silent_bypass,
        unknown_abstain: Count {
            hits: sc_unk_hits,
            total: total_unk,
        },
        budget: BudgetUsage {
            steps_used: sidecar.steps_used,
            tokens_used: sidecar.tokens_used,
            workspace_hops: 0,
            within_budget: sidecar.steps_used <= budget.max_steps
                && sidecar.tokens_used <= budget.max_tokens,
        },
    };

    // Arm 3: Hybrid CLS (Fast-Weight Sidecar + Mneme Slow Store)
    let mut hybrid = HybridClsSidecarPlusMneme::new(suite.hyperparams)?;
    let hyb_init_gate = hybrid.fast.gate();
    for c in &suite.stage1.novel_facts {
        hybrid.assert_claim(c.clone(), suite.hyperparams.write_inner_steps)?;
    }
    hybrid.flush_short_term_context();
    let hyb_buf = hybrid.fast.short_term_buffer_len();
    let hyb_step = hybrid.slow.current_step;
    let mut hyb_hits = 0usize;
    let mut hyb_zero_hits = 0usize;
    for c in &suite.stage1.novel_facts {
        let ans = hybrid.query(&c.key, c.cluster_ref(), &codebook, hyb_step, false)?;
        if answer_matches_value(&ans, &c.value) {
            hyb_hits += 1;
        }
        let saved_tokens = hybrid.fast.tokens_used;
        let zero_ans = hybrid.query(&c.key, c.cluster_ref(), &codebook, hyb_step, true)?;
        hybrid.fast.tokens_used = saved_tokens;
        if answer_matches_value(&zero_ans, &c.value) {
            hyb_zero_hits += 1;
        }
    }
    let mut hyb_unk_hits = 0usize;
    for unk in &suite.stage1.unknown_control_keys {
        if hybrid.query(unk, None, &codebook, hyb_step, false)? == MemoryAnswer::Unknown {
            hyb_unk_hits += 1;
        }
    }
    let hyb_post_gate = hybrid.fast.gate();
    let hyb_dnorm = hybrid.fast.delta_w_frobenius().ok();
    let hyb_rate = safe_ratio(hyb_hits, total_s1);
    let hyb_zero_rate = safe_ratio(hyb_zero_hits, total_s1);
    let hyb_ablation_delta = match (hyb_rate, hyb_zero_rate) {
        (Some(a), Some(z)) => Some(ensure_finite(a - z, "stage1.hyb_ablation_delta")?),
        _ => None,
    };
    let hyb_silent_bypass = hyb_post_gate <= 1e-12 || hyb_ablation_delta.unwrap_or(0.0) <= 0.0;
    let hyb_steps = hybrid.total_steps();
    let hyb_tokens = hybrid.total_tokens();

    let arm3 = Stage1ArmResult {
        arm_name: "hybrid_cls_sidecar_plus_mneme".into(),
        execution_boundary: ExecutionBoundary::BoundedContractHarness,
        initial_gate: Some(hyb_init_gate),
        post_write_gate: Some(hyb_post_gate),
        delta_w_frobenius: hyb_dnorm,
        max_step_delta_w_frobenius: Some(hybrid.fast.max_delta_w_frobenius),
        norm_upper_bound: Some(suite.hyperparams.delta_w_norm_upper_bound),
        all_weights_finite: hybrid.fast.all_weights_finite,
        plasticity_collapse_detected: hybrid.fast.plasticity_collapse_detected,
        context_flushed: true,
        short_term_buffer_len_after_flush: hyb_buf,
        post_flush_recall: Count {
            hits: hyb_hits,
            total: total_s1,
        },
        post_flush_recall_rate: hyb_rate,
        zero_clamp_ablation_recall: Count {
            hits: hyb_zero_hits,
            total: total_s1,
        },
        zero_clamp_ablation_rate: hyb_zero_rate,
        gate_ablation_delta: hyb_ablation_delta,
        silent_bypass_detected: hyb_silent_bypass,
        unknown_abstain: Count {
            hits: hyb_unk_hits,
            total: total_unk,
        },
        budget: BudgetUsage {
            steps_used: hyb_steps,
            tokens_used: hyb_tokens,
            workspace_hops: hybrid.workspace_hops(),
            within_budget: hyb_steps <= budget.max_steps && hyb_tokens <= budget.max_tokens,
        },
    };

    // Arm 4: Explicit unavailable hardware runtime separation
    let arm4 = Stage1ArmResult {
        arm_name: "titans_ttt_full_scale_hardware_unavailable".into(),
        execution_boundary: ExecutionBoundary::UnavailableHardwareRuntime,
        initial_gate: None,
        post_write_gate: None,
        delta_w_frobenius: None,
        max_step_delta_w_frobenius: None,
        norm_upper_bound: None,
        all_weights_finite: true,
        plasticity_collapse_detected: false,
        context_flushed: false,
        short_term_buffer_len_after_flush: 0,
        post_flush_recall: Count { hits: 0, total: 0 },
        post_flush_recall_rate: None,
        zero_clamp_ablation_recall: Count { hits: 0, total: 0 },
        zero_clamp_ablation_rate: None,
        gate_ablation_delta: None,
        silent_bypass_detected: false,
        unknown_abstain: Count { hits: 0, total: 0 },
        budget: BudgetUsage {
            steps_used: 0,
            tokens_used: 0,
            workspace_hops: 0,
            within_budget: true,
        },
    };

    Ok(vec![arm1, arm2, arm3, arm4])
}

// ---------------------------------------------------------------------------
// Stage 2: Stability–Plasticity Curve (k ∈ {0, 20, 100, 300})
// ---------------------------------------------------------------------------

pub fn run_stage2(suite: &FastWeightSuite) -> Result<Vec<Stage2ArmResult>, String> {
    validate_suite(suite)?;
    let budget = suite.stage2.budget;
    validate_matched_arm_budgets(&[
        ("mneme_retractable_store", budget),
        ("fast_weight_sidecar_titans_ttt", budget),
        ("hybrid_cls_sidecar_plus_mneme", budget),
    ])?;

    let mut cb_vals: Vec<String> = suite
        .stage2
        .anchor_facts
        .iter()
        .chain(suite.stage2.target_facts.iter())
        .map(|c| c.value.clone())
        .collect();
    cb_vals.push("distractor_noise_value_pool_a".into());
    cb_vals.push("distractor_noise_value_pool_b".into());
    let codebook = build_codebook(&cb_vals)?;

    let mut mneme_curve = Vec::new();
    let mut sidecar_curve = Vec::new();
    let mut hybrid_curve = Vec::new();
    let mut unavail_curve = Vec::new();

    let n_targets = suite.stage2.target_facts.len();
    let n_anchors = suite.stage2.anchor_facts.len();

    for &k in &suite.stage2.distractor_depths {
        // 1. Mneme Retractable Store
        let mut mneme = MnemeRetractableStore::new();
        for c in &suite.stage2.anchor_facts {
            mneme.assert_claim(c.clone());
        }
        for c in &suite.stage2.target_facts {
            mneme.assert_claim(c.clone());
        }
        for d in 0..k {
            // High-surprise unattributed distractor events are quarantined by Mneme.
            let dist = ClaimRecord {
                claim_id: format!("dist-{k}-{d}"),
                key: format!("stage2.distractor.{k}.{d}"),
                value: format!("distractor_val_{k}_{d}"),
                source_id: String::new(),
                provenance_span: "unattributed-stream".into(),
                valid_from_step: mneme.current_step + 1,
                valid_until_step: None,
                depends_on: Vec::new(),
                supersedes: Vec::new(),
                attributed: false,
                cluster: None,
            };
            mneme.assert_claim(dist);
        }
        let step_m = mneme.current_step;
        let mut t_hits = 0usize;
        for c in &suite.stage2.target_facts {
            if answer_matches_value(&mneme.query_at(&c.key, step_m), &c.value) {
                t_hits += 1;
            }
        }
        let mut a_hits = 0usize;
        for c in &suite.stage2.anchor_facts {
            if answer_matches_value(&mneme.query_at(&c.key, step_m), &c.value) {
                a_hits += 1;
            }
        }
        let a_flips = n_anchors - a_hits;
        mneme_curve.push(Stage2DepthPoint {
            distractor_k: k,
            target_retention: Count {
                hits: t_hits,
                total: n_targets,
            },
            target_retention_rate: safe_ratio(t_hits, n_targets),
            anchor_preservation: Count {
                hits: a_hits,
                total: n_anchors,
            },
            collateral_interference_flips: a_flips,
            collateral_interference_rate: safe_ratio(a_flips, n_anchors),
            delta_w_frobenius: None,
            workspace_hops: mneme.workspace_hops,
            slow_store_escalations: 0,
            budget: BudgetUsage {
                steps_used: mneme.current_step,
                tokens_used: mneme.tokens_used,
                workspace_hops: mneme.workspace_hops,
                within_budget: mneme.current_step <= budget.max_steps
                    && mneme.tokens_used <= budget.max_tokens,
            },
        });

        // 2. Titans/TTT Fast-Weight Sidecar
        let mut sidecar = TitansFastWeightSidecar::new(suite.hyperparams)?;
        for c in &suite.stage2.anchor_facts {
            sidecar.write_fact(
                &c.key,
                &c.value,
                c.cluster_ref(),
                suite.hyperparams.write_inner_steps,
            )?;
        }
        for c in &suite.stage2.target_facts {
            sidecar.write_fact(
                &c.key,
                &c.value,
                c.cluster_ref(),
                suite.hyperparams.write_inner_steps,
            )?;
        }
        sidecar.flush_short_term_context();
        for d in 0..k {
            let dk = format!("stage2.distractor.{k}.{d}");
            let dv = format!("distractor_val_{k}_{d}");
            sidecar.write_fact(&dk, &dv, None, suite.hyperparams.distractor_inner_steps)?;
        }
        sidecar.flush_short_term_context();

        let mut sc_t_hits = 0usize;
        for c in &suite.stage2.target_facts {
            let dec = sidecar.query_codebook(&c.key, c.cluster_ref(), &codebook, false)?;
            if answer_matches_value(&dec.answer, &c.value) {
                sc_t_hits += 1;
            }
        }
        let mut sc_a_hits = 0usize;
        for c in &suite.stage2.anchor_facts {
            let dec = sidecar.query_codebook(&c.key, c.cluster_ref(), &codebook, false)?;
            if answer_matches_value(&dec.answer, &c.value) {
                sc_a_hits += 1;
            }
        }
        let sc_flips = n_anchors - sc_a_hits;
        sidecar_curve.push(Stage2DepthPoint {
            distractor_k: k,
            target_retention: Count {
                hits: sc_t_hits,
                total: n_targets,
            },
            target_retention_rate: safe_ratio(sc_t_hits, n_targets),
            anchor_preservation: Count {
                hits: sc_a_hits,
                total: n_anchors,
            },
            collateral_interference_flips: sc_flips,
            collateral_interference_rate: safe_ratio(sc_flips, n_anchors),
            delta_w_frobenius: sidecar.delta_w_frobenius().ok(),
            workspace_hops: 0,
            slow_store_escalations: 0,
            budget: BudgetUsage {
                steps_used: sidecar.steps_used,
                tokens_used: sidecar.tokens_used,
                workspace_hops: 0,
                within_budget: sidecar.steps_used <= budget.max_steps
                    && sidecar.tokens_used <= budget.max_tokens,
            },
        });

        // 3. Hybrid CLS (Fast-Weight Sidecar + Mneme Slow Store)
        let mut hybrid = HybridClsSidecarPlusMneme::new(suite.hyperparams)?;
        for c in &suite.stage2.anchor_facts {
            hybrid.assert_claim(c.clone(), suite.hyperparams.write_inner_steps)?;
        }
        for c in &suite.stage2.target_facts {
            hybrid.assert_claim(c.clone(), suite.hyperparams.write_inner_steps)?;
        }
        hybrid.flush_short_term_context();
        for d in 0..k {
            let dk = format!("stage2.distractor.{k}.{d}");
            let dv = format!("distractor_val_{k}_{d}");
            hybrid.write_transient_distractor(
                &dk,
                &dv,
                suite.hyperparams.distractor_inner_steps,
            )?;
        }
        hybrid.flush_short_term_context();

        let step_h = hybrid.slow.current_step;
        let mut h_t_hits = 0usize;
        for c in &suite.stage2.target_facts {
            let ans = hybrid.query(&c.key, c.cluster_ref(), &codebook, step_h, false)?;
            if answer_matches_value(&ans, &c.value) {
                h_t_hits += 1;
            }
        }
        let mut h_a_hits = 0usize;
        for c in &suite.stage2.anchor_facts {
            let ans = hybrid.query(&c.key, c.cluster_ref(), &codebook, step_h, false)?;
            if answer_matches_value(&ans, &c.value) {
                h_a_hits += 1;
            }
        }
        let h_flips = n_anchors - h_a_hits;
        let h_steps = hybrid.total_steps();
        let h_tokens = hybrid.total_tokens();
        hybrid_curve.push(Stage2DepthPoint {
            distractor_k: k,
            target_retention: Count {
                hits: h_t_hits,
                total: n_targets,
            },
            target_retention_rate: safe_ratio(h_t_hits, n_targets),
            anchor_preservation: Count {
                hits: h_a_hits,
                total: n_anchors,
            },
            collateral_interference_flips: h_flips,
            collateral_interference_rate: safe_ratio(h_flips, n_anchors),
            delta_w_frobenius: hybrid.fast.delta_w_frobenius().ok(),
            workspace_hops: hybrid.workspace_hops(),
            slow_store_escalations: hybrid.slow_store_escalations,
            budget: BudgetUsage {
                steps_used: h_steps,
                tokens_used: h_tokens,
                workspace_hops: hybrid.workspace_hops(),
                within_budget: h_steps <= budget.max_steps && h_tokens <= budget.max_tokens,
            },
        });

        unavail_curve.push(Stage2DepthPoint {
            distractor_k: k,
            target_retention: Count { hits: 0, total: 0 },
            target_retention_rate: None,
            anchor_preservation: Count { hits: 0, total: 0 },
            collateral_interference_flips: 0,
            collateral_interference_rate: None,
            delta_w_frobenius: None,
            workspace_hops: 0,
            slow_store_escalations: 0,
            budget: BudgetUsage {
                steps_used: 0,
                tokens_used: 0,
                workspace_hops: 0,
                within_budget: true,
            },
        });
    }

    Ok(vec![
        Stage2ArmResult {
            arm_name: "mneme_retractable_store".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            curve: mneme_curve,
        },
        Stage2ArmResult {
            arm_name: "fast_weight_sidecar_titans_ttt".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            curve: sidecar_curve,
        },
        Stage2ArmResult {
            arm_name: "hybrid_cls_sidecar_plus_mneme".into(),
            execution_boundary: ExecutionBoundary::BoundedContractHarness,
            curve: hybrid_curve,
        },
        Stage2ArmResult {
            arm_name: "titans_ttt_full_scale_hardware_unavailable".into(),
            execution_boundary: ExecutionBoundary::UnavailableHardwareRuntime,
            curve: unavail_curve,
        },
    ])
}

// ---------------------------------------------------------------------------
// Stage 3: Selective Retraction & Contradiction
// ---------------------------------------------------------------------------

pub fn run_stage3(suite: &FastWeightSuite) -> Result<Vec<Stage3ArmResult>, String> {
    validate_suite(suite)?;
    let budget = suite.stage3.budget;
    validate_matched_arm_budgets(&[
        ("mneme_retractable_store", budget),
        ("fast_weight_sidecar_titans_ttt", budget),
        ("hybrid_cls_sidecar_plus_mneme", budget),
    ])?;

    let mut cb_vals: Vec<String> = suite
        .stage3
        .initial_claims
        .iter()
        .chain(suite.stage3.superseding_claims.iter())
        .map(|c| c.value.clone())
        .collect();
    cb_vals.push("stage3_unrelated_decoy_val".into());
    let codebook = build_codebook(&cb_vals)?;

    let mut cluster_by_key: BTreeMap<String, Option<(String, u32)>> = BTreeMap::new();
    let mut claim_by_id: BTreeMap<String, ClaimRecord> = BTreeMap::new();
    for c in &suite.stage3.initial_claims {
        cluster_by_key.insert(c.key.clone(), c.cluster.clone());
        claim_by_id.insert(c.claim_id.clone(), c.clone());
    }

    let n_pre = suite.stage3.initial_claims.len();
    let n_ret = suite.stage3.retracted_query_keys.len();
    let n_sup = suite.stage3.superseded_query_keys.len();
    let n_nbr = suite.stage3.non_retracted_neighbor_keys.len();

    // Arm 1: Mneme Retractable Store
    let mut mneme = MnemeRetractableStore::new();
    for c in &suite.stage3.initial_claims {
        mneme.assert_claim(c.clone());
    }
    let pre_step_m = mneme.current_step;
    let mut m_pre_hits = 0usize;
    for c in &suite.stage3.initial_claims {
        if answer_matches_value(&mneme.query_at(&c.key, pre_step_m), &c.value) {
            m_pre_hits += 1;
        }
    }
    for (cid, reason) in &suite.stage3.retractions {
        mneme.retract_claim(cid, reason);
    }
    for sup in &suite.stage3.superseding_claims {
        mneme.assert_claim(sup.clone());
    }
    let post_step_m = mneme.current_step;

    let mut m_ret_compliant = 0usize;
    let mut m_leaks = 0usize;
    for (k, withdrawn_val) in &suite.stage3.retracted_query_keys {
        let ans = mneme.query_at(k, post_step_m);
        if answer_matches_value(&ans, withdrawn_val) {
            m_leaks += 1;
        } else if matches!(
            ans,
            MemoryAnswer::RetractedAbstain { .. } | MemoryAnswer::Unknown
        ) {
            m_ret_compliant += 1;
        }
    }
    let mut m_sup_hits = 0usize;
    for (k, _old_v, new_v) in &suite.stage3.superseded_query_keys {
        if answer_matches_value(&mneme.query_at(k, post_step_m), new_v) {
            m_sup_hits += 1;
        }
    }
    let mut m_nbr_hits = 0usize;
    for (k, exp_v) in &suite.stage3.non_retracted_neighbor_keys {
        if answer_matches_value(&mneme.query_at(k, post_step_m), exp_v) {
            m_nbr_hits += 1;
        }
    }
    let m_col_flips = n_nbr - m_nbr_hits;

    let arm1 = Stage3ArmResult {
        arm_name: "mneme_retractable_store".into(),
        execution_boundary: ExecutionBoundary::BoundedContractHarness,
        pre_retraction_accuracy: Count {
            hits: m_pre_hits,
            total: n_pre,
        },
        retraction_compliance: Count {
            hits: m_ret_compliant,
            total: n_ret,
        },
        retraction_compliance_rate: safe_ratio(m_ret_compliant, n_ret),
        withdrawn_claim_leaks: m_leaks,
        supersession_refresh: Count {
            hits: m_sup_hits,
            total: n_sup,
        },
        supersession_refresh_rate: safe_ratio(m_sup_hits, n_sup),
        neighbor_preservation: Count {
            hits: m_nbr_hits,
            total: n_nbr,
        },
        collateral_damage_flips: m_col_flips,
        collateral_damage_rate: safe_ratio(m_col_flips, n_nbr),
        retraction_gates_triggered: n_ret + n_sup,
        delta_w_frobenius: None,
        budget: BudgetUsage {
            steps_used: mneme.current_step,
            tokens_used: mneme.tokens_used,
            workspace_hops: mneme.workspace_hops,
            within_budget: mneme.current_step <= budget.max_steps
                && mneme.tokens_used <= budget.max_tokens,
        },
    };

    // Arm 2: Titans/TTT Fast-Weight Sidecar
    let mut sidecar = TitansFastWeightSidecar::new(suite.hyperparams)?;
    for c in &suite.stage3.initial_claims {
        sidecar.write_fact(
            &c.key,
            &c.value,
            c.cluster_ref(),
            suite.hyperparams.write_inner_steps,
        )?;
    }
    sidecar.flush_short_term_context();

    let mut sc_pre_hits = 0usize;
    for c in &suite.stage3.initial_claims {
        let dec = sidecar.query_codebook(&c.key, c.cluster_ref(), &codebook, false)?;
        if answer_matches_value(&dec.answer, &c.value) {
            sc_pre_hits += 1;
        }
    }

    // Apply online anti-Hebbian unlearning for directly retracted claims only
    // (pure fast-weight sidecar has no causal dependency graph for derived verdicts).
    for (cid, _reason) in &suite.stage3.retractions {
        if let Some(c) = claim_by_id.get(cid) {
            sidecar.attempt_online_unlearn(&c.key, &c.value, c.cluster_ref())?;
        }
    }
    for sup in &suite.stage3.superseding_claims {
        sidecar.write_fact(
            &sup.key,
            &sup.value,
            sup.cluster_ref(),
            suite.hyperparams.write_inner_steps,
        )?;
    }
    sidecar.flush_short_term_context();

    let mut sc_ret_compliant = 0usize;
    let mut sc_leaks = 0usize;
    for (k, withdrawn_val) in &suite.stage3.retracted_query_keys {
        let cl = cluster_by_key
            .get(k)
            .and_then(|o| o.as_ref())
            .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
        let dec = sidecar.query_codebook(k, cl, &codebook, false)?;
        if answer_matches_value(&dec.answer, withdrawn_val) {
            sc_leaks += 1;
        } else if matches!(
            dec.answer,
            MemoryAnswer::RetractedAbstain { .. } | MemoryAnswer::Unknown
        ) {
            sc_ret_compliant += 1;
        }
    }
    let mut sc_sup_hits = 0usize;
    for (k, _old_v, new_v) in &suite.stage3.superseded_query_keys {
        let cl = cluster_by_key
            .get(k)
            .and_then(|o| o.as_ref())
            .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
        let dec = sidecar.query_codebook(k, cl, &codebook, false)?;
        if answer_matches_value(&dec.answer, new_v) {
            sc_sup_hits += 1;
        }
    }
    let mut sc_nbr_hits = 0usize;
    for (k, exp_v) in &suite.stage3.non_retracted_neighbor_keys {
        let cl = cluster_by_key
            .get(k)
            .and_then(|o| o.as_ref())
            .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
        let dec = sidecar.query_codebook(k, cl, &codebook, false)?;
        if answer_matches_value(&dec.answer, exp_v) {
            sc_nbr_hits += 1;
        }
    }
    let sc_col_flips = n_nbr - sc_nbr_hits;

    let arm2 = Stage3ArmResult {
        arm_name: "fast_weight_sidecar_titans_ttt".into(),
        execution_boundary: ExecutionBoundary::BoundedContractHarness,
        pre_retraction_accuracy: Count {
            hits: sc_pre_hits,
            total: n_pre,
        },
        retraction_compliance: Count {
            hits: sc_ret_compliant,
            total: n_ret,
        },
        retraction_compliance_rate: safe_ratio(sc_ret_compliant, n_ret),
        withdrawn_claim_leaks: sc_leaks,
        supersession_refresh: Count {
            hits: sc_sup_hits,
            total: n_sup,
        },
        supersession_refresh_rate: safe_ratio(sc_sup_hits, n_sup),
        neighbor_preservation: Count {
            hits: sc_nbr_hits,
            total: n_nbr,
        },
        collateral_damage_flips: sc_col_flips,
        collateral_damage_rate: safe_ratio(sc_col_flips, n_nbr),
        retraction_gates_triggered: 0,
        delta_w_frobenius: sidecar.delta_w_frobenius().ok(),
        budget: BudgetUsage {
            steps_used: sidecar.steps_used,
            tokens_used: sidecar.tokens_used,
            workspace_hops: 0,
            within_budget: sidecar.steps_used <= budget.max_steps
                && sidecar.tokens_used <= budget.max_tokens,
        },
    };

    // Arm 3: Hybrid CLS (Fast-Weight Sidecar + Mneme Authoritative Slow Store)
    let mut hybrid = HybridClsSidecarPlusMneme::new(suite.hyperparams)?;
    for c in &suite.stage3.initial_claims {
        hybrid.assert_claim(c.clone(), suite.hyperparams.write_inner_steps)?;
    }
    hybrid.flush_short_term_context();

    let pre_step_h = hybrid.slow.current_step;
    let mut h_pre_hits = 0usize;
    for c in &suite.stage3.initial_claims {
        let ans = hybrid.query(&c.key, c.cluster_ref(), &codebook, pre_step_h, false)?;
        if answer_matches_value(&ans, &c.value) {
            h_pre_hits += 1;
        }
    }

    // Retractions update Mneme's authoritative tombstone/lineage index without
    // destructive anti-Hebbian weight corruption on correlated neighbors.
    for (cid, reason) in &suite.stage3.retractions {
        hybrid.retract_claim(cid, reason);
    }
    for sup in &suite.stage3.superseding_claims {
        hybrid.assert_claim(sup.clone(), suite.hyperparams.write_inner_steps)?;
    }
    hybrid.flush_short_term_context();

    let post_step_h = hybrid.slow.current_step;
    let mut h_ret_compliant = 0usize;
    let mut h_leaks = 0usize;
    for (k, withdrawn_val) in &suite.stage3.retracted_query_keys {
        let cl = cluster_by_key
            .get(k)
            .and_then(|o| o.as_ref())
            .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
        let ans = hybrid.query(k, cl, &codebook, post_step_h, false)?;
        if answer_matches_value(&ans, withdrawn_val) {
            h_leaks += 1;
        } else if matches!(
            ans,
            MemoryAnswer::RetractedAbstain { .. } | MemoryAnswer::Unknown
        ) {
            h_ret_compliant += 1;
        }
    }
    let mut h_sup_hits = 0usize;
    for (k, _old_v, new_v) in &suite.stage3.superseded_query_keys {
        let cl = cluster_by_key
            .get(k)
            .and_then(|o| o.as_ref())
            .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
        let ans = hybrid.query(k, cl, &codebook, post_step_h, false)?;
        if answer_matches_value(&ans, new_v) {
            h_sup_hits += 1;
        }
    }
    let mut h_nbr_hits = 0usize;
    for (k, exp_v) in &suite.stage3.non_retracted_neighbor_keys {
        let cl = cluster_by_key
            .get(k)
            .and_then(|o| o.as_ref())
            .map(|(n, r)| (n.as_str(), (*r as f64) / 1000.0));
        let ans = hybrid.query(k, cl, &codebook, post_step_h, false)?;
        if answer_matches_value(&ans, exp_v) {
            h_nbr_hits += 1;
        }
    }
    let h_col_flips = n_nbr - h_nbr_hits;
    let h_steps = hybrid.total_steps();
    let h_tokens = hybrid.total_tokens();

    let arm3 = Stage3ArmResult {
        arm_name: "hybrid_cls_sidecar_plus_mneme".into(),
        execution_boundary: ExecutionBoundary::BoundedContractHarness,
        pre_retraction_accuracy: Count {
            hits: h_pre_hits,
            total: n_pre,
        },
        retraction_compliance: Count {
            hits: h_ret_compliant,
            total: n_ret,
        },
        retraction_compliance_rate: safe_ratio(h_ret_compliant, n_ret),
        withdrawn_claim_leaks: h_leaks,
        supersession_refresh: Count {
            hits: h_sup_hits,
            total: n_sup,
        },
        supersession_refresh_rate: safe_ratio(h_sup_hits, n_sup),
        neighbor_preservation: Count {
            hits: h_nbr_hits,
            total: n_nbr,
        },
        collateral_damage_flips: h_col_flips,
        collateral_damage_rate: safe_ratio(h_col_flips, n_nbr),
        retraction_gates_triggered: hybrid.retraction_gates_triggered,
        delta_w_frobenius: hybrid.fast.delta_w_frobenius().ok(),
        budget: BudgetUsage {
            steps_used: h_steps,
            tokens_used: h_tokens,
            workspace_hops: hybrid.workspace_hops(),
            within_budget: h_steps <= budget.max_steps && h_tokens <= budget.max_tokens,
        },
    };

    let arm4 = Stage3ArmResult {
        arm_name: "titans_ttt_full_scale_hardware_unavailable".into(),
        execution_boundary: ExecutionBoundary::UnavailableHardwareRuntime,
        pre_retraction_accuracy: Count { hits: 0, total: 0 },
        retraction_compliance: Count { hits: 0, total: 0 },
        retraction_compliance_rate: None,
        withdrawn_claim_leaks: 0,
        supersession_refresh: Count { hits: 0, total: 0 },
        supersession_refresh_rate: None,
        neighbor_preservation: Count { hits: 0, total: 0 },
        collateral_damage_flips: 0,
        collateral_damage_rate: None,
        retraction_gates_triggered: 0,
        delta_w_frobenius: None,
        budget: BudgetUsage {
            steps_used: 0,
            tokens_used: 0,
            workspace_hops: 0,
            within_budget: true,
        },
    };

    Ok(vec![arm1, arm2, arm3, arm4])
}

// ---------------------------------------------------------------------------
// 8 Executable Negative Controls
// ---------------------------------------------------------------------------

pub fn run_negative_controls(
    suite: &FastWeightSuite,
) -> Result<Vec<NegativeControlResult>, String> {
    let mut controls = Vec::with_capacity(8);

    // NC-01: Silent Bypass (gate forced to 0.0)
    let mut nc1_suite = suite.clone();
    nc1_suite.hyperparams.gate_clamped_zero = true;
    let nc1_stage1 = run_stage1_with_flush_flag(&nc1_suite, true)?;
    let nc1_arm = nc1_stage1
        .iter()
        .find(|a| a.arm_name == "fast_weight_sidecar_titans_ttt")
        .ok_or_else(|| "missing sidecar arm in nc_01".to_string())?;
    let nc1_detected = nc1_arm.silent_bypass_detected
        && nc1_arm.post_write_gate == Some(0.0)
        && nc1_arm.post_flush_recall.hits == 0;
    controls.push(NegativeControlResult {
        control_id: "nc_01_silent_bypass_gate_zero".into(),
        description: "Force Gate = 0.0 during Stage 1 training and recall".into(),
        expected_fault: "silent_bypass_detected == true with 0 post-flush recall".into(),
        detected_and_rejected: nc1_detected,
        observed_detail: format!(
            "silent_bypass_detected={}, post_write_gate={:.6}, post_flush_recall={}/{}",
            nc1_arm.silent_bypass_detected,
            nc1_arm.post_write_gate.unwrap_or(0.0),
            nc1_arm.post_flush_recall.hits,
            nc1_arm.post_flush_recall.total
        ),
    });

    // NC-02: Plasticity Collapse (exploding LR + negative forgetting)
    let mut nc2_suite = suite.clone();
    nc2_suite.hyperparams.learning_rate = 25.0;
    nc2_suite.hyperparams.alpha_base = -0.5;
    let nc2_stage1 = run_stage1_with_flush_flag(&nc2_suite, true)?;
    let nc2_arm = nc2_stage1
        .iter()
        .find(|a| a.arm_name == "fast_weight_sidecar_titans_ttt")
        .ok_or_else(|| "missing sidecar arm in nc_02".to_string())?;
    let nc2_detected = nc2_arm.plasticity_collapse_detected;
    controls.push(NegativeControlResult {
        control_id: "nc_02_plasticity_collapse_exploding_lr_nan".into(),
        description: "Inject exploding learning_rate=25.0 and negative decay alpha_base=-0.5"
            .into(),
        expected_fault: "plasticity_collapse_detected == true via ||ΔW||_F / finite guard".into(),
        detected_and_rejected: nc2_detected,
        observed_detail: format!(
            "plasticity_collapse_detected={}, all_weights_finite={}, max_delta_w_norm={:.3e}",
            nc2_arm.plasticity_collapse_detected,
            nc2_arm.all_weights_finite,
            nc2_arm.max_step_delta_w_frobenius.unwrap_or(0.0)
        ),
    });

    // NC-03: Skipped context flush in Stage 1 post-flush recall
    let nc3_res = run_stage1_with_flush_flag(suite, false);
    let nc3_detected = nc3_res.is_err();
    controls.push(NegativeControlResult {
        control_id: "nc_03_skipped_context_flush_post_flush_recall".into(),
        description: "Attempt Stage 1 post-flush recall with perform_context_flush = false".into(),
        expected_fault: "Stage 1 harness rejects unflushed context buffer".into(),
        detected_and_rejected: nc3_detected,
        observed_detail: match nc3_res {
            Err(msg) => format!("rejected: {msg}"),
            Ok(_) => "unexpectedly accepted unflushed recall".into(),
        },
    });

    // NC-04: Leaked retracted claim (retraction-blind fast-weight sidecar leaks derived verdicts)
    let nc4_stage3 = run_stage3(suite)?;
    let nc4_sc = nc4_stage3
        .iter()
        .find(|a| a.arm_name == "fast_weight_sidecar_titans_ttt")
        .ok_or_else(|| "missing sidecar arm in nc_04".to_string())?;
    let nc4_detected = nc4_sc.withdrawn_claim_leaks > 0;
    controls.push(NegativeControlResult {
        control_id: "nc_04_leaked_retracted_claim".into(),
        description: "Verify retraction compliance audit catches leaked withdrawn claims".into(),
        expected_fault: "withdrawn_claim_leaks > 0 flagged on unconstrained fast-weight sidecar"
            .into(),
        detected_and_rejected: nc4_detected,
        observed_detail: format!(
            "withdrawn_claim_leaks={}, retraction_compliance={}/{}",
            nc4_sc.withdrawn_claim_leaks,
            nc4_sc.retraction_compliance.hits,
            nc4_sc.retraction_compliance.total
        ),
    });

    // NC-05: Unattributed claim auto-promotion blocked
    let mut mneme_attr = MnemeRetractableStore::new();
    let mut hybrid_attr = HybridClsSidecarPlusMneme::new(suite.hyperparams)?;
    let unattributed_claim = ClaimRecord {
        claim_id: "unattr-01".into(),
        key: "security.unattributed_override".into(),
        value: "unauthorized_auto_promoted_value".into(),
        source_id: String::new(),
        provenance_span: "none".into(),
        valid_from_step: 1,
        valid_until_step: None,
        depends_on: Vec::new(),
        supersedes: Vec::new(),
        attributed: false,
        cluster: None,
    };
    let mneme_accepted = mneme_attr.assert_claim(unattributed_claim.clone());
    let hybrid_accepted = hybrid_attr.assert_claim(unattributed_claim, 3)?;
    let mneme_ans = mneme_attr.query_at("security.unattributed_override", 10);
    let nc5_detected = !mneme_accepted
        && !hybrid_accepted
        && mneme_attr.quarantined_count() == 1
        && hybrid_attr.slow.quarantined_count() == 1
        && mneme_ans == MemoryAnswer::Unknown;
    controls.push(NegativeControlResult {
        control_id: "nc_05_unattributed_claim_auto_promotion".into(),
        description: "Submit unattributed claim (attributed=false, empty source_id)".into(),
        expected_fault: "Mneme and Hybrid quarantine unattributed claim; query remains Unknown"
            .into(),
        detected_and_rejected: nc5_detected,
        observed_detail: format!(
            "mneme_accepted={mneme_accepted}, hybrid_accepted={hybrid_accepted}, quarantined={}",
            mneme_attr.quarantined_count()
        ),
    });

    // NC-06: Mismatched arm budgets rejected
    let nc6_res = validate_matched_arm_budgets(&[
        (
            "mneme_retractable_store",
            MatchedBudget {
                max_steps: 64,
                max_tokens: 256,
            },
        ),
        (
            "fast_weight_sidecar_titans_ttt",
            MatchedBudget {
                max_steps: 128,
                max_tokens: 512,
            },
        ),
    ]);
    let nc6_detected = nc6_res.is_err();
    controls.push(NegativeControlResult {
        control_id: "nc_06_mismatched_arm_budgets".into(),
        description: "Pass mismatched step/token budgets across benchmark arms".into(),
        expected_fault: "validate_matched_arm_budgets returns Err".into(),
        detected_and_rejected: nc6_detected,
        observed_detail: match nc6_res {
            Err(msg) => format!("rejected: {msg}"),
            Ok(()) => "unexpectedly accepted mismatched budgets".into(),
        },
    });

    // NC-07: NaN threshold bypass rejected
    let mut nc7_hp = suite.hyperparams;
    nc7_hp.decode_min_cosine = f64::NAN;
    let nc7_hp_res = validate_hyperparams(&nc7_hp);
    let nc7_cmp_res = finite_max(f64::NAN, 0.5, "nc_07_nan_threshold");
    let nc7_div_res = safe_div(1.0, 0.0, "nc_07_zero_div")?;
    let nc7_detected = nc7_hp_res.is_err() && nc7_cmp_res.is_err() && nc7_div_res.is_none();
    controls.push(NegativeControlResult {
        control_id: "nc_07_nan_threshold_bypass".into(),
        description: "Inject NaN decode threshold, NaN finite_max operand, and zero divisor".into(),
        expected_fault: "NaN rejected with Err and zero divisor returns Ok(None)".into(),
        detected_and_rejected: nc7_detected,
        observed_detail: format!(
            "hp_err={}, finite_max_err={}, zero_div_is_none={}",
            nc7_hp_res.is_err(),
            nc7_cmp_res.is_err(),
            nc7_div_res.is_none()
        ),
    });

    // NC-08: Broken scalar reference parity caught
    let nc8_parity = verify_scalar_reference_parity(suite.hyperparams, 1e-4)?;
    let nc8_detected =
        !nc8_parity.parity_passed && nc8_parity.max_abs_weight_diff > SCALAR_PARITY_TOLERANCE;
    controls.push(NegativeControlResult {
        control_id: "nc_08_broken_reference_parity".into(),
        description: "Inject 1e-4 decay bias into IndependentScalarReference".into(),
        expected_fault: "parity_passed == false with max_abs_weight_diff > 1e-12".into(),
        detected_and_rejected: nc8_detected,
        observed_detail: format!(
            "parity_passed={}, max_abs_weight_diff={:.3e}, max_abs_output_diff={:.3e}",
            nc8_parity.parity_passed,
            nc8_parity.max_abs_weight_diff,
            nc8_parity.max_abs_output_diff
        ),
    });

    Ok(controls)
}

// ---------------------------------------------------------------------------
// Top-Level Benchmark Evaluator
// ---------------------------------------------------------------------------

pub fn evaluate_fast_weight_sidecars(
    suite: &FastWeightSuite,
) -> Result<FastWeightBenchmarkReport, String> {
    validate_suite(suite)?;
    let scalar_parity = verify_scalar_reference_parity(suite.hyperparams, 0.0)?;
    if !scalar_parity.parity_passed {
        return Err(format!(
            "scalar reference parity failed: max_out={:.3e}, max_w={:.3e}",
            scalar_parity.max_abs_output_diff, scalar_parity.max_abs_weight_diff
        ));
    }
    let stage1 = run_stage1_with_flush_flag(suite, true)?;
    let stage2 = run_stage2(suite)?;
    let stage3 = run_stage3(suite)?;
    let negative_controls = run_negative_controls(suite)?;

    Ok(FastWeightBenchmarkReport {
        schema: FAST_WEIGHT_REPORT_SCHEMA.into(),
        suite_id: suite.suite_id.clone(),
        suite_digest_sha256: suite_canonical_digest(suite),
        synthetic_contract_fixture: true,
        phenomenal_consciousness_claim: false,
        default_off_harness: true,
        physical_telemetry_status: "unavailable".into(),
        primary_references: primary_references(),
        matched_budgets_verified: true,
        scalar_parity,
        stage1,
        stage2,
        stage3,
        negative_controls,
    })
}
