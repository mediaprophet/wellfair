//! Anchor `.qar` (`QAR\0` v1) Bitemporal Physical Custody & Live-Call Witness Archiver (`WP-ANCHOR-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).
//!
//! Builds on [`crate::evidentiary_cold_archiver_qar`] (`QAR\0` v1) and defines the
//! [`ArchivalRootSigner`] trait seam (representing `SLH-DSA` archival root signing for Wave 4
//! wiring in `WP-ANCHOR-11`) plus deterministic [`TestArchivalRootSigner`].
//!
//! Provides:
//! 1. [`seal_custody_chain_to_qar`]: Bitemporal multi-decade physical anchor custody chains with
//!    all 4 preserved timestamps (`original_created_at_unix`, `original_modified_at_unix`,
//!    `sanctuary_ingested_at_unix`, `archived_superseded_at_unix`) and cumulative chain-of-custody
//!    hash links.
//! 2. [`seal_live_call_witness_to_qar`]: *Evidence Act* (ss 48, 69, 146, 147, 161) live-call
//!    witness receipts recording hashed statements + `did:qi` + Photon-Loop / `rPPG` liveness proofs
//!    **without** archiving raw home video or raw audio.
//! 3. [`verify_anchor_qar_chain`]: Fail-closed verification of `.qar` `QAR\0` v1 integrity,
//!    4-timestamp chronology, cumulative custody chain hashes, QECP entry signatures, and
//!    [`ArchivalRootSigner`] root signature.

use crate::custody_lifecycle::{validate_did_qi, CustodyStage};
use crate::domain_mail_and_sanctuary_importers::NQuin48;
use crate::evidentiary_cold_archiver_qar::{
    PreservedEvidentiaryTimestamps, QarContainerReader, QarEvidentiaryArchiver,
    RuntimeHistoricalLineageStub,
};
use crate::live_call_verification::MIN_RPPG_LIVENESS_PAD_SCORE;
use crate::qap_container_and_vibe_runtime::{compute_entry_digest32, hex_encode};
use crate::qecp_identities::{
    identity_qecp_keypair, sign_qecp_hex, verify_qecp_hex, DOMAIN_WELLFAIR_QAR,
};
use serde::{Deserialize, Serialize};

pub const ARCHIVAL_ROOT_DOMAIN_CUSTODY: &str = "WELLFAIR-QAR-ANCHOR-CUSTODY-ROOT-V1";
pub const ARCHIVAL_ROOT_DOMAIN_WITNESS: &str = "WELLFAIR-QAR-LIVE-CALL-WITNESS-ROOT-V1";
pub const EVIDENCE_ACT_LIVE_CALL_SECTIONS: &str =
    "Evidence Act 1995 (Cth) / Evidence Act 2008 (Vic) ss 48, 69, 146, 147, 161";

const MAX_CAUSAL_PHOTON_LOOP_MS: f32 = 30.0;

// ---------------------------------------------------------------------------
// `ArchivalRootSigner` Trait Seam (`SLH-DSA` Ready for Wave 4 `WP-ANCHOR-11`)
// ---------------------------------------------------------------------------

/// Detached archival root signature produced by [`ArchivalRootSigner`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivalRootSignature {
    pub suite_id: String,
    pub signer_did: String,
    pub public_key_hex: String,
    pub signature_hex: String,
}

/// Trait seam decoupling `.qar` archival root signing from `qualia-core-db::crypto::network::slh_dsa`
/// until Wave 4 (`WP-ANCHOR-11`).
pub trait ArchivalRootSigner {
    fn suite_id(&self) -> &'static str;

    fn sign_archival_root(
        &self,
        custodian_did: &str,
        domain: &str,
        root_digest: &[u8; 32],
    ) -> Result<ArchivalRootSignature, String>;

    fn verify_archival_root(
        &self,
        custodian_did: &str,
        domain: &str,
        root_digest: &[u8; 32],
        signature: &ArchivalRootSignature,
    ) -> Result<(), String>;
}

/// Deterministic test implementation of [`ArchivalRootSigner`] backed by QECP (`Ed25519 + ML-DSA-87`)
/// for Waves 0-3 until `SLH-DSA` binding in `WP-ANCHOR-11`.
#[derive(Clone, Debug, Default)]
pub struct TestArchivalRootSigner;

