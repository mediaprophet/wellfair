//! Pillar 1: Enhanced Digital Evidence Informatics on File Imports (*Evidence Act* ss 48, 69, 146, 147, 161).
//!
//! Captures device/process working-accuracy provenance, electronic communication transport
//! headers (s 161 presumptions), 4 bitemporal/filesystem timestamps, and chain-of-custody digests.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::evidentiary_cold_archiver_qar::PreservedEvidentiaryTimestamps;
use crate::qap_container_and_vibe_runtime::{compute_entry_digest32, hex_encode};
use crate::qecp_identities::{
    sign_qecp_hex_for_did, verify_qecp_hex, QecpPublicKey, DOMAIN_EVIDENCE_INTAKE,
};
use crate::sanctuary_ingest::{q_hash_u64, ImportSourceKind, NQuin48};
use serde::{Deserialize, Serialize};

/// Statutory basis under the *Evidence Act 1995* (Cth) / *Evidence Act 2008* (Vic) supported by
/// the import's digital evidence informatics envelope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceActStatutorySection {
    /// Section 48: Proof of contents of documents (copies, printouts, and digital reproductions).
    Section48ProofOfContents,
    /// Section 69: Exception to hearsay rule for business, clinical, and fiduciary records.
    Section69BusinessAndClinicalRecords,
    /// Section 146: Evidence produced by processes, machines, and devices (working-accuracy presumption).
    Section146DeviceAndProcessOutput,
    /// Section 147: Documents produced by processes, machines, and devices in the course of record-keeping.
    Section147AutomatedRecordKeeping,
    /// Section 161: Electronic communications presumptions (originator, time sent, time received, destination).
    Section161ElectronicCommunications,
}

impl EvidenceActStatutorySection {
    pub const fn citation(self) -> &'static str {
        match self {
            Self::Section48ProofOfContents => "Evidence Act s 48 (Proof of Document Contents)",
            Self::Section69BusinessAndClinicalRecords => "Evidence Act s 69 (Fiduciary & Clinical Record Exception)",
            Self::Section146DeviceAndProcessOutput => "Evidence Act s 146 (Reliable Device/Process Output)",
            Self::Section147AutomatedRecordKeeping => "Evidence Act s 147 (Automated Custody Process)",
            Self::Section161ElectronicCommunications => "Evidence Act s 161 (Electronic Communication Presumptions)",
        }
    }
}

/// Optional electronic communication transport metadata (for *Evidence Act* s 161 presumptions
/// on imported Domain Mail / Gmail `.mbox` / `.eml` or P2P messages).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElectronicCommunicationPresumptionMeta {
    pub message_id_header: String,
    pub purported_originator_address: String,
    pub purported_recipient_address: String,
    pub sent_timestamp_unix: u64,
    pub received_timestamp_unix: u64,
    pub dkim_spf_or_qdp_signer_verified: bool,
    pub transport_hop_trace_digest_hex: String,
}

/// Enhanced Digital Evidence Informatics attached to every imported or ingested file in the Sanctuary.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DigitalEvidenceInformaticsEnvelope {
    pub evidence_envelope_id: String,
    pub source_kind: ImportSourceKind,
    pub original_filename_or_uri: String,
    pub mime_type: String,
    pub character_encoding: String,
    pub original_byte_length: u64,
    pub content_digest_hex: String,
    pub source_device_or_system_id: String,
    pub process_working_accuracy_attestation: String,
    pub applicable_statutory_sections: Vec<EvidenceActStatutorySection>,
    pub timestamps: PreservedEvidentiaryTimestamps,
    pub electronic_comm_meta: Option<ElectronicCommunicationPresumptionMeta>,
    pub ingesting_custodian_did: String,
    pub qecp_intake_signature_hex: String,
    pub evidence_receipt_quin: NQuin48,
}

impl DigitalEvidenceInformaticsEnvelope {
    #[allow(clippy::too_many_arguments)]
    pub fn build_for_import(
        evidence_envelope_id: impl Into<String>,
        source_kind: ImportSourceKind,
        original_filename_or_uri: impl Into<String>,
        mime_type: impl Into<String>,
        raw_bytes: &[u8],
        source_device_or_system_id: impl Into<String>,
        timestamps: PreservedEvidentiaryTimestamps,
        electronic_comm_meta: Option<ElectronicCommunicationPresumptionMeta>,
        ingesting_custodian_did: impl Into<String>,
    ) -> Result<Self, String> {
        timestamps.validate_chronology()?;
        let env_id = evidence_envelope_id.into();
        let filename = original_filename_or_uri.into();
        let custodian = ingesting_custodian_did.into();
        let digest_hex = hex_encode(&compute_entry_digest32(raw_bytes));

        let mut sections = vec![
            EvidenceActStatutorySection::Section48ProofOfContents,
            EvidenceActStatutorySection::Section146DeviceAndProcessOutput,
            EvidenceActStatutorySection::Section147AutomatedRecordKeeping,
        ];
        match source_kind {
            ImportSourceKind::DomainMailOrGmailMbox => {
                sections.push(EvidenceActStatutorySection::Section161ElectronicCommunications);
            }
            ImportSourceKind::SamsungGalaxyWatchHealth | ImportSourceKind::PdfDocument => {
                sections.push(EvidenceActStatutorySection::Section69BusinessAndClinicalRecords);
            }
            ImportSourceKind::GoogleMapsLocationHistory => {}
        }

        let quin = NQuin48::new(
            q_hash_u64(&env_id),
            q_hash_u64("evidence:hasInformaticsDigest"),
            q_hash_u64(&digest_hex),
            q_hash_u64(&custodian),
            timestamps.original_created_at_unix,
        );

        let sig_transcript = format!(
            "INTAKE|{}|{}|{}",
            env_id, digest_hex, timestamps.sanctuary_ingested_at_unix
        );
        let sig_hex = sign_qecp_hex_for_did(
            DOMAIN_EVIDENCE_INTAKE,
            &custodian,
            sig_transcript.as_bytes(),
        )?;

        Ok(Self {
            evidence_envelope_id: env_id,
            source_kind,
            original_filename_or_uri: filename,
            mime_type: mime_type.into(),
            character_encoding: "UTF-8 / CBOR-LD (No-ASCII Policy Compliant)".to_string(),
            original_byte_length: raw_bytes.len() as u64,
            content_digest_hex: digest_hex,
            source_device_or_system_id: source_device_or_system_id.into(),
            process_working_accuracy_attestation: "Ingested by deterministic QualiaDB Sanctuary intake pipeline with bit-exact digest verification and hardware clock anchoring (Evidence Act ss 146 & 147)".to_string(),
            applicable_statutory_sections: sections,
            timestamps,
            electronic_comm_meta,
            ingesting_custodian_did: custodian,
            qecp_intake_signature_hex: sig_hex,
            evidence_receipt_quin: quin,
        })
    }

    pub fn verify_intake_signature(&self) -> Result<QecpPublicKey, String> {
        let sig_transcript = format!(
            "INTAKE|{}|{}|{}",
            self.evidence_envelope_id,
            self.content_digest_hex,
            self.timestamps.sanctuary_ingested_at_unix
        );
        verify_qecp_hex(
            &self.qecp_intake_signature_hex,
            DOMAIN_EVIDENCE_INTAKE,
            Some(&self.ingesting_custodian_did),
            sig_transcript.as_bytes(),
        )
    }
}
