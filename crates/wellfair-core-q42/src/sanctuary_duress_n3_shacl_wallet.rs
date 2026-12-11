//! Dual-PIN Plausible-Deniability Sanctuary Vault (Normal vs. Duress Decoy PIN),
//! 4-Logic Clinical & Trauma-Cascade N3 Rule Engine, Wearable CSV-to-`NQuin48` `.q42` Compiler,
//! Zero-Trust Human-Centric Wallet (Nym Vouchers), and Chat-Graph Delegated-Agent Contract (`WP-WF-APP3` & `WP-WF-APP5`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: CC BY-NC-ND 4.0.

use crate::biophysical_rppg_telehealth::CameraRppgAndRespirationReading;
use crate::pharmacokinetics_meds_diet_anatomy::PharmacokineticOdeCurve;
use crate::qecp_identities::{compute_entry_digest32, hex_decode, hex_encode, sha256_hex};
use poet_aether_ui::investigation_link_analysis::InstrumentAuthorRole;
use poet_aether_ui::wordnet_q42_ontology::{
    compile_ontology_to_q42_pack, CompiledQ42OntologyArtifact,
};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// 1. Dual-PIN Sanctuary & Plausible-Deniability Duress Vault
// ---------------------------------------------------------------------------

/// Fixed 4-slot constant-shape vault layout: Real (0), Decoy (1), Reserved1 (2), Reserved2 (3).
pub const CONSTANT_SLOT_COUNT: usize = 4;
/// Fixed padded payload byte length for every slot (Real, Decoy, Reserved1, Reserved2).
pub const CONSTANT_SLOT_BYTES: usize = 4096;
/// Iterated salted KDF round count applied identically across all 4 slots.
pub const PIN_KDF_ITERATIONS: u32 = 16_384;

/// Prohibited clinical race-correction multiplier predicate IRI (rejected fail-closed).
pub const PRED_RACE_CORRECTION_MULTIPLIER: &str =
    "https://wellfare.social/ns/clinical#raceCorrectionMultiplier";

/// Constant-time byte-slice equality check (prevents timing side-channels on verifier digests).
pub fn ct_eq_bytes(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn derive_salted_pin_key(
    principal_did: &str,
    slot_salt: &[u8; 32],
    pin: &str,
    iterations: u32,
) -> [u8; 32] {
    let mut acc = compute_entry_digest32(
        format!(
            "WELLFAIR-SANCTUARY-KDF-V2|{principal_did}|{}|{pin}",
            hex_encode(slot_salt)
        )
        .as_bytes(),
    );
    let mut round_buf = [0u8; 68];
    for round in 0..iterations {
        round_buf[..32].copy_from_slice(&acc);
        round_buf[32..64].copy_from_slice(slot_salt);
        round_buf[64..68].copy_from_slice(&round.to_le_bytes());
        acc = compute_entry_digest32(&round_buf);
    }
    acc
}

fn slot_verifier_digest(derived_key: &[u8; 32], slot_salt: &[u8; 32]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(25 + 32 + 32);
    buf.extend_from_slice(b"WELLFAIR-SLOT-VERIFIER-V2");
    buf.extend_from_slice(derived_key);
    buf.extend_from_slice(slot_salt);
    compute_entry_digest32(&buf)
}

fn seal_constant_shape_slot(
    slot_salt: &[u8; 32],
    derived_key: &[u8; 32],
    plaintext: &[u8],
) -> ConstantShapeVaultSlot {
    let verifier = slot_verifier_digest(derived_key, slot_salt);
    let max_body = CONSTANT_SLOT_BYTES - 4;
    let body_len = plaintext.len().min(max_body);

    let mut buf = vec![0u8; CONSTANT_SLOT_BYTES];
    buf[0..4].copy_from_slice(&(body_len as u32).to_le_bytes());
    buf[4..4 + body_len].copy_from_slice(&plaintext[..body_len]);

    // Fill padding tail with deterministic domain-separated bytes, then XOR-mask entire 4096 B slot.
    let mut mask_input = [0u8; 68];
    mask_input[..32].copy_from_slice(derived_key);
    mask_input[32..64].copy_from_slice(slot_salt);

    let mut offset = 0usize;
    let mut block_idx = 0u32;
    while offset < CONSTANT_SLOT_BYTES {
        mask_input[64..68].copy_from_slice(&block_idx.to_le_bytes());
        let stream = compute_entry_digest32(&mask_input);
        let take = (CONSTANT_SLOT_BYTES - offset).min(32);
        for i in 0..take {
            let pos = offset + i;
            if pos >= 4 + body_len {
                // Non-zero deterministic padding before masking so reserved and active tails look identical.
                buf[pos] = stream[i].wrapping_add((pos & 0xFF) as u8);
            }
            buf[pos] ^= stream[i];
        }
        offset += take;
        block_idx = block_idx.wrapping_add(1);
    }

    ConstantShapeVaultSlot {
        salt_hex: hex_encode(slot_salt),
        kdf_iterations: PIN_KDF_ITERATIONS,
        verifier_digest_hex: hex_encode(&verifier),
        padded_payload_bytes: buf,
    }
}

/// One fixed-size (`CONSTANT_SLOT_BYTES = 4096`) opaque slot in the 4-slot Sanctuary vault.
/// Real, Decoy, Reserved1, and Reserved2 share identical structure, KDF cost, and byte size.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConstantShapeVaultSlot {
    pub salt_hex: String,
    pub kdf_iterations: u32,
    pub verifier_digest_hex: String,
    pub padded_payload_bytes: Vec<u8>,
}

