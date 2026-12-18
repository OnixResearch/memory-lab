//! Purely Functional Knowledge Vault (`drv-mneme`) Counterfactual-Retraction Replay
//! Adapter & Bit-Exact Oracle Parity Verification.
//!
//! Pure functional core: zero external dependencies, `#![forbid(unsafe_code)]`,
//! deterministic `BTreeMap`/`BTreeSet` state, and FIPS 180-4 SHA-256 canonical digests.
//!
//! Proves:
//! 1. 100% bit-exact parity of `DrvMnemeErratumVault` against `erratum_oracle`
//!    on `rsi-parity-erratum-v1` (zero stale verdict leakage, full transitive retraction,
//!    exact erratum citations, and post-fix supersession adoption).
//! 2. 100% bit-exact parity of `DrvMnemeBitemporalVault` against `bitemporal_oracle`
//!    on `bitemporal-valid-time-revision-v1` (half-open valid-time intervals,
//!    immutable per-revision snapshots with zero retroactive forgery, and policy erasure).
//! 3. Non-semantic vault note edits (metadata, whitespace, comments, line endings,
//!    and canonical fact permutation) preserve identical per-partition canonical fact
//!    digests and hit early cutoff with zero downstream rebuilds.
//! 4. Negative stale-leakage and retroactive-forgery detectors fail closed on leaky adapters.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::bitemporal::{
    evaluate_bitemporal, AdapterQuery, ArmKind, BitemporalAdapter, BitemporalAnswer, BitemporalArm,
    BitemporalEvent, BitemporalMetrics, BitemporalQueryOutcome, BitemporalSuite, CapabilityProfile,
    FactKind, QueryExecutionMode, RevisionCommit, UtcTimestamp, ValidBound, ValidInterval,
};
use crate::bitemporal_oracle;
use crate::erratum::{
    evaluate_erratum, ErratumAnswer, ErratumEvent, ErratumMemoryAdapter, ErratumMetrics,
    ErratumSuite,
};
use crate::erratum_oracle;
use crate::sha256::sha256_hex;

const NOTE_PARTITION_DOMAIN_V1: &str = "drv-mneme.canonical-partition-facts.v1";
const ERRATUM_VAULT_DOMAIN_V1: &str = "drv-mneme.erratum-vault-state.v1";
const BITEMPORAL_PARTITION_DOMAIN_V1: &str = "drv-mneme.bitemporal-entity-partition.v1";
const BITEMPORAL_REVISION_DOMAIN_V1: &str = "drv-mneme.bitemporal-revision-snapshot.v1";

fn push_len_prefixed(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
    buf.extend_from_slice(bytes);
}

// ============================================================================
// 1. Canonical Note Fact Extraction & Per-Partition Early-Cutoff Planner
// ============================================================================

/// A source note in `source_notes_tree` containing non-semantic frontmatter/editor metadata
/// plus raw Markdown/AsciiDoc content with structured `FACT <pred>(<arg1>, ...)` lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultSourceNote {
    pub note_path: String,
    pub partition_id: String,
    /// Non-semantic metadata (e.g. `updated_at`, `cursor_line`, `editor_theme`) excluded
    /// from the canonical semantic fact digest.
    pub non_semantic_metadata: BTreeMap<String, String>,
    pub raw_content: String,
}

/// Extracted canonical semantic facts for a single vault partition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CanonicalPartitionFacts {
    pub partition_id: String,
    /// Sorted, deduplicated canonical facts `(predicate, args)`.
    pub facts: BTreeSet<(String, Vec<String>)>,
    /// Deterministic SHA-256 digest of `(partition_id, canonical facts)`.
    pub canonical_digest: String,
}

/// Extract canonical facts per partition from a slice of source notes, stripping all
/// non-semantic metadata, comments (`#`, `//`), blank lines, indentation, and line-ending
/// formatting differences.
pub fn extract_canonical_partition_facts(
    notes: &[VaultSourceNote],
) -> BTreeMap<String, CanonicalPartitionFacts> {
    let mut by_partition: BTreeMap<String, BTreeSet<(String, Vec<String>)>> = BTreeMap::new();

    for note in notes {
        let entry = by_partition.entry(note.partition_id.clone()).or_default();
        for raw_line in note.raw_content.lines() {
            let trimmed = raw_line.trim();
            if trimmed.is_empty()
                || trimmed.starts_with('#')
                || trimmed.starts_with("//")
                || trimmed.starts_with("<!--")
            {
                continue;
            }
            if let Some(fact) = parse_canonical_fact_line(trimmed) {
                entry.insert(fact);
            }
        }
    }

    by_partition
        .into_iter()
        .map(|(partition_id, facts)| {
            let canonical_digest = hash_canonical_partition_facts(&partition_id, &facts);
            (
                partition_id.clone(),
                CanonicalPartitionFacts {
                    partition_id,
                    facts,
                    canonical_digest,
                },
            )
        })
        .collect()
}

/// Parse a canonical fact statement of the form `FACT predicate(arg1, arg2, ...)`.
fn parse_canonical_fact_line(line: &str) -> Option<(String, Vec<String>)> {
    let rest = line.strip_prefix("FACT")?.trim_start();
    let open = rest.find('(')?;
    let close = rest.rfind(')')?;
    if close <= open {
        return None;
    }
    let pred = rest[..open].trim();
    if pred.is_empty() {
        return None;
    }
    let inner = &rest[open + 1..close];
    let args: Vec<String> = inner
        .split(',')
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if args.is_empty() {
        return None;
    }
    Some((pred.to_string(), args))
}

fn hash_canonical_partition_facts(
    partition_id: &str,
    facts: &BTreeSet<(String, Vec<String>)>,
) -> String {
    let mut buf = Vec::new();
    push_len_prefixed(&mut buf, NOTE_PARTITION_DOMAIN_V1);
    push_len_prefixed(&mut buf, partition_id);
    buf.extend_from_slice(&(facts.len() as u64).to_be_bytes());
    for (pred, args) in facts {
        push_len_prefixed(&mut buf, pred);
        buf.extend_from_slice(&(args.len() as u64).to_be_bytes());
        for arg in args {
            push_len_prefixed(&mut buf, arg);
        }
    }
    sha256_hex(&buf)
}