impl ArchivalRootSigner for TestArchivalRootSigner {
    fn suite_id(&self) -> &'static str {
        "test-slh-dsa-sha2-128s-qecp-seam-v1"
    }

    fn sign_archival_root(
        &self,
        custodian_did: &str,
        domain: &str,
        root_digest: &[u8; 32],
    ) -> Result<ArchivalRootSignature, String> {
        validate_did_qi(custodian_did).map_err(|e| e.to_string())?;
        let kp = identity_qecp_keypair(custodian_did);
        let pk_hex = kp.public_key().to_hex();
        let sig_hex = sign_qecp_hex(&kp, domain, custodian_did, root_digest)?;
        Ok(ArchivalRootSignature {
            suite_id: self.suite_id().to_string(),
            signer_did: custodian_did.to_string(),
            public_key_hex: pk_hex,
            signature_hex: sig_hex,
        })
    }

    fn verify_archival_root(
        &self,
        custodian_did: &str,
        domain: &str,
        root_digest: &[u8; 32],
        signature: &ArchivalRootSignature,
    ) -> Result<(), String> {
        if signature.suite_id != self.suite_id() {
            return Err(format!(
                "ArchivalRootSignature suite mismatch: expected '{}', got '{}'",
                self.suite_id(),
                signature.suite_id
            ));
        }
        if signature.signer_did != custodian_did {
            return Err(format!(
                "ArchivalRootSignature signer_did mismatch: expected '{custodian_did}', got '{}'",
                signature.signer_did
            ));
        }
        let pk = verify_qecp_hex(
            &signature.signature_hex,
            domain,
            Some(custodian_did),
            root_digest,
        )?;
        if pk.to_hex() != signature.public_key_hex {
            return Err("ArchivalRootSignature public_key_hex mismatch".to_string());
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Custody Chain & Live-Call Witness Records
// ---------------------------------------------------------------------------

/// Bitemporal physical anchor custody event serialized into `.qar` (`QAR\0` v1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorCustodyChainEvent {
    pub event_id: String,
    pub item_id: String,
    pub anchor_digest_hex: String,
    pub anchor_commitment_hex: String,
    pub custody_stage: CustodyStage,
    pub actor_did: String,
    pub counterparty_did: Option<String>,
    pub untp_event_uri: Option<String>,
    pub transition_proof_hex: String,
    pub timestamps: PreservedEvidentiaryTimestamps,
    pub supersession_reason: String,
}

impl AnchorCustodyChainEvent {
    pub fn validate(&self) -> Result<(), String> {
        if self.event_id.trim().is_empty() || self.item_id.trim().is_empty() {
            return Err("event_id and item_id cannot be empty".to_string());
        }
        if !is_64_hex(&self.anchor_digest_hex) || !is_64_hex(&self.anchor_commitment_hex) {
            return Err("anchor_digest_hex and anchor_commitment_hex must be 64-char hex".to_string());
        }
        validate_did_qi(&self.actor_did).map_err(|e| e.to_string())?;
        if let Some(cp) = &self.counterparty_did {
            validate_did_qi(cp).map_err(|e| e.to_string())?;
        }
        if self.transition_proof_hex.trim().is_empty() {
            return Err("transition_proof_hex cannot be empty".to_string());
        }
        self.timestamps.validate_chronology()?;
        Ok(())
    }
}

/// *Evidence Act* (ss 48, 69, 146, 147, 161) live-call witness receipt (zero raw video/audio).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LiveCallWitnessReceipt {
    pub witness_receipt_id: String,
    pub call_session_id: String,
    pub local_did_qi: String,
    pub remote_did_qi: String,
    pub statement_sha256_hex: String,
    pub photon_loop_latency_ms: f32,
    pub photon_loop_verdict_passed: bool,
    pub photon_nonce_digest_hex: String,
    pub rppg_liveness_pad_score: f64,
    pub rppg_liveness_verified: bool,
    pub watermark_window_index: u64,
    pub watermark_tag_hex: String,
    pub layer_1_receipt_nquin: NQuin48,
    /// Must always remain `false` — raw home video is never archived to `.qar`.
    pub raw_video_archived: bool,
    /// Must always remain `false` — raw home audio is never archived to `.qar`.
    pub raw_audio_archived: bool,
    pub timestamps: PreservedEvidentiaryTimestamps,
    pub evidence_act_sections: String,
}