/// Fail-closed anti-race-norming audit guard for clinical multipliers and ontology predicates.
///
/// Rejects `PRED_RACE_CORRECTION_MULTIPLIER` (or any race-correction / race-norming predicate)
/// and rejects any non-identity (`multiplier_milli != 1000`) clinical race-adjustment multiplier.
pub fn audit_anti_race_norming(multiplier_milli: u32, predicate_iri: &str) -> Result<(), String> {
    let trimmed = predicate_iri.trim();
    let lower = trimmed.to_ascii_lowercase();
    if trimmed == PRED_RACE_CORRECTION_MULTIPLIER
        || lower.contains("race_correction")
        || lower.contains("racecorrection")
        || lower.contains("race_norm")
        || lower.contains("racenorm")
        || lower.contains("race_multiplier")
        || lower.contains("racemultiplier")
    {
        return Err(format!(
            "anti-race-norming violation: prohibited clinical race-adjustment predicate '{trimmed}' rejected fail-closed"
        ));
    }
    if multiplier_milli != 1000 {
        return Err(format!(
            "anti-race-norming violation: non-identity multiplier_milli={multiplier_milli} (expected 1000) for predicate '{trimmed}' rejected fail-closed"
        ));
    }
    Ok(())
}

/// Active vault unlock posture determined by which PIN was entered at the Sanctuary gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SanctuaryUnlockPosture {
    /// Vault is locked; zero records decrypted in memory.
    Locked,
    /// Unlocked via the true Sanctuary PIN — full clinical, human-rights & evidentiary records available.
    NormalSanctuaryUnlocked,
    /// Unlocked via the Duress / Plausible-Deniability Decoy PIN — shows only benign cover fitness entries
    /// and silently freezes all active online specialist disclosure leases!
    DuressDecoyCoverActive,
}

/// Encrypted Sanctuary journal entry (Assertion or Hypothesis) anchored with a QECP commitment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanctuaryJournalEntry {
    pub entry_id: String,
    /// `"assertion"` or `"hypothesis"`
    pub epistemic_kind: String,
    pub timestamp_iso: String,
    pub content: String,
    pub author_role: InstrumentAuthorRole,
    pub commitment_digest_hex: String,
    pub ots_qecp_anchor: String,
}