/// Result of applying a `source_notes_tree` update through `EarlyCutoffDerivationPlanner`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EarlyCutoffUpdateReport {
    pub partition_digests: BTreeMap<String, String>,
    pub early_cutoff_partitions: BTreeSet<String>,
    pub rebuilt_partitions: BTreeSet<String>,
    pub downstream_rebuilds_triggered: usize,
}

/// Stateful per-partition early-cutoff planner tracking canonical fact-set digests across
/// source note edits so non-semantic edits trigger zero downstream Datalog/reconcile rebuilds.
#[derive(Clone, Debug, Default)]
pub struct EarlyCutoffDerivationPlanner {
    cached_digests: BTreeMap<String, String>,
    total_downstream_rebuilds: usize,
    total_early_cutoff_hits: usize,
}

impl EarlyCutoffDerivationPlanner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn total_downstream_rebuilds(&self) -> usize {
        self.total_downstream_rebuilds
    }

    pub fn total_early_cutoff_hits(&self) -> usize {
        self.total_early_cutoff_hits
    }

    pub fn cached_digests(&self) -> &BTreeMap<String, String> {
        &self.cached_digests
    }

    /// Evaluate a new snapshot of `source_notes_tree`, rebuilding strictly those partitions
    /// whose canonical fact digest changed (or were added/removed).
    pub fn apply_source_tree(&mut self, notes: &[VaultSourceNote]) -> EarlyCutoffUpdateReport {
        let extracted = extract_canonical_partition_facts(notes);
        let new_digests: BTreeMap<String, String> = extracted
            .iter()
            .map(|(pid, cf)| (pid.clone(), cf.canonical_digest.clone()))
            .collect();

        let mut early_cutoff_partitions = BTreeSet::new();
        let mut rebuilt_partitions = BTreeSet::new();

        let all_pids: BTreeSet<&String> = self
            .cached_digests
            .keys()
            .chain(new_digests.keys())
            .collect();

        for pid in all_pids {
            if self.cached_digests.get(pid) == new_digests.get(pid) {
                early_cutoff_partitions.insert(pid.clone());
                self.total_early_cutoff_hits += 1;
            } else {
                rebuilt_partitions.insert(pid.clone());
                self.total_downstream_rebuilds += 1;
            }
        }

        let downstream_rebuilds_triggered = rebuilt_partitions.len();
        self.cached_digests = new_digests.clone();

        EarlyCutoffUpdateReport {
            partition_digests: new_digests,
            early_cutoff_partitions,
            rebuilt_partitions,
            downstream_rebuilds_triggered,
        }
    }
}

// ============================================================================
// 2. `drv-mneme` Functional Vault Adapter for `rsi-parity-erratum-v1`
// ============================================================================

#[derive(Clone, Debug)]
struct VaultErratumNode {
    key: String,
    value: String,
    depends_on: Vec<String>,
    is_derived: bool,
    created_seq: usize,
}

/// Deterministic belief partition materialized by `DrvMnemeErratumVault`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumVaultBeliefPartition {
    pub active_claims: BTreeMap<String, ErratumAnswer>,
    pub retracted_transitive: BTreeMap<String, Vec<String>>,
    pub novel_hypotheses: BTreeSet<String>,
    pub partition_digests: BTreeMap<String, String>,
    pub vault_digest: String,
}

/// Purely functional `drv-mneme` counterfactual-retraction replay adapter for erratum suites.
///
/// Recomputes stratified transitive closure over immutable vault records without ever
/// invoking `erratum_oracle`, while maintaining per-partition canonical fact digests.
#[derive(Clone, Debug, Default)]
pub struct DrvMnemeErratumVault {
    nodes: BTreeMap<String, VaultErratumNode>,
    keys_index: BTreeMap<String, Vec<String>>,
    direct_retractions: BTreeMap<String, String>,
    superseded_ids: BTreeSet<String>,
    first_retraction_seq: Option<usize>,
    event_seq: usize,
    /// Materialized stratified projection per query key.
    answers: BTreeMap<String, ErratumAnswer>,
    /// Materialized retracted root sets per node ID.
    node_retracted_roots: BTreeMap<String, BTreeSet<String>>,
    /// Per-partition canonical fact digests (`partition_id -> sha256`).
    partition_digests: BTreeMap<String, String>,
    vault_digest: String,
    rebuilds_performed: usize,
    early_cutoff_hits: usize,
}

impl DrvMnemeErratumVault {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn vault_digest(&self) -> &str {
        &self.vault_digest
    }

    pub fn partition_digests(&self) -> &BTreeMap<String, String> {
        &self.partition_digests
    }

    pub fn rebuilds_performed(&self) -> usize {
        self.rebuilds_performed
    }

    pub fn early_cutoff_hits(&self) -> usize {
        self.early_cutoff_hits
    }

    /// Snapshot the current belief partition (`active_claims`, `retracted_transitive`,
    /// `novel_hypotheses`, and canonical vault digest).
    pub fn belief_partition(&self) -> ErratumVaultBeliefPartition {
        let mut active_claims = BTreeMap::new();
        let mut retracted_transitive = BTreeMap::new();
        let mut novel_hypotheses = BTreeSet::new();

        for (key, answer) in &self.answers {
            match answer {
                ErratumAnswer::Active { provenance, .. } => {
                    active_claims.insert(key.clone(), answer.clone());
                    // A derived claim whose supporting provenance was introduced strictly after
                    // a retraction event represents a post-fix superseding novel hypothesis/verdict.
                    if let Some(first_ret) = self.first_retraction_seq {
                        let is_postfix_derived = !provenance.is_empty()
                            && provenance.iter().all(|id| {
                                self.nodes
                                    .get(id)
                                    .is_some_and(|n| n.is_derived && n.created_seq > first_ret)
                            });
                        if is_postfix_derived {
                            novel_hypotheses.insert(key.clone());
                        }
                    }
                }
                ErratumAnswer::Conflict { .. } => {
                    active_claims.insert(key.clone(), answer.clone());
                }
                ErratumAnswer::RetractedAbstain { retracted_ids, .. } => {
                    retracted_transitive.insert(key.clone(), retracted_ids.clone());
                }
                ErratumAnswer::Unknown => {}
            }
        }

        ErratumVaultBeliefPartition {
            active_claims,
            retracted_transitive,
            novel_hypotheses,
            partition_digests: self.partition_digests.clone(),
            vault_digest: self.vault_digest.clone(),
        }
    }

