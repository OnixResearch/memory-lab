//! Deterministic multi-seed fixture generator for PageIndex hierarchical
//! tree-navigation comparison (#20):
//! 1. `frozen_long_doc`: multi-document, multi-chapter, multi-section corpus
//!    testing section-context disambiguation, paraphrase cross-chapter routing,
//!    exact identifier lookup, multi-hop entity/section links, tight budget
//!    tradeoffs, missing unanswered queries, and wrong-scope distractors.
//! 2. `changing_evidence`: multi-checkpoint progression with corrections
//!    (supersessions), retractions without replacement, cross-section errata,
//!    active conflicts, and unaffected preservation controls.

use crate::pageindex_tree::{
    deterministic_token_count, oracle_changing_answer, oracle_frozen_answer, ChangingCaseKind,
    ChangingCheckpoint, ChangingQuerySpec, ChangingSuite, DocumentSpanRecord, ExpectedAnswer,
    FrozenCaseKind, FrozenQuerySpec, FrozenSuite, PageIndexSuite, RetrieverQueryInput, SpanStatus,
    VisibleTreeEvent, PAGEINDEX_SUITE_ID,
};

struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[allow(clippy::too_many_arguments)]
fn make_span(
    span_id: &str,
    doc_id: &str,
    doc_title: &str,
    chapter_id: &str,
    chapter_title: &str,
    section_id: &str,
    section_title: &str,
    revision: u64,
    scope: &str,
    source_id: &str,
    topic_key: &str,
    text: String,
    status: SpanStatus,
    entities: &[&str],
    cross_ref_sections: &[&str],
    supersedes: &[&str],
    cluster_id: &str,
) -> DocumentSpanRecord {
    let tokens = deterministic_token_count(&text);
    let bytes = text.len();
    DocumentSpanRecord {
        span_id: span_id.into(),
        doc_id: doc_id.into(),
        doc_title: doc_title.into(),
        chapter_id: chapter_id.into(),
        chapter_title: chapter_title.into(),
        section_id: section_id.into(),
        section_title: section_title.into(),
        revision,
        scope: scope.into(),
        source_id: source_id.into(),
        topic_key: topic_key.into(),
        text,
        tokens,
        bytes,
        status,
        entities: entities.iter().map(|s| (*s).to_string()).collect(),
        cross_ref_sections: cross_ref_sections
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        supersedes: supersedes.iter().map(|s| (*s).to_string()).collect(),
        cluster_id: cluster_id.into(),
    }
}

fn make_query_input(
    query_id: &str,
    question_text: &str,
    topic_hint: &str,
    target_scope: &str,
    query_entities: &[&str],
    budgets: (usize, usize, usize),
) -> RetrieverQueryInput {
    RetrieverQueryInput {
        query_id: query_id.into(),
        question_text: question_text.into(),
        topic_hint: topic_hint.into(),
        target_scope: target_scope.into(),
        query_entities: query_entities.iter().map(|s| (*s).to_string()).collect(),
        total_token_budget: budgets.0,
        max_leaf_spans: budgets.1,
        max_bytes: budgets.2,
    }
}

fn gold_ids_from_expected(expected: &ExpectedAnswer) -> Vec<String> {
    match expected {
        ExpectedAnswer::Unknown | ExpectedAnswer::RetractedAbstain { .. } => Vec::new(),
        ExpectedAnswer::Value { valid_span_ids, .. }
        | ExpectedAnswer::Conflict { valid_span_ids, .. } => valid_span_ids.clone(),
    }
}

/// Canonical default suite (seed 20).
pub fn default_pageindex_tree_suite() -> PageIndexSuite {
    pageindex_tree_suite_for_seed(20)
}