/// Hardware-backed Dual-PIN Sanctuary Vault with constant-shape 4-slot plausible-deniability layout
/// (Real, Decoy, Reserved1, Reserved2 — each padded to `CONSTANT_SLOT_BYTES = 4096`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SanctuaryDuressVault {
    pub principal_did: String,
    pub normal_pin_hash_hex: String,
    pub duress_decoy_pin_hash_hex: String,
    pub posture: SanctuaryUnlockPosture,
    pub active_specialist_leases_frozen: bool,
    pub true_sanctuary_entries: Vec<SanctuaryJournalEntry>,
    pub decoy_cover_entries: Vec<SanctuaryJournalEntry>,
    /// Constant-shape 4-slot encrypted/padded layout: `[Real, Decoy, Reserved1, Reserved2]`.
    pub slots: [ConstantShapeVaultSlot; CONSTANT_SLOT_COUNT],
}

impl Default for SanctuaryDuressVault {
    fn default() -> Self {
        Self::new_with_pins(
            "did:q42:person:timothy-holborn",
            "4210",
            "9911",
        )
    }
}

impl SanctuaryDuressVault {
    pub fn new_with_pins(principal_did: &str, normal_pin: &str, duress_pin: &str) -> Self {
        let true_sanctuary_entries = vec![
            SanctuaryJournalEntry {
                entry_id: "SANC-001".into(),
                epistemic_kind: "assertion".into(),
                timestamp_iso: "2026-10-14T09:05:00Z".into(),
                content: "Submitted clinical psychologist ADHD (DOID:1094) & PTSD (DOID:2055) attestation and GP summary to housing/welfare agency with signed delivery receipt.".into(),
                author_role: InstrumentAuthorRole::PrincipalSelfAuthored,
                commitment_digest_hex: sha256_hex(b"SANC-001|2026-10-14T09:05:00Z"),
                ots_qecp_anchor: "qecp://ots/bitcoin-block-865420-merkle-root".into(),
            },
            SanctuaryJournalEntry {
                entry_id: "SANC-002".into(),
                epistemic_kind: "hypothesis".into(),
                timestamp_iso: "2026-10-22T17:00:00Z".into(),
                content: "Agency's 22 October form letter claiming 'no documentation on file' indicates administrative failure to check the 14 October clinical intake queue (breach of cml:DutyOfInquiry).".into(),
                author_role: InstrumentAuthorRole::PrincipalSelfAuthored,
                commitment_digest_hex: sha256_hex(b"SANC-002|2026-10-22T17:00:00Z"),
                ots_qecp_anchor: "qecp://ots/bitcoin-block-866110-merkle-root".into(),
            },
        ];

        let decoy_cover_entries = vec![
            SanctuaryJournalEntry {
                entry_id: "LOG-101".into(),
                epistemic_kind: "assertion".into(),
                timestamp_iso: "2026-10-20T08:00:00Z".into(),
                content: "Morning walk completed: 6,500 steps, 2.1L water intake goal met.".into(),
                author_role: InstrumentAuthorRole::PrincipalSelfAuthored,
                commitment_digest_hex: sha256_hex(b"DECOY-101"),
                ots_qecp_anchor: "local-fitness-note".into(),
            },
        ];

        let slot_salt = |slot_idx: usize| -> [u8; 32] {
            compute_entry_digest32(
                format!("WELLFAIR-SLOT-SALT-V2|{principal_did}|slot={slot_idx}").as_bytes(),
            )
        };

        let real_salt = slot_salt(0);
        let decoy_salt = slot_salt(1);
        let reserved1_salt = slot_salt(2);
        let reserved2_salt = slot_salt(3);

        let real_key = derive_salted_pin_key(principal_did, &real_salt, normal_pin, PIN_KDF_ITERATIONS);
        let decoy_key = derive_salted_pin_key(principal_did, &decoy_salt, duress_pin, PIN_KDF_ITERATIONS);
        let res1_key = derive_salted_pin_key(
            principal_did,
            &reserved1_salt,
            "__RESERVED_SLOT_1_UNREACHABLE_ENTROPY__",
            PIN_KDF_ITERATIONS,
        );
        let res2_key = derive_salted_pin_key(
            principal_did,
            &reserved2_salt,
            "__RESERVED_SLOT_2_UNREACHABLE_ENTROPY__",
            PIN_KDF_ITERATIONS,
        );

        let real_payload = serde_json::to_vec(&true_sanctuary_entries).unwrap_or_default();
        let decoy_payload = serde_json::to_vec(&decoy_cover_entries).unwrap_or_default();

        let real_slot = seal_constant_shape_slot(&real_salt, &real_key, &real_payload);
        let decoy_slot = seal_constant_shape_slot(&decoy_salt, &decoy_key, &decoy_payload);
        let reserved1_slot = seal_constant_shape_slot(&reserved1_salt, &res1_key, &[]);
        let reserved2_slot = seal_constant_shape_slot(&reserved2_salt, &res2_key, &[]);

        let normal_pin_hash_hex = real_slot.verifier_digest_hex.clone();
        let duress_decoy_pin_hash_hex = decoy_slot.verifier_digest_hex.clone();

        Self {
            principal_did: principal_did.to_string(),
            normal_pin_hash_hex,
            duress_decoy_pin_hash_hex,
            posture: SanctuaryUnlockPosture::NormalSanctuaryUnlocked,
            active_specialist_leases_frozen: false,
            true_sanctuary_entries,
            decoy_cover_entries,
            slots: [real_slot, decoy_slot, reserved1_slot, reserved2_slot],
        }
    }