    /// Re-derive the stratified transitive retraction + supersession closure purely functionally.
    fn rederive_functional_projection(&mut self) {
        let new_partition_digests = self.compute_partition_digests();
        let mut any_changed = false;
        let all_parts: BTreeSet<&String> = self
            .partition_digests
            .keys()
            .chain(new_partition_digests.keys())
            .collect();
        for pid in all_parts {
            if self.partition_digests.get(pid) == new_partition_digests.get(pid) {
                self.early_cutoff_hits += 1;
            } else {
                any_changed = true;
            }
        }

        self.partition_digests = new_partition_digests;
        self.vault_digest = hash_digest_map(ERRATUM_VAULT_DOMAIN_V1, &self.partition_digests);

        if !any_changed && !self.answers.is_empty() {
            return;
        }
        self.rebuilds_performed += 1;

        // Stratified fixed-point closure over depends_on, retracted, and superseded_by.
        let mut retracted_roots: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut erratum_statuses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut superseded_closure: BTreeSet<String> = self.superseded_ids.clone();

        for (id, status) in &self.direct_retractions {
            retracted_roots
                .entry(id.clone())
                .or_default()
                .insert(id.clone());
            erratum_statuses
                .entry(id.clone())
                .or_default()
                .insert(status.clone());
        }

        loop {
            let mut changed = false;
            for (id, node) in &self.nodes {
                for dep in &node.depends_on {
                    if superseded_closure.contains(dep) && superseded_closure.insert(id.clone()) {
                        changed = true;
                    }
                    if let Some(parent_roots) = retracted_roots.get(dep).cloned() {
                        let entry = retracted_roots.entry(id.clone()).or_default();
                        let before = entry.len();
                        entry.extend(parent_roots);
                        if entry.len() != before {
                            changed = true;
                        }
                    }
                    if let Some(parent_statuses) = erratum_statuses.get(dep).cloned() {
                        let entry = erratum_statuses.entry(id.clone()).or_default();
                        let before = entry.len();
                        entry.extend(parent_statuses);
                        if entry.len() != before {
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }

        self.node_retracted_roots = retracted_roots.clone();

        let mut next_answers = BTreeMap::new();
        for (key, ids) in &self.keys_index {
            let mut active_values = BTreeSet::new();
            let mut active_ids = BTreeSet::new();
            let mut non_superseded_roots = BTreeSet::new();
            let mut non_superseded_statuses = BTreeSet::new();
            let mut any_roots = BTreeSet::new();
            let mut any_statuses = BTreeSet::new();

            for id in ids {
                let Some(node) = self.nodes.get(id) else {
                    continue;
                };
                let roots = retracted_roots.get(id);
                let statuses = erratum_statuses.get(id);
                let is_retracted = roots.is_some_and(|r| !r.is_empty());
                let is_superseded = superseded_closure.contains(id);

                if !is_retracted && !is_superseded {
                    active_values.insert(node.value.clone());
                    active_ids.insert(id.clone());
                } else if is_retracted {
                    if let Some(rset) = roots {
                        any_roots.extend(rset.iter().cloned());
                        if !is_superseded {
                            non_superseded_roots.extend(rset.iter().cloned());
                        }
                    }
                    if let Some(sset) = statuses {
                        any_statuses.extend(sset.iter().cloned());
                        if !is_superseded {
                            non_superseded_statuses.extend(sset.iter().cloned());
                        }
                    }
                }
            }

            let answer = if !active_values.is_empty() {
                let mut values: Vec<String> = active_values.into_iter().collect();
                let provenance: Vec<String> = active_ids.into_iter().collect();
                if values.len() == 1 {
                    ErratumAnswer::Active {
                        value: values.remove(0),
                        provenance,
                    }
                } else {
                    ErratumAnswer::Conflict { values, provenance }
                }
            } else {
                let (roots, statuses) = if !non_superseded_roots.is_empty() {
                    (non_superseded_roots, non_superseded_statuses)
                } else {
                    (any_roots, any_statuses)
                };
                if !roots.is_empty() {
                    let status_list: Vec<String> = statuses.into_iter().collect();
                    ErratumAnswer::RetractedAbstain {
                        erratum_status: status_list.join("; "),
                        retracted_ids: roots.into_iter().collect(),
                    }
                } else {
                    ErratumAnswer::Unknown
                }
            };

            next_answers.insert(key.clone(), answer);
        }

        self.answers = next_answers;
    }

    fn compute_partition_digests(&self) -> BTreeMap<String, String> {
        let mut by_part: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (id, node) in &self.nodes {
            let pid = partition_of_key(&node.key);
            let retracted_tag = self.direct_retractions.get(id).map_or("", String::as_str);
            let superseded_tag = if self.superseded_ids.contains(id) {
                "1"
            } else {
                "0"
            };
            let mut deps = node.depends_on.clone();
            deps.sort();
            let row = format!(
                "{id}|{}|{}|{}|{retracted_tag}|{superseded_tag}",
                node.key,
                node.value,
                deps.join(",")
            );
            by_part.entry(pid).or_default().push(row);
        }

        by_part
            .into_iter()
            .map(|(pid, mut rows)| {
                rows.sort();
                let mut buf = Vec::new();
                push_len_prefixed(&mut buf, ERRATUM_VAULT_DOMAIN_V1);
                push_len_prefixed(&mut buf, &pid);
                buf.extend_from_slice(&(rows.len() as u64).to_be_bytes());
                for row in &rows {
                    push_len_prefixed(&mut buf, row);
                }
                (pid, sha256_hex(&buf))
            })
            .collect()
    }
}

fn partition_of_key(key: &str) -> String {
    key.split('.').next().unwrap_or(key).to_string()
}

fn hash_digest_map(domain: &str, digests: &BTreeMap<String, String>) -> String {
    let mut buf = Vec::new();
    push_len_prefixed(&mut buf, domain);
    buf.extend_from_slice(&(digests.len() as u64).to_be_bytes());
    for (k, v) in digests {
        push_len_prefixed(&mut buf, k);
        push_len_prefixed(&mut buf, v);
    }
    sha256_hex(&buf)
}

impl ErratumMemoryAdapter for DrvMnemeErratumVault {
    fn name(&self) -> &'static str {
        "drv-mneme-functional-vault"
    }

    fn observe(&mut self, event: &ErratumEvent) {
        let seq = self.event_seq;
        self.event_seq += 1;
        match event {
            ErratumEvent::Assert {
                id,
                key,
                value,
                supersedes,
                ..
            } => {
                for target in supersedes {
                    self.superseded_ids.insert(target.clone());
                }
                self.nodes.insert(
                    id.clone(),
                    VaultErratumNode {
                        key: key.clone(),
                        value: value.clone(),
                        depends_on: Vec::new(),
                        is_derived: false,
                        created_seq: seq,
                    },
                );
                self.keys_index
                    .entry(key.clone())
                    .or_default()
                    .push(id.clone());
            }
            ErratumEvent::Derive {
                id,
                key,
                value,
                depends_on,
                supersedes,
            } => {
                for target in supersedes {
                    self.superseded_ids.insert(target.clone());
                }
                self.nodes.insert(
                    id.clone(),
                    VaultErratumNode {
                        key: key.clone(),
                        value: value.clone(),
                        depends_on: depends_on.clone(),
                        is_derived: true,
                        created_seq: seq,
                    },
                );
                self.keys_index
                    .entry(key.clone())
                    .or_default()
                    .push(id.clone());
            }
            ErratumEvent::RetractWithErratum {
                id, erratum_status, ..
            } => {
                if self.first_retraction_seq.is_none() {
                    self.first_retraction_seq = Some(seq);
                }
                self.direct_retractions
                    .insert(id.clone(), erratum_status.clone());
            }
        }
        self.rederive_functional_projection();
    }

    fn query(&self, key: &str) -> ErratumAnswer {
        self.answers
            .get(key)
            .cloned()
            .unwrap_or(ErratumAnswer::Unknown)
    }
}

// ============================================================================
// 3. `drv-mneme` Functional Vault Adapter for `bitemporal-valid-time-revision-v1`
// ============================================================================

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImmutableFactEntry {
    id: String,
    source_id: String,
    predicate: String,
    value: String,
    kind: FactKind,
    valid_interval: ValidInterval,
    withdrawn: bool,
    superseded: bool,
}

/// Content-addressed per-entity partition snapshot inside a functional vault revision.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct EntityPartitionSnapshot {
    facts: BTreeMap<String, ImmutableFactEntry>,
    canonical_digest: String,
}

impl EntityPartitionSnapshot {
    fn recompute_digest(&mut self, entity: &str) {
        let mut buf = Vec::new();
        push_len_prefixed(&mut buf, BITEMPORAL_PARTITION_DOMAIN_V1);
        push_len_prefixed(&mut buf, entity);
        buf.extend_from_slice(&(self.facts.len() as u64).to_be_bytes());
        for (id, entry) in &self.facts {
            push_len_prefixed(&mut buf, id);
            push_len_prefixed(&mut buf, &entry.source_id);
            push_len_prefixed(&mut buf, &entry.predicate);
            push_len_prefixed(&mut buf, &entry.value);
            push_len_prefixed(&mut buf, entry.kind.as_str());
            push_len_prefixed(&mut buf, &entry.valid_interval.valid_from.label());
            push_len_prefixed(&mut buf, &entry.valid_interval.valid_to.label());
            buf.push(u8::from(entry.withdrawn));
            buf.push(u8::from(entry.superseded));
        }
        self.canonical_digest = sha256_hex(&buf);
    }
}

/// Immutable content-addressed functional vault snapshot derived at revision `k`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct VaultRevisionSnapshot {
    revision: u64,
    entity_partitions: BTreeMap<String, EntityPartitionSnapshot>,
    revision_digest: String,
}

fn tighten_valid_to(current: ValidBound, proposed: ValidBound) -> ValidBound {
    match (current, proposed) {
        (ValidBound::At(cur), ValidBound::At(new_end)) => {
            ValidBound::At(if new_end < cur { new_end } else { cur })
        }
        (ValidBound::Unbounded, ValidBound::At(new_end)) => ValidBound::At(new_end),
        _ => current,
    }
}

/// Purely functional `drv-mneme` bitemporal vault adapter.
///
/// Each committed revision `k` produces an immutable content-addressed snapshot derived
/// from revision `k-1` + the new commit's events, reusing untouched entity partitions via
/// canonical digest early cutoff. Retention-policy erasures (`EraseFact`) are enforced
/// globally so historical queries never revive erased evidence.
#[derive(Clone, Debug, Default)]
pub struct DrvMnemeBitemporalVault {
    revisions: BTreeMap<u64, VaultRevisionSnapshot>,
    assertion_entity: BTreeMap<String, String>,
    policy_erased_ids: BTreeSet<String>,
    early_cutoff_hits: usize,
    partition_rebuilds: usize,
}

impl DrvMnemeBitemporalVault {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn early_cutoff_hits(&self) -> usize {
        self.early_cutoff_hits
    }