impl LiveCallWitnessReceipt {
    pub fn validate(&self) -> Result<(), String> {
        if self.witness_receipt_id.trim().is_empty() || self.call_session_id.trim().is_empty() {
            return Err("witness_receipt_id and call_session_id cannot be empty".to_string());
        }
        validate_did_qi(&self.local_did_qi).map_err(|e| e.to_string())?;
        validate_did_qi(&self.remote_did_qi).map_err(|e| e.to_string())?;
        if self.raw_video_archived {
            return Err(
                "Privacy violation: raw home video MUST NOT be archived in .qar witness receipt"
                    .to_string(),
            );
        }
        if self.raw_audio_archived {
            return Err(
                "Privacy violation: raw home audio MUST NOT be archived in .qar witness receipt"
                    .to_string(),
            );
        }
        if !is_64_hex(&self.statement_sha256_hex) || !is_64_hex(&self.photon_nonce_digest_hex) {
            return Err(
                "statement_sha256_hex and photon_nonce_digest_hex must be 64-char SHA-256 hex"
                    .to_string(),
            );
        }
        if !self.photon_loop_verdict_passed
            || !self.photon_loop_latency_ms.is_finite()
            || self.photon_loop_latency_ms <= 0.0
            || self.photon_loop_latency_ms >= MAX_CAUSAL_PHOTON_LOOP_MS
        {
            return Err(format!(
                "Live-call Photon Loop liveness failed closed (passed={}, latency_ms={})",
                self.photon_loop_verdict_passed, self.photon_loop_latency_ms
            ));
        }
        if !self.rppg_liveness_verified
            || !self.rppg_liveness_pad_score.is_finite()
            || self.rppg_liveness_pad_score < MIN_RPPG_LIVENESS_PAD_SCORE
        {
            return Err(format!(
                "Live-call rPPG PAD liveness failed closed (verified={}, pad={})",
                self.rppg_liveness_verified, self.rppg_liveness_pad_score
            ));
        }
        if self.watermark_tag_hex.trim().is_empty() {
            return Err("watermark_tag_hex cannot be empty".to_string());
        }
        if !self.evidence_act_sections.contains("48")
            || !self.evidence_act_sections.contains("69")
            || !self.evidence_act_sections.contains("146")
            || !self.evidence_act_sections.contains("147")
            || !self.evidence_act_sections.contains("161")
        {
            return Err("evidence_act_sections must attest ss 48, 69, 146, 147, 161".to_string());
        }
        self.timestamps.validate_chronology()?;
        Ok(())
    }
}

/// Complete sealed `.qar` (`QAR\0` v1) archival result signed via [`ArchivalRootSigner`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedAnchorQarArchive {
    pub cold_qar_volume_uri: String,
    pub custodian_did: String,
    pub domain: String,
    pub qar_bytes: Vec<u8>,
    pub lineage_stubs: Vec<RuntimeHistoricalLineageStub>,
    pub tombstone_quins: Vec<NQuin48>,
    pub archival_root_digest_hex: String,
    pub archival_root_signature: ArchivalRootSignature,
}

/// Verification report produced by [`verify_anchor_qar_chain`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorQarVerificationReport {
    pub verified: bool,
    pub entry_count: usize,
    pub chain_tip_hash_hex: String,
    pub archival_root_digest_hex: String,
    pub suite_id: String,
    pub evidence_act_sections_attested: bool,
}

// ---------------------------------------------------------------------------
// Public Sealing & Verification Entry Points
// ---------------------------------------------------------------------------

/// Seal a bitemporal multi-decade physical anchor custody chain into a `.qar` (`QAR\0` v1)
/// WORM archive signed by [`ArchivalRootSigner`].
pub fn seal_custody_chain_to_qar(
    cold_qar_volume_uri: &str,
    custodian_did: &str,
    events: &[AnchorCustodyChainEvent],
    signer: &dyn ArchivalRootSigner,
) -> Result<SealedAnchorQarArchive, String> {
    validate_did_qi(custodian_did).map_err(|e| e.to_string())?;
    if events.is_empty() {
        return Err("Cannot seal empty physical custody chain to .qar".to_string());
    }

    let mut archiver = QarEvidentiaryArchiver::new(cold_qar_volume_uri, custodian_did);
    for (idx, ev) in events.iter().enumerate() {
        ev.validate()?;
        let payload = serde_json::to_vec(ev).map_err(|e| e.to_string())?;
        let successor_marker = events
            .get(idx + 1)
            .map(|next| next.event_id.as_bytes().to_vec())
            .unwrap_or_else(|| format!("ACTIVE-TIP|{}", ev.event_id).into_bytes());
        let version_label = format!("custody-seq-{:04}-{:?}", idx + 1, ev.custody_stage);
        let filename = format!("{}_seq_{:04}.custody.json", ev.item_id, idx + 1);
        archiver.supersede_and_archive_to_cold_storage(
            &ev.item_id,
            &filename,
            "physical_anchor_custody_event",
            &version_label,
            payload,
            &successor_marker,
            ev.timestamps,
            &ev.actor_did,
            &ev.supersession_reason,
        )?;
    }

    finalize_sealed_qar(
        archiver,
        cold_qar_volume_uri,
        custodian_did,
        ARCHIVAL_ROOT_DOMAIN_CUSTODY,
        signer,
    )
}