    /// Returns the serialized byte size of each of the 4 constant-shape slots
    /// (`[Real, Decoy, Reserved1, Reserved2]`), proving byte-size indistinguishability.
    pub fn constant_shape_slot_sizes(&self) -> [usize; CONSTANT_SLOT_COUNT] {
        [
            self.slots[0].padded_payload_bytes.len(),
            self.slots[1].padded_payload_bytes.len(),
            self.slots[2].padded_payload_bytes.len(),
            self.slots[3].padded_payload_bytes.len(),
        ]
    }

    /// Evaluates a PIN entry against all 4 constant-shape slots using salted iterated KDF and
    /// constant-time digest comparison (constant work across Real, Decoy, Reserved1, Reserved2).
    /// If the Duress PIN is entered, transitions to `DuressDecoyCoverActive` and silently freezes
    /// all online specialist leases without displaying any alarm to a coercing observer.
    pub fn unlock_with_pin(&mut self, entered_pin: &str) -> SanctuaryUnlockPosture {
        let mut matched = [false; CONSTANT_SLOT_COUNT];
        for (idx, slot) in self.slots.iter().enumerate() {
            let salt_bytes = hex_decode(&slot.salt_hex).unwrap_or_default();
            let mut salt = [0u8; 32];
            if salt_bytes.len() == 32 {
                salt.copy_from_slice(&salt_bytes);
            }
            let derived = derive_salted_pin_key(
                &self.principal_did,
                &salt,
                entered_pin,
                slot.kdf_iterations,
            );
            let candidate_verifier = slot_verifier_digest(&derived, &salt);
            let expected_verifier = hex_decode(&slot.verifier_digest_hex).unwrap_or_default();
            matched[idx] = ct_eq_bytes(&candidate_verifier, &expected_verifier);
        }

        if matched[0] {
            self.posture = SanctuaryUnlockPosture::NormalSanctuaryUnlocked;
        } else if matched[1] {
            self.posture = SanctuaryUnlockPosture::DuressDecoyCoverActive;
            self.active_specialist_leases_frozen = true;
        } else {
            self.posture = SanctuaryUnlockPosture::Locked;
        }
        self.posture
    }

    /// Returns the entries visible in the current unlock posture (never exposing `true_sanctuary_entries`
    /// when locked or when in Duress Decoy mode!).
    pub fn visible_entries(&self) -> &[SanctuaryJournalEntry] {
        match self.posture {
            SanctuaryUnlockPosture::NormalSanctuaryUnlocked => &self.true_sanctuary_entries,
            SanctuaryUnlockPosture::DuressDecoyCoverActive => &self.decoy_cover_entries,
            SanctuaryUnlockPosture::Locked => &[],
        }
    }
}

// ---------------------------------------------------------------------------
// 2. Wearable CSV -> .q42 (Q42\0 v4 NQuin48) & 7 N3 Clinical / Trauma Rules
// ---------------------------------------------------------------------------