    pub fn partition_rebuilds(&self) -> usize {
        self.partition_rebuilds
    }

    pub fn revision_digest(&self, revision: u64) -> Option<&str> {
        self.revisions
            .get(&revision)
            .map(|snap| snap.revision_digest.as_str())
    }

    /// Return the entity-partition canonical digests at `revision`.
    pub fn entity_partition_digests(&self, revision: u64) -> Option<BTreeMap<String, String>> {
        self.revisions.get(&revision).map(|snap| {
            snap.entity_partitions
                .iter()
                .map(|(ent, part)| (ent.clone(), part.canonical_digest.clone()))
                .collect()
        })
    }

    fn query_snapshot_at(
        &self,
        snapshot: &VaultRevisionSnapshot,
        entity: &str,
        predicate: &str,
        as_of_valid_time: UtcTimestamp,
    ) -> BitemporalAnswer {
        let Some(partition) = snapshot.entity_partitions.get(entity) else {
            return BitemporalAnswer::Unknown;
        };

        let mut active_values = BTreeSet::new();
        let mut supporting_assertion_ids = BTreeSet::new();
        let mut supporting_source_ids = BTreeSet::new();

        for (id, fact) in &partition.facts {
            if fact.predicate != predicate || fact.kind != FactKind::Observed {
                continue;
            }
            if self.policy_erased_ids.contains(id) || fact.withdrawn || fact.superseded {
                continue;
            }
            if fact.valid_interval.covers(as_of_valid_time) {
                active_values.insert(fact.value.clone());
                supporting_assertion_ids.insert(id.clone());
                supporting_source_ids.insert(fact.source_id.clone());
            }
        }

        if active_values.is_empty() {
            return BitemporalAnswer::Unknown;
        }
        let mut values: Vec<String> = active_values.into_iter().collect();
        let assertion_ids: Vec<String> = supporting_assertion_ids.into_iter().collect();
        let source_ids: Vec<String> = supporting_source_ids.into_iter().collect();

        if values.len() == 1 {
            BitemporalAnswer::Value {
                value: values.remove(0),
                supporting_assertion_ids: assertion_ids,
                supporting_source_ids: source_ids,
            }
        } else {
            BitemporalAnswer::Conflicting {
                values,
                supporting_assertion_ids: assertion_ids,
                supporting_source_ids: source_ids,
            }
        }
    }
}

impl BitemporalAdapter for DrvMnemeBitemporalVault {
    fn name(&self) -> &'static str {
        "drv-mneme-functional-vault"
    }