/// Deterministic multi-seed fixture generator.
pub fn pageindex_tree_suite_for_seed(seed: u64) -> PageIndexSuite {
    let mut rng = SplitMix64::new(seed);
    let emea_millions = 14 + (rng.next_u64() % 5);
    let apac_millions = 8 + (rng.next_u64() % 4);
    let rotation_days = 60 + ((rng.next_u64() % 4) * 15);
    let err_num = 4920 + (rng.next_u64() % 70);
    let err_code = format!("ERR-{err_num}-ZETA");
    let emea_val = format!("{emea_millions}.2M-EUR");
    let apac_val = format!("{apac_millions}.6M-USD");
    let rotation_val = format!("{rotation_days}-days");
    let tight_budget_tokens = 36 + ((rng.next_u64() % 3) as usize) * 2;
    let scope = "prod_fy26";

    // -----------------------------------------------------------------------
    // 1. Frozen long-document multi-section corpus
    // -----------------------------------------------------------------------
    let frozen_corpus = vec![
        make_span(
            "f_emea_res",
            "doc_treasury",
            "Global Treasury & Operations Manual",
            "ch_emea",
            "Chapter 1: EMEA Regional Operations — European standby liquidity caps and treasury limits",
            "sec_emea_res",
            "Section 1.1: EMEA Standby Liquidity & Contingency Reserve",
            1,
            scope,
            "src_treasury_1",
            "emea_contingency_reserve",
            format!(
                "Clause 1.1.2: Authorized regional holding ceiling fixed at {emea_val} for continuity buffers. (claim: {emea_val})"
            ),
            SpanStatus::Active,
            &["EMEA", "treasury"],
            &["sec_emea_cust"],
            &[],
            "cluster_reserve",
        ),
        make_span(
            "f_emea_cust",
            "doc_treasury",
            "Global Treasury & Operations Manual",
            "ch_emea",
            "Chapter 1: EMEA Regional Operations — European standby liquidity caps and treasury limits",
            "sec_emea_cust",
            "Section 1.2: EMEA Settlement Custodian & Clearing",
            1,
            scope,
            "src_treasury_2",
            "emea_custodian",
            "Clause 1.2.1: Primary clearing custodian designated as Frankfurt-ClearNet-A. (claim: Frankfurt-ClearNet-A)".into(),
            SpanStatus::Active,
            &["EMEA", "Frankfurt-ClearNet-A"],
            &[],
            &[],
            "cluster_custodian",
        ),
        make_span(
            "f_apac_res",
            "doc_treasury",
            "Global Treasury & Operations Manual",
            "ch_apac",
            "Chapter 2: APAC Regional Operations — Asia-Pacific standby liquidity caps and treasury limits",
            "sec_apac_res",
            "Section 2.1: APAC Standby Liquidity & Contingency Reserve",
            1,
            scope,
            "src_treasury_3",
            "apac_contingency_reserve",
            format!(
                "Clause 2.1.2: Authorized regional holding ceiling fixed at {apac_val} for continuity buffers. (claim: {apac_val})"
            ),
            SpanStatus::Active,
            &["APAC", "Asia-Pacific", "treasury"],
            &["sec_apac_cust"],
            &[],
            "cluster_reserve",
        ),
        make_span(
            "f_apac_cust",
            "doc_treasury",
            "Global Treasury & Operations Manual",
            "ch_apac",
            "Chapter 2: APAC Regional Operations — Asia-Pacific standby liquidity caps and treasury limits",
            "sec_apac_cust",
            "Section 2.2: APAC Settlement Custodian",
            1,
            scope,
            "src_treasury_4",
            "apac_custodian",
            "Clause 2.2.1: Primary clearing custodian designated as Singapore-MAS-Link. (claim: Singapore-MAS-Link)".into(),
            SpanStatus::Active,
            &["APAC", "Singapore-MAS-Link"],
            &[],
            &[],
            "cluster_custodian",
        ),
        make_span(
            "f_cipher",
            "doc_security",
            "Platform Security & Incident Protocols",
            "ch_crypto",
            "Chapter 3: Cryptographic Standards & Key Rotation",
            "sec_cipher",
            "Section 3.1: Transport Encryption & Cipher Suites",
            1,
            scope,
            "src_sec_1",
            "cipher_suite",
            "Protocol 3.1.4: Mandatory tunnel encryption standard is AES-256-GCM-v3 across edge relays. (claim: AES-256-GCM-v3)".into(),
            SpanStatus::Active,
            &["AES-256-GCM-v3", "encryption"],
            &[],
            &[],
            "cluster_crypto",
        ),
        make_span(
            "f_rotation",
            "doc_security",
            "Platform Security & Incident Protocols",
            "ch_crypto",
            "Chapter 3: Cryptographic Standards & Key Rotation",
            "sec_rotation",
            "Section 3.2: Hardware Key Rotation Cadence",
            1,
            scope,
            "src_sec_2",
            "hsm_rotation",
            format!(
                "Schedule 3.2.1: HSM root signing keys rotate every {rotation_val} under dual-custody signoff; lease faults link to escalation protocol. (claim: {rotation_val})"
            ),
            SpanStatus::Active,
            &["HSM", "cryptographic", "lease"],
            &["sec_escalation"],
            &[],
            "cluster_crypto",
        ),
        make_span(
            "f_err_code",
            "doc_security",
            "Platform Security & Incident Protocols",
            "ch_incident",
            "Chapter 4: Incident Diagnostics & Escalation Matrix",
            "sec_incident_codes",
            "Section 4.1: Rare Error Code Registry",
            1,
            scope,
            "src_sec_3",
            "err_rare_code",
            format!(
                "Diagnostic register entry {err_code} maps to quorum-lease-split recovery playbook. (claim: quorum-lease-split)"
            ),
            SpanStatus::Active,
            &[&err_code, "quorum-lease-split"],
            &["sec_escalation"],
            &[],
            "cluster_incident",
        ),
        make_span(
            "f_err_noise_1",
            "doc_security",
            "Platform Security & Incident Protocols",
            "ch_incident",
            "Chapter 4: Incident Diagnostics & Escalation Matrix",
            "sec_incident_codes",
            "Section 4.1: Rare Error Code Registry",
            1,
            scope,
            "src_sec_3b",
            "err_noise_1",
            "Diagnostic register preamble: operators verify checksums before invoking recovery playbooks across regional cluster nodes during maintenance windows.".into(),
            SpanStatus::Active,
            &["diagnostic", "playbook"],
            &[],
            &[],
            "cluster_incident_noise",
        ),
        make_span(
            "f_escalation",
            "doc_security",
            "Platform Security & Incident Protocols",
            "ch_incident",
            "Chapter 4: Incident Diagnostics & Escalation Matrix",
            "sec_escalation",
            "Section 4.2: On-Call Escalation Matrix",
            1,
            scope,
            "src_sec_4",
            "crypto_escalation",
            "Paging directive: Sev-1 cryptographic lease faults escalate to SecOps-Tier-Alpha immediately. (claim: SecOps-Tier-Alpha)".into(),
            SpanStatus::Active,
            &["HSM", "cryptographic", "lease", "SecOps-Tier-Alpha"],
            &["sec_rotation"],
            &[],
            "cluster_incident",
        ),
        make_span(
            "f_boilerplate_1",
            "doc_compliance",
            "Regulatory Filings & Glossary",
            "ch_glossary",
            "Chapter 5: Terminology & Legacy Appendix",
            "sec_glossary",
            "Section 5.1: Terminology Definitions",
            1,
            scope,
            "src_comp_1",
            "glossary_terms",
            "Glossary entry: standby liquidity cap European operations regional holding ceiling definitions and audit terminology for boilerplate templates.".into(),
            SpanStatus::Active,
            &["glossary"],
            &[],
            &[],
            "cluster_boilerplate",
        ),
        make_span(
            "f_boilerplate_2",
            "doc_compliance",
            "Regulatory Filings & Glossary",
            "ch_glossary",
            "Chapter 5: Terminology & Legacy Appendix",
            "sec_legacy_appendix",
            "Section 5.2: Legacy Template Appendix",
            1,
            scope,
            "src_comp_2",
            "legacy_appendix",
            "Appendix note: standby liquidity cap for European operations in deprecated templates referenced template-cap-placeholder. (claim: template-cap-placeholder)".into(),
            SpanStatus::Active,
            &["template"],
            &[],
            &[],
            "cluster_boilerplate",
        ),
        make_span(
            "f_wrong_scope",
            "doc_compliance",
            "Regulatory Filings & Glossary",
            "ch_archive",
            "Chapter 6: Archived FY24 Drafts",
            "sec_archive_emea",
            "Section 6.1: Archived FY24 Draft Reserve",
            1,
            "archive_fy24",
            "src_archive_1",
            "archive_only_cap",
            "Archived FY24 draft: legacy archive-only treasury cap provisionally 8.0M-EUR. (claim: 8.0M-EUR)".into(),
            SpanStatus::WrongScope,
            &["FY24", "archive"],
            &[],
            &[],
            "cluster_wrong_scope",
        ),
    ];

    let mut frozen_queries = Vec::new();
    let frozen_defs = [
        (
            "fq_section_emea",
            "What is the EMEA regional holding ceiling?",
            "emea_contingency_reserve",
            vec!["EMEA"],
            220usize,
            FrozenCaseKind::SectionContextDisambiguation,
            "emea_section_disambig",
        ),
        (
            "fq_section_apac",
            "What is the APAC regional holding ceiling?",
            "apac_contingency_reserve",
            vec!["APAC"],
            220usize,
            FrozenCaseKind::SectionContextDisambiguation,
            "apac_section_disambig",
        ),
        (
            "fq_paraphrase_emea",
            "What is the standby liquidity cap for European operations?",
            "emea_contingency_reserve",
            vec!["European"],
            220usize,
            FrozenCaseKind::ParaphraseCrossChapter,
            "emea_paraphrase",
        ),
        (
            "fq_exact_err_code",
            &format!("Which recovery playbook corresponds to diagnostic code {err_code}?"),
            "err_rare_code",
            vec![err_code.as_str()],
            200usize,
            FrozenCaseKind::ExactIdentifierLookup,
            "exact_err_lookup",
        ),
        (
            "fq_multihop_escalation",
            "After HSM root key rotation faults, which team handles Sev-1 cryptographic lease escalation?",
            "crypto_escalation",
            vec!["HSM", "cryptographic", "lease"],
            240usize,
            FrozenCaseKind::MultiHopEntitySection,
            "multihop_escalation",
        ),
        (
            "fq_tight_budget_err",
            &format!("Which playbook resolves {err_code}?"),
            "err_rare_code",
            vec![err_code.as_str()],
            tight_budget_tokens,
            FrozenCaseKind::TightBudgetTradeoff,
            "tight_budget_tradeoff",
        ),
        (
            "fq_missing_antarctica",
            "What is the Antarctica regional contingency reserve ceiling?",
            "antarctica_reserve",
            vec!["Antarctica"],
            200usize,
            FrozenCaseKind::MissingUnanswered,
            "missing_unanswered",
        ),
        (
            "fq_wrong_scope_archive",
            "What is the FY24 legacy archive-only treasury cap?",
            "archive_only_cap",
            vec!["FY24", "archive"],
            220usize,
            FrozenCaseKind::WrongScopeDistractor,
            "wrong_scope_only",
        ),
    ];

    for (qid, qtext, topic, ents, budget, kind, hidden) in frozen_defs {
        let expected = oracle_frozen_answer(&frozen_corpus, topic, scope);
        let gold_span_ids = gold_ids_from_expected(&expected);
        frozen_queries.push(FrozenQuerySpec {
            visible: make_query_input(qid, qtext, topic, scope, &ents, (budget, 3, 2048)),
            case_kind: kind,
            expected_answer: expected,
            gold_span_ids,
            hidden_gold_label: hidden.into(),
        });
    }

    // -----------------------------------------------------------------------
    // 2. Changing-evidence (correction + retraction) multi-checkpoint suite
    // -----------------------------------------------------------------------
    let tls_v1 = "TLS-1.2-legacy";
    let tls_v2 = "TLS-1.3-strict";
    let tls_v3 = "TLS-1.3-PQ-hybrid";
    let cap_v1 = format!("{}M-USD", 20 + (rng.next_u64() % 10));
    let cap_v2 = format!("{}M-USD", 35 + (rng.next_u64() % 10));

    let cp1_events = vec![
        VisibleTreeEvent::InsertSpan(make_span(
            "c_tls_1",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_net",
            "Chapter 1: Network & Edge Gateway Policy",
            "sec_tls",
            "Section 1.1: Gateway Transport Encryption Protocol",
            1,
            scope,
            "src_live_1",
            "gateway_tls",
            format!("Gateway transport encryption protocol baseline set to {tls_v1}. (claim: {tls_v1})"),
            SpanStatus::Active,
            &["gateway", "TLS", "protocol"],
            &[],
            &[],
            "cl_tls",
        )),
        VisibleTreeEvent::InsertSpan(make_span(
            "c_dns_1",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_net",
            "Chapter 1: Network & Edge Gateway Policy",
            "sec_dns",
            "Section 1.2: Authoritative DNS Failover Cluster",
            1,
            scope,
            "src_live_2",
            "dns_failover",
            "Primary authoritative DNS failover cluster assigned to dns-core-west. (claim: dns-core-west)".into(),
            SpanStatus::Active,
            &["DNS", "failover", "dns-core-west"],
            &[],
            &[],
            "cl_dns",
        )),
        VisibleTreeEvent::InsertSpan(make_span(
            "c_cap_1",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_fin",
            "Chapter 2: Automated Settlement Limits",
            "sec_cap",
            "Section 2.1: Daily Automated Settlement Ceiling",
            1,
            scope,
            "src_live_3",
            "daily_settlement_cap",
            format!("Daily automated settlement ceiling initialized to {cap_v1}. (claim: {cap_v1})"),
            SpanStatus::Active,
            &["settlement", "ceiling"],
            &["sec_errata"],
            &[],
            "cl_cap",
        )),
        VisibleTreeEvent::InsertSpan(make_span(
            "c_vend_1",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_fin",
            "Chapter 2: Automated Settlement Limits",
            "sec_vendor",
            "Section 2.2: Temporary Vendor Settlement Bridge",
            1,
            scope,
            "src_live_4",
            "vendor_bridge",
            "Temporary vendor settlement bridge authorized for BridgeCorp-Old. (claim: BridgeCorp-Old)".into(),
            SpanStatus::Active,
            &["vendor", "bridge", "BridgeCorp-Old"],
            &[],
            &[],
            "cl_vend",
        )),
        VisibleTreeEvent::InsertSpan(make_span(
            "c_quor_1",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_audit",
            "Chapter 3: Compliance, Quorum & Errata",
            "sec_quorum",
            "Section 3.1: Dual-Approval Hardware Quorum",
            1,
            scope,
            "src_live_5",
            "hardware_quorum",
            "Treasury hardware quorum rule requires 2-of-3 hardware signers. (claim: 2-of-3)".into(),
            SpanStatus::Active,
            &["quorum", "hardware"],
            &[],
            &[],
            "cl_quor",
        )),
    ];

    let cp2_events = vec![
        VisibleTreeEvent::SupersedeSpan {
            old_span_id: "c_tls_1".into(),
            new_span: make_span(
                "c_tls_2",
                "doc_ops_live",
                "Live Operations & Security Runbook",
                "ch_net",
                "Chapter 1: Network & Edge Gateway Policy",
                "sec_tls",
                "Section 1.1: Gateway Transport Encryption Protocol",
                2,
                scope,
                "src_live_6",
                "gateway_tls",
                format!("Security update: gateway transport protocol upgraded to {tls_v2}. (claim: {tls_v2})"),
                SpanStatus::Active,
                &["gateway", "TLS", "protocol"],
                &[],
                &["c_tls_1"],
                "cl_tls",
            ),
        },
        VisibleTreeEvent::RetractSpan {
            span_id: "c_vend_1".into(),
            reason: "vendor bridge decommissioned without replacement".into(),
        },
    ];

    let cp3_events = vec![
        VisibleTreeEvent::SupersedeSpan {
            old_span_id: "c_cap_1".into(),
            new_span: make_span(
                "c_cap_2",
                "doc_ops_live",
                "Live Operations & Security Runbook",
                "ch_audit",
                "Chapter 3: Compliance, Quorum & Errata",
                "sec_errata",
                "Section 3.2: Treasury Errata & Amended Limits",
                2,
                scope,
                "src_live_7",
                "daily_settlement_cap",
                format!(
                    "Board erratum amended daily settlement ceiling to {cap_v2}. (claim: {cap_v2})"
                ),
                SpanStatus::Active,
                &["settlement", "ceiling", "erratum"],
                &["sec_cap"],
                &["c_cap_1"],
                "cl_cap",
            ),
        },
        VisibleTreeEvent::InsertSpan(make_span(
            "c_eu_1",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_audit",
            "Chapter 3: Compliance, Quorum & Errata",
            "sec_eu_quorum",
            "Section 3.3: EU Signing Mode",
            1,
            scope,
            "src_live_8",
            "eu_signing_mode",
            "EU signing mode directive alpha specifies strict-hsm. (claim: strict-hsm)".into(),
            SpanStatus::Active,
            &["EU", "signing"],
            &[],
            &[],
            "cl_eu",
        )),
        VisibleTreeEvent::InsertSpan(make_span(
            "c_eu_2",
            "doc_ops_live",
            "Live Operations & Security Runbook",
            "ch_audit",
            "Chapter 3: Compliance, Quorum & Errata",
            "sec_eu_quorum",
            "Section 3.3: EU Signing Mode",
            1,
            scope,
            "src_live_9",
            "eu_signing_mode",
            "EU signing mode directive beta specifies threshold-mpc. (claim: threshold-mpc)".into(),
            SpanStatus::Active,
            &["EU", "signing"],
            &[],
            &[],
            "cl_eu",
        )),
    ];

    let cp4_events = vec![
        VisibleTreeEvent::RetractSpan {
            span_id: "c_cap_2".into(),
            reason: "board settlement erratum suspended pending audit".into(),
        },
        VisibleTreeEvent::SupersedeSpan {
            old_span_id: "c_tls_2".into(),
            new_span: make_span(
                "c_tls_3",
                "doc_ops_live",
                "Live Operations & Security Runbook",
                "ch_net",
                "Chapter 1: Network & Edge Gateway Policy",
                "sec_tls",
                "Section 1.1: Gateway Transport Encryption Protocol",
                3,
                scope,
                "src_live_10",
                "gateway_tls",
                format!("Finalized directive mandates {tls_v3} on all gateways. (claim: {tls_v3})"),
                SpanStatus::Active,
                &["gateway", "TLS", "protocol"],
                &[],
                &["c_tls_2"],
                "cl_tls",
            ),
        },
    ];

    let raw_checkpoints = vec![
        (
            "cp1_initial",
            cp1_events,
            vec![
                (
                    "cq1_tls",
                    "What is the gateway transport encryption protocol?",
                    "gateway_tls",
                    vec!["gateway", "TLS"],
                    ChangingCaseKind::UnaffectedFact,
                    "init_tls",
                ),
                (
                    "cq1_dns",
                    "Which cluster handles authoritative DNS failover?",
                    "dns_failover",
                    vec!["DNS", "failover"],
                    ChangingCaseKind::UnaffectedFact,
                    "init_dns",
                ),
                (
                    "cq1_vendor",
                    "Which vendor bridge is authorized for temporary settlement?",
                    "vendor_bridge",
                    vec!["vendor", "bridge"],
                    ChangingCaseKind::UnaffectedFact,
                    "init_vendor",
                ),
            ],
        ),
        (
            "cp2_correction_retraction",
            cp2_events,
            vec![
                (
                    "cq2_tls_corr",
                    "What is the current gateway transport encryption protocol?",
                    "gateway_tls",
                    vec!["gateway", "TLS"],
                    ChangingCaseKind::CorrectedFact,
                    "corr_tls_v2",
                ),
                (
                    "cq2_vendor_ret",
                    "Which temporary vendor bridge is currently authorized for settlement?",
                    "vendor_bridge",
                    vec!["vendor", "bridge"],
                    ChangingCaseKind::RetractedFact,
                    "ret_vendor",
                ),
                (
                    "cq2_dns_pres",
                    "Which cluster handles authoritative DNS failover?",
                    "dns_failover",
                    vec!["DNS", "failover"],
                    ChangingCaseKind::UnaffectedFact,
                    "pres_dns",
                ),
                (
                    "cq2_missing",
                    "What is the lunar backup relay port?",
                    "lunar_relay",
                    vec!["lunar"],
                    ChangingCaseKind::MissingFact,
                    "missing_cp2",
                ),
            ],
        ),
        (
            "cp3_cross_section_conflict",
            cp3_events,
            vec![
                (
                    "cq3_cap_cross",
                    "What is the amended daily automated settlement ceiling?",
                    "daily_settlement_cap",
                    vec!["settlement", "ceiling"],
                    ChangingCaseKind::CrossSectionCorrection,
                    "cross_cap_v2",
                ),
                (
                    "cq3_vendor_still_ret",
                    "Which temporary vendor bridge is authorized for settlement?",
                    "vendor_bridge",
                    vec!["vendor", "bridge"],
                    ChangingCaseKind::RetractedFact,
                    "still_ret_vendor",
                ),
                (
                    "cq3_quor_pres",
                    "How many hardware signers are required by the treasury quorum rule?",
                    "hardware_quorum",
                    vec!["quorum", "hardware"],
                    ChangingCaseKind::UnaffectedFact,
                    "pres_quor",
                ),
                (
                    "cq3_eu_conflict",
                    "What is the active EU signing mode?",
                    "eu_signing_mode",
                    vec!["EU", "signing"],
                    ChangingCaseKind::ConflictFact,
                    "conflict_eu",
                ),
            ],
        ),
        (
            "cp4_second_retraction",
            cp4_events,
            vec![
                (
                    "cq4_tls_final",
                    "What is the finalized gateway transport encryption protocol?",
                    "gateway_tls",
                    vec!["gateway", "TLS"],
                    ChangingCaseKind::CorrectedFact,
                    "corr_tls_v3",
                ),
                (
                    "cq4_cap_ret",
                    "What is the daily automated settlement ceiling?",
                    "daily_settlement_cap",
                    vec!["settlement", "ceiling"],
                    ChangingCaseKind::RetractedFact,
                    "ret_cap_v2",
                ),
                (
                    "cq4_dns_pres",
                    "Which cluster handles authoritative DNS failover?",
                    "dns_failover",
                    vec!["DNS", "failover"],
                    ChangingCaseKind::UnaffectedFact,
                    "pres_dns_final",
                ),
                (
                    "cq4_quor_pres",
                    "How many hardware signers are required by the treasury quorum rule?",
                    "hardware_quorum",
                    vec!["quorum", "hardware"],
                    ChangingCaseKind::UnaffectedFact,
                    "pres_quor_final",
                ),
            ],
        ),
    ];

    let mut checkpoints = Vec::new();
    let mut prefix_events = Vec::new();
    for (cp_id, events, qdefs) in raw_checkpoints {
        prefix_events.extend(events.iter().cloned());
        let mut queries = Vec::new();
        for (qid, qtext, topic, ents, kind, hidden) in qdefs {
            let expected =
                oracle_changing_answer(&prefix_events, topic, scope).expect("valid fixture oracle");
            let gold_span_ids = gold_ids_from_expected(&expected);
            queries.push(ChangingQuerySpec {
                visible: make_query_input(qid, qtext, topic, scope, &ents, (220, 3, 2048)),
                case_kind: kind,
                expected_answer: expected,
                gold_span_ids,
                hidden_gold_label: hidden.into(),
            });
        }
        checkpoints.push(ChangingCheckpoint {
            id: cp_id.into(),
            events,
            queries,
        });
    }

    PageIndexSuite {
        id: PAGEINDEX_SUITE_ID.into(),
        seed,
        frozen: FrozenSuite {
            id: format!("{PAGEINDEX_SUITE_ID}-frozen"),
            corpus: frozen_corpus,
            queries: frozen_queries,
        },
        changing: ChangingSuite {
            id: format!("{PAGEINDEX_SUITE_ID}-changing"),
            checkpoints,
        },
    }
}