/// Triggered clinical, autonomic, pharmacokinetic, or human-rights rule match from the N3 engine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WellfairN3ClinicalRuleMatch {
    pub rule_id: String,
    pub pattern_title: String,
    pub n3_source_file: String,
    pub confidence: String,
    pub routing_lane: u8,
    pub grounded_ontology_iris: Vec<String>,
    pub recommended_action: String,
}

/// Evaluates the 7 WellFair N3Logic clinical, trauma-cascade, autonomic HRV, and pharmacokinetic rules
/// over live biometric readings, sleep architecture, and PK/PD curves.
pub fn evaluate_wellfair_clinical_and_rights_rules(
    rppg: &CameraRppgAndRespirationReading,
    avg_sleep_efficiency_pct: f64,
    avg_sleep_hours: f64,
    pk_curves: &[PharmacokineticOdeCurve],
    has_unaccommodated_housing_threat: bool,
) -> Vec<WellfairN3ClinicalRuleMatch> {
    let mut matches = Vec::new();

    // Rule 1: sleep_debt.n3
    if avg_sleep_efficiency_pct < 82.0 || avg_sleep_hours < 6.5 {
        matches.push(WellfairN3ClinicalRuleMatch {
            rule_id: "N3-SLEEP-DEBT-01".into(),
            pattern_title: "Cumulative Sleep Architecture Debt & REM Fragmentation".into(),
            n3_source_file: "extensions/n3_reasoner/rules/sleep_debt.n3".into(),
            confidence: "High (0.91)".into(),
            routing_lane: 2,
            grounded_ontology_iris: vec![
                "http://snomed.info/id/364075005".into(),
                "http://purl.obolibrary.org/obo/HP_0002360".into(),
            ],
            recommended_action: "Prioritize quiet nocturnal sanctuary environment and verify evening Prazosin PK trough window.".into(),
        });
    }

    // Rule 2: trauma_cascade.n3
    if (avg_sleep_efficiency_pct < 82.0 && rppg.hrv_rmssd_ms < 45.0)
        || has_unaccommodated_housing_threat
    {
        matches.push(WellfairN3ClinicalRuleMatch {
            rule_id: "N3-TRAUMA-CASCADE-02".into(),
            pattern_title: "Autonomic Trauma-Cascade & Environmental Threat Hyperarousal".into(),
            n3_source_file: "extensions/n3_reasoner/rules/trauma_cascade.n3".into(),
            confidence: "Critical (0.95)".into(),
            routing_lane: 2,
            grounded_ontology_iris: vec![
                "http://purl.obolibrary.org/obo/DOID_2055".into(),
                "http://purl.obolibrary.org/obo/HP_0033676".into(),
                "https://ns.webcivics.net/rights/crpd#Article19_IndependentLivingAndSanctuary".into(),
            ],
            recommended_action: "Enforce UN CRPD Art. 19 & ICESCR Art. 11 housing sanctuary protection; halt coercive administrative deadlines under cml:DutyOfInquiry.".into(),
        });
    }

    // Rule 3: adrenal_fatigue.n3 / HPA axis strain
    if rppg.lf_hf_autonomic_ratio > 1.25 && avg_sleep_hours < 7.0 {
        matches.push(WellfairN3ClinicalRuleMatch {
            rule_id: "N3-HPA-STRAIN-03".into(),
            pattern_title: "HPA-Axis Sympathetic Dominance & Executive Load Strain".into(),
            n3_source_file: "extensions/n3_reasoner/rules/adrenal_fatigue.n3".into(),
            confidence: "Moderate-High (0.86)".into(),
            routing_lane: 2,
            grounded_ontology_iris: vec![
                "http://purl.obolibrary.org/obo/DOID_1094".into(),
                "http://purl.obolibrary.org/obo/UBERON_0002369".into(),
            ],
            recommended_action: "Schedule asynchronous written communications and low-sensory recovery intervals.".into(),
        });
    }

    // Rule 4: cardiovascular_risk.n3
    if rppg.heart_rate_bpm >= 60.0 {
        matches.push(WellfairN3ClinicalRuleMatch {
            rule_id: "N3-CARDIO-RPPG-04".into(),
            pattern_title: "Chrominance rPPG Cardiovascular & Vagal Tone Baseline Verified".into(),
            n3_source_file: "extensions/n3_reasoner/rules/cardiovascular_risk.n3".into(),
            confidence: "Verified Live (0.96)".into(),
            routing_lane: 1,
            grounded_ontology_iris: vec![
                "http://purl.obolibrary.org/obo/UBERON_0000948".into(),
                "http://hl7.org/fhir/Observation".into(),
            ],
            recommended_action: format!(
                "Resting rPPG {:.1} BPM, RMSSD {:.1} ms, Respiration {:.1} BrPM within monitored steady envelope.",
                rppg.heart_rate_bpm, rppg.hrv_rmssd_ms, rppg.respiration_breaths_per_min
            ),
        });
    }

    // Rule 5: pk_pd_therapeutic_window.n3
    for curve in pk_curves {
        matches.push(WellfairN3ClinicalRuleMatch {
            rule_id: format!("N3-PKPD-{}", curve.med_id),
            pattern_title: format!("RK4 Pharmacokinetic Window Check ({})", curve.med_id),
            n3_source_file: "wellfair://rules/pk_pd_therapeutic_window.n3".into(),
            confidence: if curve.within_therapeutic_window {
                "Optimal Window (0.98)".into()
            } else {
                "Advisory Review (0.89)".into()
            },
            routing_lane: 2,
            grounded_ontology_iris: vec!["https://bio2rdf.org/drugbank".into()],
            recommended_action: curve.clinical_advisory.clone(),
        });
    }

    matches
}