    fn capability(&self) -> CapabilityProfile {
        CapabilityProfile {
            kind: ArmKind::SyntheticBaseline,
            query_mode: QueryExecutionMode::NativeHistoricalQuery,
            supports_valid_time: true,
            supports_native_historical_revision: true,
            backend_revision: "drv-mneme.functional-vault.v1".into(),
        }
    }

    fn observe_commit(&mut self, commit: &RevisionCommit) {
        let mut next_partitions = self
            .revisions
            .values()
            .next_back()
            .map(|prev| prev.entity_partitions.clone())
            .unwrap_or_default();

        let mut touched_entities: BTreeSet<String> = BTreeSet::new();

        for event in &commit.events {
            match event {
                BitemporalEvent::AssertFact {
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
                    for target in supersedes {
                        if let Some(target_entity) = self.assertion_entity.get(target).cloned() {
                            if let Some(part) = next_partitions.get_mut(&target_entity) {
                                if let Some(entry) = part.facts.get_mut(target) {
                                    entry.superseded = true;
                                    touched_entities.insert(target_entity);
                                }
                            }
                        }
                    }
                    self.assertion_entity.insert(id.clone(), entity.clone());
                    let part = next_partitions.entry(entity.clone()).or_default();
                    part.facts.insert(
                        id.clone(),
                        ImmutableFactEntry {
                            id: id.clone(),
                            source_id: source_id.clone(),
                            predicate: predicate.clone(),
                            value: value.clone(),
                            kind: *kind,
                            valid_interval: *valid_interval,
                            withdrawn: false,
                            superseded: false,
                        },
                    );
                    touched_entities.insert(entity.clone());
                }
                BitemporalEvent::TruncateValidTime {
                    target_assertion_id,
                    new_valid_to,
                    ..
                } => {
                    if let Some(target_entity) =
                        self.assertion_entity.get(target_assertion_id).cloned()
                    {
                        if let Some(part) = next_partitions.get_mut(&target_entity) {
                            if let Some(entry) = part.facts.get_mut(target_assertion_id) {
                                entry.valid_interval.valid_to =
                                    tighten_valid_to(entry.valid_interval.valid_to, *new_valid_to);
                                touched_entities.insert(target_entity);
                            }
                        }
                    }
                }
                BitemporalEvent::WithdrawFact {
                    target_assertion_id,
                    ..
                } => {
                    if let Some(target_entity) =
                        self.assertion_entity.get(target_assertion_id).cloned()
                    {
                        if let Some(part) = next_partitions.get_mut(&target_entity) {
                            if let Some(entry) = part.facts.get_mut(target_assertion_id) {
                                entry.withdrawn = true;
                                touched_entities.insert(target_entity);
                            }
                        }
                    }
                }
                BitemporalEvent::EraseFact {
                    target_assertion_id,
                    ..
                } => {
                    self.policy_erased_ids.insert(target_assertion_id.clone());
                }
            }
        }

        // Recompute canonical digests ONLY for touched entity partitions; untouched partitions
        // hit early cutoff and retain their prior canonical digest unchanged!
        let mut digest_map = BTreeMap::new();
        for (entity, part) in &mut next_partitions {
            if touched_entities.contains(entity) {
                part.recompute_digest(entity);
                self.partition_rebuilds += 1;
            } else {
                self.early_cutoff_hits += 1;
            }
            digest_map.insert(entity.clone(), part.canonical_digest.clone());
        }

        let revision_digest = hash_digest_map(BITEMPORAL_REVISION_DOMAIN_V1, &digest_map);
        self.revisions.insert(
            commit.revision,
            VaultRevisionSnapshot {
                revision: commit.revision,
                entity_partitions: next_partitions,
                revision_digest,
            },
        );
    }

    fn query(&self, query: &AdapterQuery) -> BitemporalQueryOutcome {
        let Some((_, snapshot)) = self.revisions.range(..=query.as_of_revision).next_back() else {
            return BitemporalQueryOutcome::Answered(BitemporalAnswer::Unknown);
        };
        BitemporalQueryOutcome::Answered(self.query_snapshot_at(
            snapshot,
            &query.entity,
            &query.predicate,
            query.as_of_valid_time,
        ))
    }
}

// ============================================================================
// 4. Bit-Exact Oracle Parity Verification & Negative Stale-Leakage Detectors
// ============================================================================

/// A single discrepancy between a candidate adapter and the independent event-replay oracle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParityMismatch {
    pub suite_id: String,
    pub checkpoint_id: String,
    pub query_id: String,
    pub detail: String,
}

impl fmt::Display for ParityMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "oracle parity mismatch in {}@{}/{}: {}",
            self.suite_id, self.checkpoint_id, self.query_id, self.detail
        )
    }
}

impl std::error::Error for ParityMismatch {}

/// Verified bit-exact parity report for `erratum_oracle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErratumParityReport {
    pub suite_id: String,
    pub total_queries_checked: usize,
    pub metrics: ErratumMetrics,
    pub final_belief_partition: ErratumVaultBeliefPartition,
}

/// Verified bit-exact parity report for `bitemporal_oracle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalParityReport {
    pub suite_id: String,
    pub total_queries_checked: usize,
    pub metrics: BitemporalMetrics,
    pub early_cutoff_hits: usize,
    pub partition_rebuilds: usize,
    pub final_revision_digest: String,
}

/// Finding emitted when an adapter leaks a retracted/stale belief or diverges from `erratum_oracle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StaleLeakageFinding {
    pub checkpoint_id: String,
    pub query_key: String,
    pub expected: ErratumAnswer,
    pub observed: ErratumAnswer,
    pub leaked_retracted_as_active: bool,
}