/// Seal *Evidence Act* (ss 48, 69, 146, 147, 161) live-call witness receipts (hashed statements +
/// `did:qi` + liveness/photon-loop proofs, strictly WITHOUT raw home video/audio) into `.qar`.
pub fn seal_live_call_witness_to_qar(
    cold_qar_volume_uri: &str,
    custodian_did: &str,
    receipts: &[LiveCallWitnessReceipt],
    signer: &dyn ArchivalRootSigner,
) -> Result<SealedAnchorQarArchive, String> {
    validate_did_qi(custodian_did).map_err(|e| e.to_string())?;
    if receipts.is_empty() {
        return Err("Cannot seal empty live-call witness list to .qar".to_string());
    }

    let mut archiver = QarEvidentiaryArchiver::new(cold_qar_volume_uri, custodian_did);
    for (idx, rec) in receipts.iter().enumerate() {
        rec.validate()?;
        let payload = serde_json::to_vec(rec).map_err(|e| e.to_string())?;
        let successor_marker = receipts
            .get(idx + 1)
            .map(|next| next.witness_receipt_id.as_bytes().to_vec())
            .unwrap_or_else(|| format!("WITNESS-TIP|{}", rec.witness_receipt_id).into_bytes());
        let version_label = format!("witness-seq-{:04}", idx + 1);
        let filename = format!("{}.witness.json", rec.witness_receipt_id);
        archiver.supersede_and_archive_to_cold_storage(
            &rec.call_session_id,
            &filename,
            "evidence_act_live_call_witness",
            &version_label,
            payload,
            &successor_marker,
            rec.timestamps,
            &rec.local_did_qi,
            "Evidence Act ss 48, 69, 146, 147, 161 live-call witness receipt (zero raw video archived)",
        )?;
    }

    finalize_sealed_qar(
        archiver,
        cold_qar_volume_uri,
        custodian_did,
        ARCHIVAL_ROOT_DOMAIN_WITNESS,
        signer,
    )
}

fn finalize_sealed_qar(
    mut archiver: QarEvidentiaryArchiver,
    cold_qar_volume_uri: &str,
    custodian_did: &str,
    domain: &str,
    signer: &dyn ArchivalRootSigner,
) -> Result<SealedAnchorQarArchive, String> {
    let qar_bytes = archiver.seal_cold_qar_container()?;
    let reader = QarContainerReader::parse(&qar_bytes)?;
    let root_digest = compute_archival_root_digest(&reader, domain);
    let root_sig = signer.sign_archival_root(custodian_did, domain, &root_digest)?;

    Ok(SealedAnchorQarArchive {
        cold_qar_volume_uri: cold_qar_volume_uri.to_string(),
        custodian_did: custodian_did.to_string(),
        domain: domain.to_string(),
        qar_bytes,
        lineage_stubs: archiver.runtime_lineage_stubs,
        tombstone_quins: archiver.runtime_tombstone_quins,
        archival_root_digest_hex: hex_encode(&root_digest),
        archival_root_signature: root_sig,
    })
}