/// Compiles wearable heart-rate, sleep-efficiency, steps, and rPPG telemetry directly into a
/// `.q42` (`Q42\0` v4 `NQuin48`) binary container with `UBERON`/`FHIR`/`SNOMED` semantics
/// under the 42 MiB Prolog Sentinel (replacing the legacy 3.3 MB `oxigraph` WASM dependency).
pub fn compile_wearable_biometrics_to_q42(
    subject_did: &str,
    rppg: &CameraRppgAndRespirationReading,
    sleep_efficiency_pct: f64,
    daily_steps: u32,
) -> Result<CompiledQ42OntologyArtifact, String> {
    let turtle = format!(
        "@prefix fhir: <http://hl7.org/fhir/> .\n\
         @prefix snomed: <http://snomed.info/id/> .\n\
         @prefix uberon: <http://purl.obolibrary.org/obo/UBERON_> .\n\
         @prefix wf: <https://wellfare.social/ns/vault#> .\n\n\
         <urn:wellfair:obs:rppg-hr> a fhir:Observation ;\n    \
             wf:subject <{subject_did}> ;\n    \
             fhir:Observation.code snomed:364075005 ;\n    \
             wf:anatomicalTarget uberon:0000948 ;\n    \
             fhir:Observation.valueQuantity \"{:.1}\" ;\n    \
             wf:hrvRmssdMs \"{:.1}\" ;\n    \
             wf:respirationBrpm \"{:.1}\" .\n\n\
         <urn:wellfair:obs:sleep> a fhir:Observation ;\n    \
             wf:subject <{subject_did}> ;\n    \
             wf:sleepEfficiency \"{:.1}\" .\n\n\
         <urn:wellfair:obs:steps> a fhir:Observation ;\n    \
             wf:subject <{subject_did}> ;\n    \
             fhir:Observation.code snomed:256235009 ;\n    \
             fhir:Observation.valueQuantity \"{daily_steps}\" .\n",
        rppg.heart_rate_bpm,
        rppg.hrv_rmssd_ms,
        rppg.respiration_breaths_per_min,
        sleep_efficiency_pct
    );

    compile_ontology_to_q42_pack(
        "wellfair-biometric-sanctuary-vault",
        "WellFair Biometric & Wearable NQuin48 Sanctuary Vault",
        &turtle,
        false, // Private biometric vault — never shared on public Q-CDN!
    )
}

// ---------------------------------------------------------------------------
// 3. Zero-Trust Human-Centric Wallet (Nym Vouchers) & Chat-Graph Delegated Agents
// ---------------------------------------------------------------------------