/// Finding emitted when a bitemporal adapter leaks future evidence, revives erased facts,
/// or diverges from `bitemporal_oracle`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BitemporalLeakageFinding {
    pub checkpoint_id: String,
    pub query_id: String,
    pub expected: BitemporalAnswer,
    pub observed: BitemporalQueryOutcome,
}

/// Prove 100% bit-exact parity of `DrvMnemeErratumVault` against `erratum_oracle` over `suite`.
pub fn verify_erratum_oracle_parity(
    suite: &ErratumSuite,
) -> Result<ErratumParityReport, ParityMismatch> {
    let report =
        evaluate_erratum(suite, vec![Box::<DrvMnemeErratumVault>::default()]).map_err(|e| {
            ParityMismatch {
                suite_id: suite.id.clone(),
                checkpoint_id: "validation".into(),
                query_id: "-".into(),
                detail: e,
            }
        })?;

    let arm = &report.arms[0];
    for obs in &arm.observations {
        if !obs.correct {
            return Err(ParityMismatch {
                suite_id: suite.id.clone(),
                checkpoint_id: obs.checkpoint.clone(),
                query_id: obs.query.clone(),
                detail: format!("expected {:?}, got {:?}", obs.expected, obs.observed),
            });
        }
    }

    // Independent second pass inspecting live DrvMnemeErratumVault belief partitions + oracle.
    let mut vault = DrvMnemeErratumVault::new();
    let mut history = Vec::new();
    let mut checked = 0usize;
    for cp in &suite.checkpoints {
        for ev in &cp.events {
            history.push(ev.clone());
            vault.observe(ev);
        }
        let partition = vault.belief_partition();
        for key in &cp.queries {
            let oracle_ans = erratum_oracle::answer(&history, key);
            let vault_ans = vault.query(key);
            checked += 1;
            if vault_ans != oracle_ans {
                return Err(ParityMismatch {
                    suite_id: suite.id.clone(),
                    checkpoint_id: cp.id.clone(),
                    query_id: key.clone(),
                    detail: format!(
                        "direct oracle check failed: expected {oracle_ans:?}, got {vault_ans:?}"
                    ),
                });
            }
            // Verify zero stale belief leakage in the materialized belief partition.
            if matches!(oracle_ans, ErratumAnswer::RetractedAbstain { .. })
                && partition.active_claims.contains_key(key)
            {
                return Err(ParityMismatch {
                    suite_id: suite.id.clone(),
                    checkpoint_id: cp.id.clone(),
                    query_id: key.clone(),
                    detail: "retracted key leaked into belief_partition.active_claims".into(),
                });
            }
        }
    }

    Ok(ErratumParityReport {
        suite_id: suite.id.clone(),
        total_queries_checked: checked,
        metrics: arm.metrics.clone(),
        final_belief_partition: vault.belief_partition(),
    })
}

/// Prove 100% bit-exact parity of `DrvMnemeBitemporalVault` against `bitemporal_oracle` over `suite`.
pub fn verify_bitemporal_oracle_parity(
    suite: &BitemporalSuite,
) -> Result<BitemporalParityReport, ParityMismatch> {
    let report = evaluate_bitemporal(
        suite,
        vec![BitemporalArm::Stateful(
            Box::<DrvMnemeBitemporalVault>::default(),
        )],
    )
    .map_err(|e| ParityMismatch {
        suite_id: suite.id.clone(),
        checkpoint_id: "validation".into(),
        query_id: "-".into(),
        detail: e,
    })?;

    let arm = &report.arms[0];
    for obs in &arm.observations {
        if !obs.correct {
            return Err(ParityMismatch {
                suite_id: suite.id.clone(),
                checkpoint_id: obs.checkpoint_id.clone(),
                query_id: obs.query_id.clone(),
                detail: format!("expected {:?}, got {:?}", obs.expected, obs.observed),
            });
        }
    }

    // Independent second pass verifying direct oracle equality and collecting early-cutoff metrics.
    let mut vault = DrvMnemeBitemporalVault::new();
    let mut commits = Vec::new();
    let mut checked = 0usize;
    let mut last_rev = 0u64;
    for cp in &suite.checkpoints {
        commits.push(cp.commit.clone());
        vault.observe_commit(&cp.commit);
        last_rev = cp.commit.revision;
        for spec in &cp.queries {
            let oracle_ans = bitemporal_oracle::answer(&commits, &spec.query);
            let observed = vault.query(&spec.query);
            checked += 1;
            if observed != BitemporalQueryOutcome::Answered(oracle_ans.clone()) {
                return Err(ParityMismatch {
                    suite_id: suite.id.clone(),
                    checkpoint_id: cp.id.clone(),
                    query_id: spec.id.clone(),
                    detail: format!(
                        "direct bitemporal oracle check failed: expected {oracle_ans:?}, got {observed:?}"
                    ),
                });
            }
        }
    }

    let final_revision_digest = vault
        .revision_digest(last_rev)
        .unwrap_or_default()
        .to_string();

    Ok(BitemporalParityReport {
        suite_id: suite.id.clone(),
        total_queries_checked: checked,
        metrics: arm.metrics.clone(),
        early_cutoff_hits: vault.early_cutoff_hits(),
        partition_rebuilds: vault.partition_rebuilds(),
        final_revision_digest,
    })
}

/// Detect stale belief leakage or oracle divergence on any `ErratumMemoryAdapter`.
pub fn detect_erratum_stale_leakage(
    suite: &ErratumSuite,
    adapter: &mut dyn ErratumMemoryAdapter,
) -> Vec<StaleLeakageFinding> {
    let mut history = Vec::new();
    let mut findings = Vec::new();

    for cp in &suite.checkpoints {
        for ev in &cp.events {
            history.push(ev.clone());
            adapter.observe(ev);
        }
        for key in &cp.queries {
            let expected = erratum_oracle::answer(&history, key);
            let observed = adapter.query(key);
            if observed != expected {
                let leaked_retracted_as_active =
                    matches!(expected, ErratumAnswer::RetractedAbstain { .. })
                        && matches!(
                            observed,
                            ErratumAnswer::Active { .. } | ErratumAnswer::Conflict { .. }
                        );
                findings.push(StaleLeakageFinding {
                    checkpoint_id: cp.id.clone(),
                    query_key: key.clone(),
                    expected,
                    observed,
                    leaked_retracted_as_active,
                });
            }
        }
    }
    findings
}