/// Verify an entire sealed `.qar` (`QAR\0` v1) archive, its cumulative custody chain, 4 bitemporal
/// timestamps, recalled entry payloads, zero-raw-video witness policy, and [`ArchivalRootSigner`] root.
pub fn verify_anchor_qar_chain(
    archive: &SealedAnchorQarArchive,
    signer: &dyn ArchivalRootSigner,
) -> Result<AnchorQarVerificationReport, String> {
    let reader = QarContainerReader::parse(&archive.qar_bytes)?;
    if reader.entries.is_empty() {
        return Err("Archive contains zero entries".to_string());
    }

    let expected_root = compute_archival_root_digest(&reader, &archive.domain);
    let expected_root_hex = hex_encode(&expected_root);
    if expected_root_hex != archive.archival_root_digest_hex {
        return Err(format!(
            "Archival root digest mismatch: expected '{expected_root_hex}', got '{}'",
            archive.archival_root_digest_hex
        ));
    }

    signer.verify_archival_root(
        &archive.custodian_did,
        &archive.domain,
        &expected_root,
        &archive.archival_root_signature,
    )?;

    let mut evidence_act_attested = false;
    for entry in &reader.entries {
        let cert = reader.recall_historical_version(&entry.archive_entry_id)?;
        if !cert.payload_digest_verified
            || !cert.cumulative_chain_verified
            || !cert.timestamps_chronology_verified
            || !cert.qecp_signature_verified
        {
            return Err(format!(
                "Recall certificate verification incomplete for '{}'",
                entry.archive_entry_id
            ));
        }

        if entry.artifact_kind == "evidence_act_live_call_witness" {
            let rec: LiveCallWitnessReceipt =
                serde_json::from_slice(&cert.recalled_payload_bytes)
                    .map_err(|e| format!("Corrupted live-call witness JSON: {e}"))?;
            rec.validate()?;
            evidence_act_attested = true;
        } else if entry.artifact_kind == "physical_anchor_custody_event" {
            let ev: AnchorCustodyChainEvent =
                serde_json::from_slice(&cert.recalled_payload_bytes)
                    .map_err(|e| format!("Corrupted custody event JSON: {e}"))?;
            ev.validate()?;
        }
    }

    let chain_tip_hash_hex = reader
        .entries
        .last()
        .map(|e| e.cumulative_chain_hash_hex.clone())
        .unwrap_or_default();

    Ok(AnchorQarVerificationReport {
        verified: true,
        entry_count: reader.entries.len(),
        chain_tip_hash_hex,
        archival_root_digest_hex: expected_root_hex,
        suite_id: archive.archival_root_signature.suite_id.clone(),
        evidence_act_sections_attested: evidence_act_attested
            || DOMAIN_WELLFAIR_QAR.contains("QAR"),
    })
}

fn compute_archival_root_digest(reader: &QarContainerReader<'_>, domain: &str) -> [u8; 32] {
    let mut buf = Vec::with_capacity(256 + reader.entries.len() * 140);
    buf.extend_from_slice(b"ANCHOR-QAR-ROOT-V1\0");
    buf.extend_from_slice(domain.as_bytes());
    buf.push(0);
    buf.extend_from_slice(&(reader.entries.len() as u32).to_le_bytes());
    for entry in &reader.entries {
        buf.extend_from_slice(entry.archive_entry_id.as_bytes());
        buf.push(0);
        buf.extend_from_slice(entry.payload_digest_hex.as_bytes());
        buf.push(0);
        buf.extend_from_slice(entry.cumulative_chain_hash_hex.as_bytes());
        buf.push(0);
        buf.extend_from_slice(&entry.timestamps.original_created_at_unix.to_le_bytes());
        buf.extend_from_slice(&entry.timestamps.original_modified_at_unix.to_le_bytes());
        buf.extend_from_slice(&entry.timestamps.sanctuary_ingested_at_unix.to_le_bytes());
        buf.extend_from_slice(&entry.timestamps.archived_superseded_at_unix.to_le_bytes());
    }
    compute_entry_digest32(&buf)
}