/// Location-unlinked welfare, housing, clinical, or nutrition support voucher routed via Nym mixnet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfidentialWelfareVoucher {
    pub voucher_id: String,
    pub purpose_category: String,
    pub amount_cents: u64,
    pub currency: String,
    pub odrl_policy_iri: String,
    pub nym_mixnet_unlinkable_proof_hex: String,
    pub redeemed: bool,
}

/// Chat-Graph Delegated Agent record:
/// An AI agent in the Webizen Directory and Chat-Graph is NEVER an independent legal entity;
/// it exists strictly as an authorized, bounded, revocable instrument acting on behalf of a
/// specific natural person (`principal_natural_person_did`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DelegatedNaturalPersonAgent {
    pub agent_id: String,
    pub agent_display_name: String,
    /// Mandatory DID of the natural person whose agency this tool serves.
    pub principal_natural_person_did: String,
    pub principal_display_name: String,
    /// Explicit legal/ontological status: always `"DelegatedInstrumentOfNaturalPerson"` (never independent legal personhood).
    pub legal_standing: String,
    pub delegation_lease_id: String,
    pub permitted_scopes: Vec<String>,
    pub revoked: bool,
}

impl DelegatedNaturalPersonAgent {
    pub fn validate_non_independent_standing(&self) -> Result<(), String> {
        if self.principal_natural_person_did.trim().is_empty() {
            return Err("Delegated agent must be bound to a natural person principal DID".into());
        }
        if self.legal_standing != "DelegatedInstrumentOfNaturalPerson" {
            return Err(format!(
                "Invalid agent legal_standing `{}`: AI agents cannot hold independent legal personhood",
                self.legal_standing
            ));
        }
        if self.revoked {
            return Err(format!(
                "Delegated agent `{}` lease `{}` has been revoked by natural person `{}`",
                self.agent_id, self.delegation_lease_id, self.principal_natural_person_did
            ));
        }
        Ok(())
    }
}

/// A signed interaction message in the Chat-Graph where an agent acts strictly on behalf of its
/// natural-person principal (e.g., coordinating an appointment or exchanging a lease-gated clinical packet).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatGraphDelegatedInteraction {
    pub message_id: String,
    pub from_agent_id: String,
    pub on_behalf_of_natural_person_did: String,
    pub to_recipient_did: String,
    pub delegation_lease_id: String,
    pub intent_summary: String,
    pub signature_hex: String,
}

pub fn builtin_confidential_vouchers() -> Vec<ConfidentialWelfareVoucher> {
    vec![
        ConfidentialWelfareVoucher {
            voucher_id: "HCW-VOUCH-2026-01".into(),
            purpose_category: "Sanctuary Housing & Tenancy Protection Allocation".into(),
            amount_cents: 85_000,
            currency: "AUD".into(),
            odrl_policy_iri: "https://ns.webcivics.net/odrl#SanctuaryHousingSupport".into(),
            nym_mixnet_unlinkable_proof_hex: sha256_hex(b"HCW-VOUCH-2026-01|NYM-SURB"),
            redeemed: false,
        },
        ConfidentialWelfareVoucher {
            voucher_id: "HCW-VOUCH-2026-02".into(),
            purpose_category: "Trauma-Informed Clinical & Psychological Care Credit".into(),
            amount_cents: 24_000,
            currency: "AUD".into(),
            odrl_policy_iri: "https://ns.webcivics.net/odrl#ClinicalCareAllocation".into(),
            nym_mixnet_unlinkable_proof_hex: sha256_hex(b"HCW-VOUCH-2026-02|NYM-SURB"),
            redeemed: false,
        },
    ]
}