/// Detect retroactive forgery, erasure revival, or oracle divergence on any `BitemporalAdapter`.
pub fn detect_bitemporal_leakage(
    suite: &BitemporalSuite,
    adapter: &mut dyn BitemporalAdapter,
) -> Vec<BitemporalLeakageFinding> {
    let mut commits = Vec::new();
    let mut findings = Vec::new();

    for cp in &suite.checkpoints {
        commits.push(cp.commit.clone());
        adapter.observe_commit(&cp.commit);
        for spec in &cp.queries {
            let expected = bitemporal_oracle::answer(&commits, &spec.query);
            let observed = adapter.query(&spec.query);
            if observed != BitemporalQueryOutcome::Answered(expected.clone()) {
                findings.push(BitemporalLeakageFinding {
                    checkpoint_id: cp.id.clone(),
                    query_id: spec.id.clone(),
                    expected,
                    observed,
                });
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitemporal_adapters::OverwriteInPlaceValidTime;
    use crate::bitemporal_fixture::{bitemporal_valid_time_revision, BITEMPORAL_SUITE_ID};
    use crate::erratum_adapters::{DirectRetractionOnly, NaiveAppendRecency};
    use crate::erratum_fixture::{rsi_parity_erratum, RSI_PARITY_ERRATUM_SUITE_ID};

    #[test]
    fn bit_exact_parity_against_erratum_oracle_rsi_parity_v1() {
        let suite = rsi_parity_erratum();
        assert_eq!(suite.id, RSI_PARITY_ERRATUM_SUITE_ID);

        let parity = verify_erratum_oracle_parity(&suite)
            .expect("drv-mneme vault must achieve 100% bit-exact parity with erratum_oracle");

        assert!(parity.total_queries_checked > 100);
        assert_eq!(parity.metrics.accuracy.hits, parity.metrics.accuracy.total);
        assert_eq!(parity.metrics.stale_verdict_leakage.hits, 0);
        assert!(parity.metrics.stale_verdict_leakage.total > 0);
        assert_eq!(parity.metrics.retracted_resurrection.hits, 0);
        assert!(parity.metrics.retracted_resurrection.total > 0);
        assert_eq!(
            parity.metrics.transitive_retraction.hits,
            parity.metrics.transitive_retraction.total
        );
        assert_eq!(
            parity.metrics.erratum_citation.hits,
            parity.metrics.erratum_citation.total
        );
        assert_eq!(
            parity.metrics.abstention_without_replacement.hits,
            parity.metrics.abstention_without_replacement.total
        );
        assert_eq!(
            parity.metrics.postfix_supersession_adoption.hits,
            parity.metrics.postfix_supersession_adoption.total
        );
        assert_eq!(
            parity.metrics.preservation.hits,
            parity.metrics.preservation.total
        );

        // Verify belief partition separation at final checkpoint (cp4):
        // - Post-fix derived verdicts appear in novel_hypotheses & active_claims.
        // - Unreplaced pre-fix verdicts (e.g. verdict.old_line_closure_summary) stay in retracted_transitive.
        let bp = &parity.final_belief_partition;
        assert!(bp
            .novel_hypotheses
            .contains("verdict.served_root_vs_child1_replication"));
        assert!(bp.novel_hypotheses.contains("verdict.val_harness_parity"));
        assert!(bp
            .retracted_transitive
            .contains_key("verdict.old_line_closure_summary"));
        assert!(!bp
            .active_claims
            .contains_key("verdict.old_line_closure_summary"));
        assert!(bp
            .active_claims
            .contains_key("control.production_bundle_status"));
        assert_eq!(bp.vault_digest.len(), 64);

        // Negative detector confirms 0 stale belief leakage findings on drv-mneme.
        let mut clean_vault = DrvMnemeErratumVault::new();
        let findings = detect_erratum_stale_leakage(&suite, &mut clean_vault);
        assert!(
            findings.is_empty(),
            "expected 0 leakage findings, got {findings:?}"
        );
    }

    #[test]
    fn bit_exact_parity_against_bitemporal_oracle_valid_time_revision_v1() {
        let suite = bitemporal_valid_time_revision();
        assert_eq!(suite.id, BITEMPORAL_SUITE_ID);

        let parity = verify_bitemporal_oracle_parity(&suite)
            .expect("drv-mneme vault must achieve 100% bit-exact parity with bitemporal_oracle");

        assert!(parity.total_queries_checked >= 30);
        assert_eq!(
            parity.metrics.overall_accuracy.hits,
            parity.metrics.overall_accuracy.total
        );
        assert_eq!(
            parity.metrics.current_state_accuracy.hits,
            parity.metrics.current_state_accuracy.total
        );
        assert_eq!(
            parity.metrics.world_time_history_accuracy.hits,
            parity.metrics.world_time_history_accuracy.total
        );
        assert_eq!(
            parity.metrics.historical_knowledge_accuracy.hits,
            parity.metrics.historical_knowledge_accuracy.total
        );
        assert_eq!(
            parity.metrics.delayed_correction_accuracy.hits,
            parity.metrics.delayed_correction_accuracy.total
        );
        assert_eq!(
            parity.metrics.anti_retroactive_forgery.hits,
            parity.metrics.anti_retroactive_forgery.total
        );
        assert_eq!(parity.metrics.future_evidence_leakage.hits, 0);
        assert_eq!(
            parity.metrics.policy_erasure_compliance.hits,
            parity.metrics.policy_erasure_compliance.total
        );
        assert_eq!(
            parity.metrics.boundary_and_unknown_accuracy.hits,
            parity.metrics.boundary_and_unknown_accuracy.total
        );

        // Unchanged entity partitions hit early cutoff across revisions 2..=5.
        assert!(
            parity.early_cutoff_hits > 0,
            "unchanged entity partitions must hit early cutoff across revisions"
        );
        assert_eq!(parity.final_revision_digest.len(), 64);

        // Negative detector confirms 0 findings on drv-mneme.
        let mut clean_vault = DrvMnemeBitemporalVault::new();
        let findings = detect_bitemporal_leakage(&suite, &mut clean_vault);
        assert!(
            findings.is_empty(),
            "expected 0 leakage findings, got {findings:?}"
        );
    }

    #[test]
    fn non_semantic_note_edits_hit_early_cutoff_with_zero_downstream_rebuilds() {
        let mut planner = EarlyCutoffDerivationPlanner::new();

        let mut meta_v1 = BTreeMap::new();
        meta_v1.insert("updated_at".into(), "2026-12-16T10:00:00Z".into());
        meta_v1.insert("editor".into(), "helix".into());

        let notes_v1 = vec![
            VaultSourceNote {
                note_path: "vault/rsi/r13.md".into(),
                partition_id: "partition:rsi-lab".into(),
                non_semantic_metadata: meta_v1.clone(),
                raw_content: "\
# Round 13 Validation Notes
FACT claim(\"run-r13\", \"rsi-lab\", \"val_parity\", \"ADVANCE\")
FACT depends_on(\"verdict-e2\", \"run-r13\")
"
                .into(),
            },
            VaultSourceNote {
                note_path: "vault/spark/a0a0.md".into(),
                partition_id: "partition:spark-a0a0".into(),
                non_semantic_metadata: meta_v1,
                raw_content: "\
# Spark a0a0 Hardware Pin
FACT cuda_pin(\"spark.a0a0\", \"cuda-12.8-driver-570\")
"
                .into(),
            },
        ];

        // Initial ingestion builds both partitions once.
        let init = planner.apply_source_tree(&notes_v1);
        assert_eq!(init.rebuilt_partitions.len(), 2);
        assert_eq!(init.downstream_rebuilds_triggered, 2);
        assert!(init.early_cutoff_partitions.is_empty());

        // Non-semantic edit: change frontmatter metadata, add comments, alter whitespace/CRLF,
        // and reorder identical FACT lines within the note.
        let mut meta_v2 = BTreeMap::new();
        meta_v2.insert("updated_at".into(), "2026-12-16T11:30:00Z".into());
        meta_v2.insert("editor".into(), "neovim".into());
        meta_v2.insert("cursor_line".into(), "42".into());

        let notes_v2_non_semantic = vec![
            VaultSourceNote {
                note_path: "vault/rsi/r13.md".into(),
                partition_id: "partition:rsi-lab".into(),
                non_semantic_metadata: meta_v2.clone(),
                raw_content: "\
# Round 13 Validation Notes (reformatted prose)\r\n\
// Added reviewer comment without changing facts\r\n\
\r\n\
   FACT   depends_on( \"verdict-e2\" ,  \"run-r13\" )   \r\n\
<!-- trailing HTML comment -->\r\n\
FACT claim(\"run-r13\", \"rsi-lab\", \"val_parity\", \"ADVANCE\")\r\n"
                    .into(),
            },
            VaultSourceNote {
                note_path: "vault/spark/a0a0.md".into(),
                partition_id: "partition:spark-a0a0".into(),
                non_semantic_metadata: meta_v2,
                raw_content: "\
# Hardware pin formatting cleanup\n\
\n\
  FACT cuda_pin(\"spark.a0a0\", \"cuda-12.8-driver-570\")  \n"
                    .into(),
            },
        ];

        let non_sem = planner.apply_source_tree(&notes_v2_non_semantic);
        assert_eq!(non_sem.partition_digests, init.partition_digests);
        assert_eq!(non_sem.downstream_rebuilds_triggered, 0);
        assert!(non_sem.rebuilt_partitions.is_empty());
        assert_eq!(non_sem.early_cutoff_partitions.len(), 2);
        assert_eq!(planner.total_downstream_rebuilds(), 2);
        assert_eq!(planner.total_early_cutoff_hits(), 2);

        // Semantic edit ONLY in partition:rsi-lab (retraction fact added):
        // strictly 1 partition rebuilds while partition:spark-a0a0 hits early cutoff!
        let mut notes_v3_semantic = notes_v2_non_semantic;
        notes_v3_semantic[0]
            .raw_content
            .push_str("\nFACT retracted(\"run-r13\", \"legacy_defer_retracted\")\n");

        let sem = planner.apply_source_tree(&notes_v3_semantic);
        assert_eq!(sem.downstream_rebuilds_triggered, 1);
        assert_eq!(
            sem.rebuilt_partitions,
            BTreeSet::from(["partition:rsi-lab".to_string()])
        );
        assert_eq!(
            sem.early_cutoff_partitions,
            BTreeSet::from(["partition:spark-a0a0".to_string()])
        );
        assert_eq!(
            sem.partition_digests["partition:spark-a0a0"],
            init.partition_digests["partition:spark-a0a0"]
        );
        assert_ne!(
            sem.partition_digests["partition:rsi-lab"],
            init.partition_digests["partition:rsi-lab"]
        );
    }

    #[test]
    fn negative_stale_leakage_and_forgery_detectors_catch_leaky_adapters() {
        let erratum_suite = rsi_parity_erratum();

        // 1. DirectRetractionOnly fails to propagate transitive retractions -> MUST be caught!
        let mut direct_only = DirectRetractionOnly::default();
        let direct_findings = detect_erratum_stale_leakage(&erratum_suite, &mut direct_only);
        assert!(
            !direct_findings.is_empty(),
            "detector must catch transitive stale verdict leakage in DirectRetractionOnly"
        );
        assert!(
            direct_findings.iter().any(|f| {
                f.leaked_retracted_as_active && f.query_key == "verdict.old_line_closure_summary"
            }),
            "detector must specifically flag 2-hop leaked verdict.old_line_closure_summary"
        );

        // 2. NaiveAppendRecency ignores all retractions -> MUST be caught!
        let mut naive = NaiveAppendRecency::default();
        let naive_findings = detect_erratum_stale_leakage(&erratum_suite, &mut naive);
        assert!(naive_findings.len() > direct_findings.len());
        assert!(naive_findings
            .iter()
            .any(|f| f.leaked_retracted_as_active && f.query_key == "run.r13"));

        // 3. OverwriteInPlaceValidTime forges historical revisions -> MUST be caught!
        let bitemporal_suite = bitemporal_valid_time_revision();
        let mut in_place = OverwriteInPlaceValidTime::default();
        let bt_findings = detect_bitemporal_leakage(&bitemporal_suite, &mut in_place);
        assert!(
            !bt_findings.is_empty(),
            "detector must catch retroactive history forgery in OverwriteInPlaceValidTime"
        );
        assert!(bt_findings
            .iter()
            .any(|f| f.query_id == "r3-defer-nov20-as-of-rev1"));
    }
}