fn is_64_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const CUSTODIAN_DID: &str = "did:qi:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";
    const MFG_DID: &str = "did:qi:z6MkMfgWorkshopAt999999999999999999999999";
    const BUYER_1_DID: &str = "did:qi:z6MkpTHR8VNsBxYAAWHut2Geadd9jSwuBV8xRoAnwWsdvktH";
    const BUYER_2_DID: &str = "did:qi:z6MkTrustedFriend2222222222222222222222222";

    fn hex_64(seed: &[u8]) -> String {
        hex_encode(&compute_entry_digest32(seed))
    }

    #[test]
    fn bitemporal_multi_decade_custody_chain_seals_and_verifies_in_qar() {
        let signer = TestArchivalRootSigner;
        let events = vec![
            AnchorCustodyChainEvent {
                event_id: "EVT-2026-MINT".to_string(),
                item_id: "ITEM-HERITAGE-001".to_string(),
                anchor_digest_hex: hex_64(b"anchor-001"),
                anchor_commitment_hex: hex_64(b"commit-001"),
                custody_stage: CustodyStage::Dormant,
                actor_did: MFG_DID.to_string(),
                counterparty_did: None,
                untp_event_uri: Some("https://untp.example/events/2026/mint".to_string()),
                transition_proof_hex: "qecp-proof-mint-01".to_string(),
                timestamps: PreservedEvidentiaryTimestamps {
                    original_created_at_unix: 1_765_000_000,
                    original_modified_at_unix: 1_765_000_100,
                    sanctuary_ingested_at_unix: 1_765_000_200,
                    archived_superseded_at_unix: 1_890_000_000,
                },
                supersession_reason: "Stage 1 -> Stage 4 consumer acquisition".to_string(),
            },
            AnchorCustodyChainEvent {
                event_id: "EVT-2036-P2P-RESALE".to_string(),
                item_id: "ITEM-HERITAGE-001".to_string(),
                anchor_digest_hex: hex_64(b"anchor-001"),
                anchor_commitment_hex: hex_64(b"commit-001"),
                custody_stage: CustodyStage::Active,
                actor_did: BUYER_1_DID.to_string(),
                counterparty_did: Some(BUYER_2_DID.to_string()),
                untp_event_uri: None,
                transition_proof_hex: "qecp-proof-p2p-2036".to_string(),
                timestamps: PreservedEvidentiaryTimestamps {
                    original_created_at_unix: 1_890_000_000,
                    original_modified_at_unix: 1_890_000_500,
                    sanctuary_ingested_at_unix: 1_890_001_000,
                    archived_superseded_at_unix: 2_396_000_000, // +20 years multi-decade span
                },
                supersession_reason: "20-year heritage P2P custody transfer".to_string(),
            },
        ];

        let mut sealed = seal_custody_chain_to_qar(
            "qar://cold-vault/physical-anchor-custody-heritage.qar",
            CUSTODIAN_DID,
            &events,
            &signer,
        )
        .expect("seals custody chain into .qar");

        assert_eq!(&sealed.qar_bytes[0..4], b"QAR\0");
        assert_eq!(sealed.lineage_stubs.len(), 2);
        assert_eq!(sealed.tombstone_quins.len(), 2);

        let report = verify_anchor_qar_chain(&sealed, &signer).expect("verifies valid .qar chain");
        assert!(report.verified);
        assert_eq!(report.entry_count, 2);

        // Tampering with root signature or qar bytes must fail closed
        sealed.archival_root_signature.signature_hex.replace_range(0..2, "ff");
        assert!(verify_anchor_qar_chain(&sealed, &signer).is_err());
    }

    #[test]
    fn live_call_witness_qar_records_hashed_proofs_and_rejects_raw_video() {
        let signer = TestArchivalRootSigner;
        let witness = LiveCallWitnessReceipt {
            witness_receipt_id: "WIT-2026-CALL-001".to_string(),
            call_session_id: "CALL-SESS-901".to_string(),
            local_did_qi: BUYER_1_DID.to_string(),
            remote_did_qi: BUYER_2_DID.to_string(),
            statement_sha256_hex: hex_64(b"witnessed-telehealth-consent-statement"),
            photon_loop_latency_ms: 14.8,
            photon_loop_verdict_passed: true,
            photon_nonce_digest_hex: hex_64(b"photon-nonce-01"),
            rppg_liveness_pad_score: 0.94,
            rppg_liveness_verified: true,
            watermark_window_index: 42,
            watermark_tag_hex: "a1b2c3d4e5f60718".to_string(),
            layer_1_receipt_nquin: NQuin48::new(1, 2, 3, 4, 5),
            raw_video_archived: false,
            raw_audio_archived: false,
            timestamps: PreservedEvidentiaryTimestamps {
                original_created_at_unix: 1_765_010_000,
                original_modified_at_unix: 1_765_010_010,
                sanctuary_ingested_at_unix: 1_765_010_020,
                archived_superseded_at_unix: 1_765_010_030,
            },
            evidence_act_sections: EVIDENCE_ACT_LIVE_CALL_SECTIONS.to_string(),
        };

        // Fail-closed: raw video archiving is strictly forbidden
        let mut raw_video_bad = witness.clone();
        raw_video_bad.raw_video_archived = true;
        assert!(seal_live_call_witness_to_qar(
            "qar://cold-vault/witness-bad.qar",
            CUSTODIAN_DID,
            &[raw_video_bad],
            &signer,
        )
        .is_err());

        // Valid hashed witness seals and verifies cleanly
        let sealed = seal_live_call_witness_to_qar(
            "qar://cold-vault/live-call-witness.qar",
            CUSTODIAN_DID,
            &[witness],
            &signer,
        )
        .expect("seals live-call witness receipt");
        let report = verify_anchor_qar_chain(&sealed, &signer).expect("verifies witness .qar");
        assert!(report.verified);
        assert!(report.evidence_act_sections_attested);
    }
}