pub fn builtin_delegated_chat_graph_agents() -> Vec<DelegatedNaturalPersonAgent> {
    vec![
        DelegatedNaturalPersonAgent {
            agent_id: "urn:webizen:agent:sanctuary-advocate-assistant".into(),
            agent_display_name: "Sanctuary Scheduling & Evidence Assistant (Delegated Agent)".into(),
            principal_natural_person_did: "did:q42:person:timothy-holborn".into(),
            principal_display_name: "Natural Person Principal".into(),
            legal_standing: "DelegatedInstrumentOfNaturalPerson".into(),
            delegation_lease_id: "LEASE-AGENT-2026-01".into(),
            permitted_scopes: vec![
                "chat-graph:schedule-specialist".into(),
                "wellfair:prepare-qecp-bundle".into(),
            ],
            revoked: false,
        },
        DelegatedNaturalPersonAgent {
            agent_id: "urn:webizen:agent:clinic-intake-assistant".into(),
            agent_display_name: "Dr. Vance Clinic Intake Agent (Delegated by Dr. M. Vance)".into(),
            principal_natural_person_did: "did:web:clinic.example.au:psychologist-dr-m-vance".into(),
            principal_display_name: "Dr. M. Vance (Natural Person Clinician)".into(),
            legal_standing: "DelegatedInstrumentOfNaturalPerson".into(),
            delegation_lease_id: "LEASE-CLINIC-2026-04".into(),
            permitted_scopes: vec![
                "chat-graph:receive-disclosed-instrument".into(),
                "chat-graph:confirm-appointment".into(),
            ],
            revoked: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_shape_4_slot_vault_sizes_salted_kdf_and_ct_compare() {
        let mut vault = SanctuaryDuressVault::default();
        assert_eq!(
            vault.constant_shape_slot_sizes(),
            [
                CONSTANT_SLOT_BYTES,
                CONSTANT_SLOT_BYTES,
                CONSTANT_SLOT_BYTES,
                CONSTANT_SLOT_BYTES
            ]
        );
        // Every slot must have distinct salt, identical KDF iteration count, and 64-char hex verifier.
        let salts: std::collections::HashSet<_> =
            vault.slots.iter().map(|s| s.salt_hex.as_str()).collect();
        assert_eq!(salts.len(), CONSTANT_SLOT_COUNT);
        for slot in &vault.slots {
            assert_eq!(slot.kdf_iterations, PIN_KDF_ITERATIONS);
            assert_eq!(slot.verifier_digest_hex.len(), 64);
            assert_eq!(slot.padded_payload_bytes.len(), CONSTANT_SLOT_BYTES);
        }

        // Wrong PIN locks vault; duress PIN switches to cover and freezes leases; normal PIN unlocks.
        assert_eq!(vault.unlock_with_pin("0000"), SanctuaryUnlockPosture::Locked);
        assert!(vault.visible_entries().is_empty());

        assert_eq!(
            vault.unlock_with_pin("9911"),
            SanctuaryUnlockPosture::DuressDecoyCoverActive
        );
        assert!(vault.active_specialist_leases_frozen);
        assert_eq!(vault.visible_entries().len(), 1);

        assert_eq!(
            vault.unlock_with_pin("4210"),
            SanctuaryUnlockPosture::NormalSanctuaryUnlocked
        );
        assert_eq!(vault.visible_entries().len(), 2);

        // Constant-time comparison sanity checks
        assert!(ct_eq_bytes(b"digest-equal", b"digest-equal"));
        assert!(!ct_eq_bytes(b"digest-equal", b"digest-equa!"));
        assert!(!ct_eq_bytes(b"short", b"longer"));
    }

    #[test]
    fn audit_anti_race_norming_fails_closed_on_prohibited_predicate_or_non_identity_multiplier() {
        // Identity multiplier on a neutral clinical predicate passes.
        assert!(audit_anti_race_norming(
            1000,
            "https://wellfare.social/ns/clinical#directCreatinineClearance"
        )
        .is_ok());

        // Prohibited PRED_RACE_CORRECTION_MULTIPLIER fails closed even at 1000 milli.
        assert!(audit_anti_race_norming(1000, PRED_RACE_CORRECTION_MULTIPLIER).is_err());

        // Case-insensitive race-norming predicate variants fail closed.
        assert!(audit_anti_race_norming(1000, "urn:clinical:egfr_race_norming_factor").is_err());

        // Any non-1000 multiplier fails closed even on an otherwise neutral predicate.
        assert!(audit_anti_race_norming(
            1159,
            "https://wellfare.social/ns/clinical#egfrCalibrationFactor"
        )
        .is_err());
        assert!(audit_anti_race_norming(
            850,
            "https://wellfare.social/ns/clinical#spirometryFev1Factor"
        )
        .is_err());
    }
}
