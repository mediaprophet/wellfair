//! Epoch-Locked Offline Child Emergency NFC Capsule (`1800..=2400` B inside `4096..=8192` B
//! ISO 15693 / NTAG), `HpkeCapsuleSealer` Seam, and `ResponderTeeEnclave` 72-Hour Audit Lock (`WP-ANCHOR-09`).
//!
//! Governance & Jurisprudence (`physical-anchor-custody.n3`, `physical-anchor-custody.shacl.n3`):
//! - [`ChildEmergencyCapsule`] stores minimal emergency safeguarding fields (`first_name`,
//!   `guardian_phone`, `critical_medical_alerts`, `guardian_quorum_dids`, `epoch_id`,
//!   `expires_at_unix`) under `1-of-2` or `2-of-2` parental `did:qi` quorum.
//! - Sealed payload fits inside `1800..=2400` bytes (`2368` bytes canonical padded frame)
//!   inside a `4096..=8192` byte washproof ISO 15693 garment button or NTAG inner-lining
//!   micro-matrix, remaining 100% inert and opaque to strangers (`inert_to_strangers = true`).
//! - [`ResponderTeeEnclave`] (`Anvil NP64`) refuses offline decryption fail-closed unless the TEE
//!   co-signs and enqueues a tamper-evident [`DelayedStoreAndForwardAuditToken`] (incrementing
//!   `monotonic_counter`), and enforces the **72-hour (`259_200` s) hardware audit lock** on
//!   [`ResponderTeeEnclave::unseal_epoch_subkey`] until pending tokens are flushed to the
//!   guardian's Databox inbox.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use std::collections::BTreeSet;

use qap_format_core::{compute_entry_digest32, hex_encode, q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use crate::sanctuary_bioseal::{ct_eq_32, zeroize_bytes};

use super::six_stage_fsm::{
    push_len_bytes, push_len_str, validate_did_qi, AnchorPqcProvider, Seed32ZeroizeGuard,
};

/// Minimum sealed HPKE payload length (`1800` bytes; `X-Wing`/`ML-KEM-1024 + ChaCha20-Poly1305`).
pub const NFC_CAPSULE_MIN_BYTES: usize = 1800;
/// Maximum sealed HPKE payload length (`2400` bytes).
pub const NFC_CAPSULE_MAX_BYTES: usize = 2400;
/// Canonical constant-length padded sealed payload (`2368` bytes; inside `1800..=2400`).
pub const NFC_CAPSULE_CANONICAL_BYTES: usize = 2368;
/// Minimum supported washproof ISO 15693 / NTAG tag capacity (`4096` bytes).
pub const NFC_TAG_MIN_CAPACITY_BYTES: usize = 4096;
/// Maximum supported washproof ISO 15693 / NTAG tag capacity (`8192` bytes).
pub const NFC_TAG_MAX_CAPACITY_BYTES: usize = 8192;
/// 72-hour hardware audit lock deadline (`259_200` seconds) post network reconnection.
pub const TEE_AUDIT_LOCK_MAX_AGE_SECS: u64 = 259_200;

const XWING_HEADER_MAGIC: [u8; 8] = *b"XWHPKEV1";
const XWING_KEM_CIPHERTEXT_LEN: usize = 1600;
const XWING_NONCE_LEN: usize = 24;
const XWING_MAC_LEN: usize = 32;
const XWING_HEADER_LEN: usize = 8 + 32; // magic + epoch_subkey_id digest
const XWING_ENCRYPTED_REGION_LEN: usize = NFC_CAPSULE_CANONICAL_BYTES
    - XWING_HEADER_LEN
    - XWING_KEM_CIPHERTEXT_LEN
    - XWING_NONCE_LEN
    - XWING_MAC_LEN; // 672 bytes (2B len + up to 670B plaintext)

pub const QECP_DOMAIN_GUARDIAN_QUORUM: &str = "NFC-CHILD-GUARDIAN-QUORUM-V1";
pub const QECP_DOMAIN_TEE_AUDIT_TOKEN: &str = "ANVIL-NP64-TEE-AUDIT-TOKEN-V1";
pub const QECP_DOMAIN_DATABOX_FLUSH_ACK: &str = "DATABOX-AUDIT-FLUSH-ACK-V1";

const DOMAIN_TEST_HPKE_PK: &[u8] = b"TEST-XWING-HPKE-PK-V1\0";
const DOMAIN_TEST_HPKE_EPH: &[u8] = b"TEST-XWING-HPKE-EPH-V1\0";
const DOMAIN_TEST_HPKE_SS: &[u8] = b"TEST-XWING-HPKE-SS-V1\0";
const DOMAIN_TEST_HPKE_ENC: &[u8] = b"TEST-XWING-HPKE-ENC-V1\0";
const DOMAIN_TEST_HPKE_MAC: &[u8] = b"TEST-XWING-HPKE-MAC-V1\0";
const DOMAIN_TEST_HPKE_STREAM: &[u8] = b"TEST-XWING-HPKE-STREAM-V1\0";
const DOMAIN_TEST_HPKE_PAD: &[u8] = b"TEST-XWING-HPKE-PAD-V1\0";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TeeLockError {
    InvalidQuorum(String),
    InvalidCapsuleField(String),
    EpochExpired {
        expires_at_unix: u64,
        now_unix: u64,
    },
    EpochMismatch {
        expected: String,
        actual: String,
    },
    ClockRollbackDetected {
        last_reconnection_unix: u64,
        now_unix: u64,
    },
    UnflushedAuditTokenOverdue72h {
        oldest_age_secs: u64,
        deadline_secs: u64,
        pending_count: usize,
    },
    AuditTokenNotEnqueued,
    AuditFlushRejected(String),
    HpkeSealError(String),
    HpkeUnsealFailed(String),
    InvalidNfcTagCapacity(usize),
    NfcTagCapacityExceeded {
        payload_bytes: usize,
        tag_capacity_bytes: usize,
    },
    PqcError(String),
}

impl fmt::Display for TeeLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuorum(msg) => write!(f, "parental quorum failed: {msg}"),
            Self::InvalidCapsuleField(msg) => write!(f, "invalid child emergency capsule: {msg}"),
            Self::EpochExpired {
                expires_at_unix,
                now_unix,
            } => write!(
                f,
                "epoch subkey expired (expires_at={expires_at_unix}, now={now_unix})"
            ),
            Self::EpochMismatch { expected, actual } => write!(
                f,
                "epoch_subkey_id mismatch: expected '{expected}', got '{actual}'"
            ),
            Self::ClockRollbackDetected {
                last_reconnection_unix,
                now_unix,
            } => write!(
                f,
                "TEE clock rollback rejected (now={now_unix} < last_reconnection={last_reconnection_unix})"
            ),
            Self::UnflushedAuditTokenOverdue72h {
                oldest_age_secs,
                deadline_secs,
                pending_count,
            } => write!(
                f,
                "Anvil NP64 72-hour hardware audit lock active: {pending_count} pending token(s) overdue ({oldest_age_secs}s > {deadline_secs}s)"
            ),
            Self::AuditTokenNotEnqueued => write!(
                f,
                "offline decryption refused fail-closed: TEE audit token must be co-signed and enqueued"
            ),
            Self::AuditFlushRejected(msg) => write!(f, "Databox audit flush rejected: {msg}"),
            Self::HpkeSealError(msg) => write!(f, "HPKE capsule seal error: {msg}"),
            Self::HpkeUnsealFailed(msg) => write!(f, "HPKE capsule unseal failed: {msg}"),
            Self::InvalidNfcTagCapacity(cap) => write!(
                f,
                "NFC tag capacity {cap} bytes outside 4096..=8192 byte ISO 15693 / NTAG range"
            ),
            Self::NfcTagCapacityExceeded {
                payload_bytes,
                tag_capacity_bytes,
            } => write!(
                f,
                "sealed capsule ({payload_bytes} B) exceeds NFC tag capacity ({tag_capacity_bytes} B)"
            ),
            Self::PqcError(msg) => write!(f, "QECP verification error: {msg}"),
        }
    }
}

impl std::error::Error for TeeLockError {}

// ---------------------------------------------------------------------------
// Parental Quorum & Child Emergency Capsule
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParentalQuorumPolicy {
    OneOfTwo,
    TwoOfTwo,
}

impl ParentalQuorumPolicy {
    pub const fn required_approvals(self) -> usize {
        match self {
            Self::OneOfTwo => 1,
            Self::TwoOfTwo => 2,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::OneOfTwo => "1-of-2",
            Self::TwoOfTwo => "2-of-2",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuardianQuorumApproval {
    pub guardian_did: String,
    pub signature: Vec<u8>,
}

/// Minimal child safeguarding emergency payload carried on washproof ISO 15693 / NTAG NFC tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildEmergencyCapsule {
    pub capsule_id: String,
    pub first_name: String,
    pub guardian_phone: String,
    pub critical_medical_alerts: Vec<String>,
    pub guardian_quorum_dids: Vec<String>,
    pub quorum_policy: ParentalQuorumPolicy,
    pub epoch_id: String,
    pub epoch_subkey_id: String,
    pub issued_at_unix: u64,
    pub expires_at_unix: u64,
    pub inert_to_strangers: bool,
}

impl ChildEmergencyCapsule {
    pub fn validate(&self) -> Result<(), TeeLockError> {
        if self.capsule_id.trim().is_empty()
            || self.first_name.trim().is_empty()
            || self.guardian_phone.trim().is_empty()
            || self.epoch_id.trim().is_empty()
            || self.epoch_subkey_id.trim().is_empty()
        {
            return Err(TeeLockError::InvalidCapsuleField(
                "capsule_id, first_name, guardian_phone, epoch_id, and epoch_subkey_id must be non-empty"
                    .to_string(),
            ));
        }
        if !self.inert_to_strangers {
            return Err(TeeLockError::InvalidCapsuleField(
                "SHACL ChildSafeguardingCapsuleShape requires inert_to_strangers = true".to_string(),
            ));
        }
        if self.expires_at_unix <= self.issued_at_unix {
            return Err(TeeLockError::InvalidCapsuleField(
                "expires_at_unix must exceed issued_at_unix".to_string(),
            ));
        }
        if self.guardian_quorum_dids.len() != 2 {
            return Err(TeeLockError::InvalidQuorum(format!(
                "guardian_quorum_dids must declare exactly 2 guardians, found {}",
                self.guardian_quorum_dids.len()
            )));
        }
        let mut unique = BTreeSet::new();
        for did in &self.guardian_quorum_dids {
            validate_did_qi(did).map_err(|e| TeeLockError::InvalidQuorum(e.to_string()))?;
            if !unique.insert(did.clone()) {
                return Err(TeeLockError::InvalidQuorum(
                    "guardian_quorum_dids must contain distinct did:qi controllers".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn approval_digest(&self) -> [u8; 32] {
        let mut buf = Vec::with_capacity(256);
        buf.extend_from_slice(b"CHILD-CAPSULE-APPROVAL-V1\0");
        push_len_str(&mut buf, &self.capsule_id);
        push_len_str(&mut buf, &self.first_name);
        push_len_str(&mut buf, &self.guardian_phone);
        buf.extend_from_slice(&(self.critical_medical_alerts.len() as u32).to_le_bytes());
        for alert in &self.critical_medical_alerts {
            push_len_str(&mut buf, alert);
        }
        for g in &self.guardian_quorum_dids {
            push_len_str(&mut buf, g);
        }
        push_len_str(&mut buf, self.quorum_policy.label());
        push_len_str(&mut buf, &self.epoch_id);
        push_len_str(&mut buf, &self.epoch_subkey_id);
        buf.extend_from_slice(&self.issued_at_unix.to_le_bytes());
        buf.extend_from_slice(&self.expires_at_unix.to_le_bytes());
        buf.push(u8::from(self.inert_to_strangers));
        compute_entry_digest32(&buf)
    }

    pub fn verify_parental_quorum(
        &self,
        approvals: &[GuardianQuorumApproval],
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(), TeeLockError> {
        self.validate()?;
        let digest = self.approval_digest();
        let mut verified_guardians = BTreeSet::new();

        for app in approvals {
            if !self
                .guardian_quorum_dids
                .iter()
                .any(|g| g == &app.guardian_did)
            {
                return Err(TeeLockError::InvalidQuorum(format!(
                    "signer '{}' is not in guardian_quorum_dids",
                    app.guardian_did
                )));
            }
            pqc.verify_did_proof(
                &app.guardian_did,
                None,
                QECP_DOMAIN_GUARDIAN_QUORUM,
                &digest,
                &app.signature,
            )
            .map_err(|e| TeeLockError::PqcError(e.to_string()))?;
            verified_guardians.insert(app.guardian_did.clone());
        }

        let required = self.quorum_policy.required_approvals();
        if verified_guardians.len() < required {
            return Err(TeeLockError::InvalidQuorum(format!(
                "policy {} requires {required} distinct guardian signature(s), verified {}",
                self.quorum_policy.label(),
                verified_guardians.len()
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// PQC HPKE Trait Seam (`HpkeCapsuleSealer`) & Deterministic Test Sealer
// ---------------------------------------------------------------------------

/// HPKE trait seam representing `X-Wing` / `ML-KEM-1024 + ChaCha20-Poly1305` capsule sealing
/// into `1800..=2400` byte payloads (`WP-ANCHOR-11` binds `qualia-core-db::crypto::network::hpke_pq`).
pub trait HpkeCapsuleSealer {
    fn suite_id(&self) -> &'static str;

    /// Derives the public epoch key corresponding to a responder's 32-byte epoch secret.
    fn derive_epoch_public_key(&self, epoch_subkey_secret: &[u8; 32])
        -> Result<Vec<u8>, TeeLockError>;

    /// Seals `plaintext` under `epoch_subkey_pk` into a `1800..=2400` byte opaque frame.
    fn seal_capsule(
        &self,
        plaintext: &[u8],
        epoch_subkey_id: &str,
        epoch_subkey_pk: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, TeeLockError>;

    /// Unseals a `1800..=2400` byte frame using the responder TEE's `epoch_subkey_secret`.
    fn unseal_capsule(
        &self,
        sealed_bytes: &[u8],
        epoch_subkey_id: &str,
        epoch_subkey_secret: &[u8; 32],
        aad: &[u8],
    ) -> Result<Vec<u8>, TeeLockError>;
}

/// Deterministic `1800..=2400` byte (`2368`-byte) HPKE test sealer for Waves 0-3 unit tests.
#[derive(Debug, Clone)]
pub struct TestHpkeCapsuleSealer {
    test_kem_master: [u8; 32],
}

impl Default for TestHpkeCapsuleSealer {
    fn default() -> Self {
        Self::new(compute_entry_digest32(b"WELLFAIR-TEST-XWING-HPKE-2026"))
    }
}

impl TestHpkeCapsuleSealer {
    pub const fn new(test_kem_master: [u8; 32]) -> Self {
        Self { test_kem_master }
    }

    fn shared_secret_from_pk_and_eph(
        &self,
        epoch_subkey_pk: &[u8],
        eph: &[u8; 32],
    ) -> [u8; 32] {
        let mut buf = Vec::with_capacity(DOMAIN_TEST_HPKE_SS.len() + 64 + epoch_subkey_pk.len());
        buf.extend_from_slice(DOMAIN_TEST_HPKE_SS);
        buf.extend_from_slice(&self.test_kem_master);
        push_len_bytes(&mut buf, epoch_subkey_pk);
        buf.extend_from_slice(eph);
        let ss = compute_entry_digest32(&buf);
        zeroize_bytes(&mut buf);
        ss
    }
}

impl Drop for TestHpkeCapsuleSealer {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.test_kem_master);
    }
}

impl HpkeCapsuleSealer for TestHpkeCapsuleSealer {
    fn suite_id(&self) -> &'static str {
        "test-xwing-mlkem1024-chacha20poly1305-framed-v1"
    }

    fn derive_epoch_public_key(
        &self,
        epoch_subkey_secret: &[u8; 32],
    ) -> Result<Vec<u8>, TeeLockError> {
        if *epoch_subkey_secret == [0u8; 32] {
            return Err(TeeLockError::HpkeSealError(
                "epoch_subkey_secret cannot be all-zero".to_string(),
            ));
        }
        let mut buf = [0u8; DOMAIN_TEST_HPKE_PK.len() + 32];
        let dlen = DOMAIN_TEST_HPKE_PK.len();
        buf[..dlen].copy_from_slice(DOMAIN_TEST_HPKE_PK);
        buf[dlen..].copy_from_slice(epoch_subkey_secret);
        let pk = compute_entry_digest32(&buf);
        zeroize_bytes(&mut buf);
        Ok(pk.to_vec())
    }

    fn seal_capsule(
        &self,
        plaintext: &[u8],
        epoch_subkey_id: &str,
        epoch_subkey_pk: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, TeeLockError> {
        if epoch_subkey_id.trim().is_empty() || epoch_subkey_pk.len() != 32 {
            return Err(TeeLockError::HpkeSealError(
                "invalid epoch_subkey_id or epoch_subkey_pk".to_string(),
            ));
        }
        let max_pt = XWING_ENCRYPTED_REGION_LEN - 2;
        if plaintext.len() > max_pt {
            return Err(TeeLockError::HpkeSealError(format!(
                "capsule plaintext ({} B) exceeds fixed frame capacity ({max_pt} B)",
                plaintext.len()
            )));
        }

        let pt_digest = compute_entry_digest32(plaintext);
        let mut eph_in = Vec::with_capacity(128 + aad.len());
        eph_in.extend_from_slice(DOMAIN_TEST_HPKE_EPH);
        push_len_str(&mut eph_in, epoch_subkey_id);
        push_len_bytes(&mut eph_in, epoch_subkey_pk);
        push_len_bytes(&mut eph_in, aad);
        eph_in.extend_from_slice(&pt_digest);
        let eph = compute_entry_digest32(&eph_in);
        zeroize_bytes(&mut eph_in);

        let mut kem_ct = vec![0u8; XWING_KEM_CIPHERTEXT_LEN];
        kem_ct[..32].copy_from_slice(&eph);
        let mut pad_idx = 1u32;
        let mut offset = 32usize;
        while offset < XWING_KEM_CIPHERTEXT_LEN {
            let mut p_in = [0u8; DOMAIN_TEST_HPKE_PAD.len() + 36];
            let dlen = DOMAIN_TEST_HPKE_PAD.len();
            p_in[..dlen].copy_from_slice(DOMAIN_TEST_HPKE_PAD);
            p_in[dlen..dlen + 32].copy_from_slice(&eph);
            p_in[dlen + 32..].copy_from_slice(&pad_idx.to_le_bytes());
            let block = compute_entry_digest32(&p_in);
            let take = (XWING_KEM_CIPHERTEXT_LEN - offset).min(32);
            kem_ct[offset..offset + take].copy_from_slice(&block[..take]);
            offset += take;
            pad_idx += 1;
        }

        let mut ss = self.shared_secret_from_pk_and_eph(epoch_subkey_pk, &eph);
        let nonce_full = compute_entry_digest32(&kem_ct[..64]);
        let nonce: [u8; XWING_NONCE_LEN] = nonce_full[..XWING_NONCE_LEN].try_into().unwrap();
        let mut enc_key = derive_subkey(DOMAIN_TEST_HPKE_ENC, &ss, epoch_subkey_id, &nonce);
        let mut mac_key = derive_subkey(DOMAIN_TEST_HPKE_MAC, &ss, epoch_subkey_id, &nonce);
        zeroize_bytes(&mut ss);

        let mut padded_pt = vec![0u8; XWING_ENCRYPTED_REGION_LEN];
        padded_pt[0..2].copy_from_slice(&(plaintext.len() as u16).to_le_bytes());
        padded_pt[2..2 + plaintext.len()].copy_from_slice(plaintext);

        xor_keystream(&mut padded_pt, &enc_key, &nonce);
        zeroize_bytes(&mut enc_key);

        let epoch_digest = compute_entry_digest32(epoch_subkey_id.as_bytes());
        let mut frame = Vec::with_capacity(NFC_CAPSULE_CANONICAL_BYTES);
        frame.extend_from_slice(&XWING_HEADER_MAGIC);
        frame.extend_from_slice(&epoch_digest);
        frame.extend_from_slice(&kem_ct);
        frame.extend_from_slice(&nonce);
        frame.extend_from_slice(&padded_pt);
        zeroize_bytes(&mut padded_pt);

        let mac_tag = compute_hpke_mac(&mac_key, aad, &frame);
        zeroize_bytes(&mut mac_key);
        frame.extend_from_slice(&mac_tag);

        debug_assert!((NFC_CAPSULE_MIN_BYTES..=NFC_CAPSULE_MAX_BYTES).contains(&frame.len()));
        Ok(frame)
    }

    fn unseal_capsule(
        &self,
        sealed_bytes: &[u8],
        epoch_subkey_id: &str,
        epoch_subkey_secret: &[u8; 32],
        aad: &[u8],
    ) -> Result<Vec<u8>, TeeLockError> {
        if sealed_bytes.len() != NFC_CAPSULE_CANONICAL_BYTES {
            return Err(TeeLockError::HpkeUnsealFailed(format!(
                "invalid sealed capsule frame length {}",
                sealed_bytes.len()
            )));
        }
        if sealed_bytes[0..8] != XWING_HEADER_MAGIC {
            return Err(TeeLockError::HpkeUnsealFailed(
                "invalid X-Wing capsule magic".to_string(),
            ));
        }
        let expected_epoch_digest = compute_entry_digest32(epoch_subkey_id.as_bytes());
        let actual_epoch_digest: [u8; 32] = sealed_bytes[8..40].try_into().unwrap();
        if !ct_eq_32(&expected_epoch_digest, &actual_epoch_digest) {
            return Err(TeeLockError::HpkeUnsealFailed(
                "capsule epoch_subkey_id digest mismatch".to_string(),
            ));
        }

        let kem_start = XWING_HEADER_LEN;
        let nonce_start = kem_start + XWING_KEM_CIPHERTEXT_LEN;
        let ct_start = nonce_start + XWING_NONCE_LEN;
        let mac_start = ct_start + XWING_ENCRYPTED_REGION_LEN;

        let eph: [u8; 32] = sealed_bytes[kem_start..kem_start + 32].try_into().unwrap();
        let nonce: [u8; XWING_NONCE_LEN] = sealed_bytes[nonce_start..ct_start].try_into().unwrap();
        let mac_actual: [u8; 32] = sealed_bytes[mac_start..].try_into().unwrap();

        let epoch_pk = self.derive_epoch_public_key(epoch_subkey_secret)?;
        let mut ss = self.shared_secret_from_pk_and_eph(&epoch_pk, &eph);
        let mut mac_key = derive_subkey(DOMAIN_TEST_HPKE_MAC, &ss, epoch_subkey_id, &nonce);
        let mac_expected = compute_hpke_mac(&mac_key, aad, &sealed_bytes[..mac_start]);
        zeroize_bytes(&mut mac_key);

        if !ct_eq_32(&mac_expected, &mac_actual) {
            zeroize_bytes(&mut ss);
            return Err(TeeLockError::HpkeUnsealFailed(
                "capsule AEAD authentication tag mismatch".to_string(),
            ));
        }

        let mut enc_key = derive_subkey(DOMAIN_TEST_HPKE_ENC, &ss, epoch_subkey_id, &nonce);
        zeroize_bytes(&mut ss);

        let mut buf = sealed_bytes[ct_start..mac_start].to_vec();
        xor_keystream(&mut buf, &enc_key, &nonce);
        zeroize_bytes(&mut enc_key);

        let pt_len = u16::from_le_bytes([buf[0], buf[1]]) as usize;
        if pt_len > XWING_ENCRYPTED_REGION_LEN - 2 {
            zeroize_bytes(&mut buf);
            return Err(TeeLockError::HpkeUnsealFailed(
                "corrupted capsule plaintext length".to_string(),
            ));
        }
        let out = buf[2..2 + pt_len].to_vec();
        zeroize_bytes(&mut buf);
        Ok(out)
    }
}

fn derive_subkey(domain: &[u8], ss: &[u8; 32], epoch_subkey_id: &str, nonce: &[u8]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(domain.len() + 36 + epoch_subkey_id.len() + nonce.len());
    buf.extend_from_slice(domain);
    buf.extend_from_slice(ss);
    push_len_str(&mut buf, epoch_subkey_id);
    push_len_bytes(&mut buf, nonce);
    let key = compute_entry_digest32(&buf);
    zeroize_bytes(&mut buf);
    key
}

fn xor_keystream(buf: &mut [u8], key: &[u8; 32], nonce: &[u8]) {
    let mut block_idx = 0u32;
    let mut pos = 0usize;
    while pos < buf.len() {
        let mut in_buf = Vec::with_capacity(DOMAIN_TEST_HPKE_STREAM.len() + 36 + nonce.len());
        in_buf.extend_from_slice(DOMAIN_TEST_HPKE_STREAM);
        in_buf.extend_from_slice(key);
        in_buf.extend_from_slice(nonce);
        in_buf.extend_from_slice(&block_idx.to_le_bytes());
        let ks = compute_entry_digest32(&in_buf);
        zeroize_bytes(&mut in_buf);
        let take = (buf.len() - pos).min(32);
        for i in 0..take {
            buf[pos + i] ^= ks[i];
        }
        pos += take;
        block_idx += 1;
    }
}

fn compute_hpke_mac(mac_key: &[u8; 32], aad: &[u8], body: &[u8]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(32 + 4 + aad.len() + body.len());
    buf.extend_from_slice(mac_key);
    push_len_bytes(&mut buf, aad);
    buf.extend_from_slice(body);
    let tag = compute_entry_digest32(&buf);
    zeroize_bytes(&mut buf);
    tag
}

// ---------------------------------------------------------------------------
// Physical Washproof ISO 15693 / NTAG NFC Tag Container
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NfcTagStandard {
    Iso15693GarmentButton,
    NtagInnerLiningMatrix,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildNfcTagImage {
    pub tag_standard: NfcTagStandard,
    pub tag_capacity_bytes: usize,
    pub capsule_id: String,
    pub epoch_id: String,
    pub epoch_subkey_id: String,
    pub expires_at_unix: u64,
    pub aad: Vec<u8>,
    pub sealed_payload: Vec<u8>,
    pub quorum_approvals: Vec<GuardianQuorumApproval>,
}

/// Seals a [`ChildEmergencyCapsule`] under a validated `1-of-2` / `2-of-2` parental quorum
/// into a `1800..=2400` byte HPKE payload inside a `4096..=8192` byte NFC tag image.
pub fn seal_child_capsule_for_nfc_tag(
    capsule: &ChildEmergencyCapsule,
    approvals: &[GuardianQuorumApproval],
    tag_standard: NfcTagStandard,
    tag_capacity_bytes: usize,
    epoch_subkey_pk: &[u8],
    sealer: &dyn HpkeCapsuleSealer,
    pqc: &dyn AnchorPqcProvider,
) -> Result<ChildNfcTagImage, TeeLockError> {
    if !(NFC_TAG_MIN_CAPACITY_BYTES..=NFC_TAG_MAX_CAPACITY_BYTES).contains(&tag_capacity_bytes) {
        return Err(TeeLockError::InvalidNfcTagCapacity(tag_capacity_bytes));
    }
    capsule.verify_parental_quorum(approvals, pqc)?;

    let mut plaintext = serde_json::to_vec(capsule)
        .map_err(|e| TeeLockError::HpkeSealError(format!("serialize capsule failed: {e}")))?;
    let aad = build_capsule_aad(capsule);
    let sealed_payload = sealer.seal_capsule(
        &plaintext,
        &capsule.epoch_subkey_id,
        epoch_subkey_pk,
        &aad,
    );
    zeroize_bytes(&mut plaintext);
    let sealed_payload = sealed_payload?;

    if !(NFC_CAPSULE_MIN_BYTES..=NFC_CAPSULE_MAX_BYTES).contains(&sealed_payload.len()) {
        return Err(TeeLockError::HpkeSealError(format!(
            "sealed payload ({} B) outside 1800..=2400 B specification window",
            sealed_payload.len()
        )));
    }
    if sealed_payload.len() > tag_capacity_bytes {
        return Err(TeeLockError::NfcTagCapacityExceeded {
            payload_bytes: sealed_payload.len(),
            tag_capacity_bytes,
        });
    }

    Ok(ChildNfcTagImage {
        tag_standard,
        tag_capacity_bytes,
        capsule_id: capsule.capsule_id.clone(),
        epoch_id: capsule.epoch_id.clone(),
        epoch_subkey_id: capsule.epoch_subkey_id.clone(),
        expires_at_unix: capsule.expires_at_unix,
        aad,
        sealed_payload,
        quorum_approvals: approvals.to_vec(),
    })
}

fn build_capsule_aad(capsule: &ChildEmergencyCapsule) -> Vec<u8> {
    let mut aad = Vec::with_capacity(96);
    aad.extend_from_slice(b"CHILD-NFC-AAD-V1\0");
    push_len_str(&mut aad, &capsule.capsule_id);
    push_len_str(&mut aad, &capsule.epoch_id);
    push_len_str(&mut aad, &capsule.epoch_subkey_id);
    aad.extend_from_slice(&capsule.expires_at_unix.to_le_bytes());
    aad
}

// ---------------------------------------------------------------------------
// Responder TEE Enclave (`Anvil NP64`) & 72-Hour Hardware Audit Lock
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DelayedStoreAndForwardAuditToken {
    pub token_id: String,
    pub anvil_np64_device_uuid: String,
    pub responder_did: String,
    pub monotonic_counter: u64,
    pub epoch_subkey_id: String,
    pub capsule_id: String,
    pub capsule_digest: [u8; 32],
    pub guardian_quorum_dids: Vec<String>,
    pub decrypted_at_unix: u64,
    pub tee_cosignature: Vec<u8>,
    pub nquin_audit: NQuin48,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataboxAuditFlushReceipt {
    pub flush_id: String,
    pub anvil_np64_device_uuid: String,
    pub guardian_did: String,
    pub acknowledged_token_ids: Vec<String>,
    pub flushed_at_unix: u64,
    pub databox_ack_signature: Vec<u8>,
}

/// Opaque zeroize-on-drop epoch subkey handle returned by [`ResponderTeeEnclave::unseal_epoch_subkey`].
///
/// The raw 32-byte key material stays private to this module so callers cannot bypass
/// `DelayedStoreAndForwardAuditToken` co-signing and enqueueing.
pub struct UnsealedEpochSubkeyHandle {
    pub epoch_subkey_id: String,
    secret: [u8; 32],
}

impl Drop for UnsealedEpochSubkeyHandle {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.secret);
    }
}

/// `Anvil NP64` hardware TEE enclave holding a short-lived responder epoch subkey and enforcing
/// fail-closed audit-token co-signing plus the **72-hour hardware audit lock**.
#[derive(Clone, Serialize, Deserialize)]
pub struct ResponderTeeEnclave {
    pub anvil_np64_device_uuid: String,
    pub responder_did: String,
    pub monotonic_counter: u64,
    pub epoch_subkey_id: String,
    pub epoch_valid_from_unix: u64,
    pub epoch_expires_at_unix: u64,
    epoch_subkey_secret: [u8; 32],
    pub epoch_subkey_pk: Vec<u8>,
    pub last_network_reconnection_unix: u64,
    pub pending_audit_tokens: Vec<DelayedStoreAndForwardAuditToken>,
    pub flushed_audit_token_ids: Vec<String>,
}

impl Drop for ResponderTeeEnclave {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.epoch_subkey_secret);
    }
}

impl ResponderTeeEnclave {
    #[allow(clippy::too_many_arguments)]
    pub fn provision(
        anvil_np64_device_uuid: &str,
        responder_did: &str,
        epoch_subkey_id: &str,
        epoch_valid_from_unix: u64,
        epoch_expires_at_unix: u64,
        epoch_subkey_secret: &mut [u8; 32],
        last_network_reconnection_unix: u64,
        sealer: &dyn HpkeCapsuleSealer,
    ) -> Result<Self, TeeLockError> {
        let _guard = Seed32ZeroizeGuard(epoch_subkey_secret);
        if anvil_np64_device_uuid.trim().is_empty() || epoch_subkey_id.trim().is_empty() {
            return Err(TeeLockError::InvalidCapsuleField(
                "anvil_np64_device_uuid and epoch_subkey_id cannot be empty".to_string(),
            ));
        }
        validate_did_qi(responder_did).map_err(|e| TeeLockError::PqcError(e.to_string()))?;
        if epoch_expires_at_unix <= epoch_valid_from_unix {
            return Err(TeeLockError::EpochExpired {
                expires_at_unix: epoch_expires_at_unix,
                now_unix: epoch_valid_from_unix,
            });
        }
        let epoch_subkey_pk = sealer.derive_epoch_public_key(_guard.0)?;
        Ok(Self {
            anvil_np64_device_uuid: anvil_np64_device_uuid.to_string(),
            responder_did: responder_did.to_string(),
            monotonic_counter: 0,
            epoch_subkey_id: epoch_subkey_id.to_string(),
            epoch_valid_from_unix,
            epoch_expires_at_unix,
            epoch_subkey_secret: *_guard.0,
            epoch_subkey_pk,
            last_network_reconnection_unix,
            pending_audit_tokens: Vec::new(),
            flushed_audit_token_ids: Vec::new(),
        })
    }

    pub fn record_network_reconnection(&mut self, now_unix: u64) -> Result<(), TeeLockError> {
        if now_unix < self.last_network_reconnection_unix {
            return Err(TeeLockError::ClockRollbackDetected {
                last_reconnection_unix: self.last_network_reconnection_unix,
                now_unix,
            });
        }
        self.last_network_reconnection_unix = now_unix;
        Ok(())
    }

    /// Gatekeeper enforcing the **72-hour (`259_200` s) hardware audit lock** and epoch validity.
    ///
    /// Refuses fail-closed (`TeeLockError::UnflushedAuditTokenOverdue72h`) if any un-flushed
    /// [`DelayedStoreAndForwardAuditToken`] has age `> 72 hours` (`259_200` s) since
    /// `last_network_reconnection_unix`.
    pub fn unseal_epoch_subkey(
        &self,
        now_unix: u64,
    ) -> Result<UnsealedEpochSubkeyHandle, TeeLockError> {
        if now_unix < self.last_network_reconnection_unix {
            return Err(TeeLockError::ClockRollbackDetected {
                last_reconnection_unix: self.last_network_reconnection_unix,
                now_unix,
            });
        }
        if !self.pending_audit_tokens.is_empty() {
            let age_since_reconnection = now_unix.saturating_sub(self.last_network_reconnection_unix);
            if age_since_reconnection > TEE_AUDIT_LOCK_MAX_AGE_SECS {
                return Err(TeeLockError::UnflushedAuditTokenOverdue72h {
                    oldest_age_secs: age_since_reconnection,
                    deadline_secs: TEE_AUDIT_LOCK_MAX_AGE_SECS,
                    pending_count: self.pending_audit_tokens.len(),
                });
            }
        }
        if now_unix < self.epoch_valid_from_unix || now_unix >= self.epoch_expires_at_unix {
            return Err(TeeLockError::EpochExpired {
                expires_at_unix: self.epoch_expires_at_unix,
                now_unix,
            });
        }

        Ok(UnsealedEpochSubkeyHandle {
            epoch_subkey_id: self.epoch_subkey_id.clone(),
            secret: self.epoch_subkey_secret,
        })
    }

    /// Offline emergency decryption of a child's NFC capsule inside the accredited responder TEE.
    ///
    /// Refuses fail-closed if:
    /// - `enqueue_audit_token == false` (`TeeLockError::AuditTokenNotEnqueued`),
    /// - the 72-hour hardware audit lock is triggered (`TeeLockError::UnflushedAuditTokenOverdue72h`),
    /// - epoch subkey is expired or mismatched, or
    /// - HPKE AEAD authentication fails.
    pub fn offline_decrypt_nfc_capsule(
        &mut self,
        tag: &ChildNfcTagImage,
        now_unix: u64,
        enqueue_audit_token: bool,
        sealer: &dyn HpkeCapsuleSealer,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(ChildEmergencyCapsule, DelayedStoreAndForwardAuditToken), TeeLockError> {
        if !enqueue_audit_token {
            return Err(TeeLockError::AuditTokenNotEnqueued);
        }
        if tag.epoch_subkey_id != self.epoch_subkey_id {
            return Err(TeeLockError::EpochMismatch {
                expected: self.epoch_subkey_id.clone(),
                actual: tag.epoch_subkey_id.clone(),
            });
        }

        let handle = self.unseal_epoch_subkey(now_unix)?;
        let mut plaintext = sealer.unseal_capsule(
            &tag.sealed_payload,
            &handle.epoch_subkey_id,
            &handle.secret,
            &tag.aad,
        )?;
        drop(handle);

        let capsule: ChildEmergencyCapsule = serde_json::from_slice(&plaintext).map_err(|e| {
            zeroize_bytes(&mut plaintext);
            TeeLockError::HpkeUnsealFailed(format!("invalid decrypted capsule JSON: {e}"))
        })?;
        let capsule_digest = compute_entry_digest32(&plaintext);
        zeroize_bytes(&mut plaintext);

        capsule.validate()?;
        if capsule.epoch_subkey_id != self.epoch_subkey_id {
            return Err(TeeLockError::EpochMismatch {
                expected: self.epoch_subkey_id.clone(),
                actual: capsule.epoch_subkey_id.clone(),
            });
        }
        if now_unix >= capsule.expires_at_unix {
            return Err(TeeLockError::EpochExpired {
                expires_at_unix: capsule.expires_at_unix,
                now_unix,
            });
        }

        let next_counter = self.monotonic_counter + 1;
        let token_id = format!(
            "AUD-{}-{:08}",
            self.anvil_np64_device_uuid, next_counter
        );
        let audit_payload = encode_audit_token_payload(
            &token_id,
            &self.anvil_np64_device_uuid,
            &self.responder_did,
            next_counter,
            &self.epoch_subkey_id,
            &capsule.capsule_id,
            &capsule_digest,
            &capsule.guardian_quorum_dids,
            now_unix,
        );
        let tee_cosignature = pqc
            .sign_did_proof(&self.responder_did, QECP_DOMAIN_TEE_AUDIT_TOKEN, &audit_payload)
            .map_err(|e| TeeLockError::PqcError(e.to_string()))?;

        let nquin_audit = NQuin48::new(
            q_hash_u64(&self.anvil_np64_device_uuid),
            q_hash_u64("custody:emitsAuditToken"),
            q_hash_u64(&token_id),
            q_hash_u64(&capsule.capsule_id),
            now_unix,
        );

        let token = DelayedStoreAndForwardAuditToken {
            token_id,
            anvil_np64_device_uuid: self.anvil_np64_device_uuid.clone(),
            responder_did: self.responder_did.clone(),
            monotonic_counter: next_counter,
            epoch_subkey_id: self.epoch_subkey_id.clone(),
            capsule_id: capsule.capsule_id.clone(),
            capsule_digest,
            guardian_quorum_dids: capsule.guardian_quorum_dids.clone(),
            decrypted_at_unix: now_unix,
            tee_cosignature,
            nquin_audit,
        };

        self.monotonic_counter = next_counter;
        self.pending_audit_tokens.push(token.clone());
        Ok((capsule, token))
    }

    /// Verifies a [`DelayedStoreAndForwardAuditToken`] QECP TEE co-signature fail-closed.
    pub fn verify_audit_token(
        token: &DelayedStoreAndForwardAuditToken,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(), TeeLockError> {
        let payload = encode_audit_token_payload(
            &token.token_id,
            &token.anvil_np64_device_uuid,
            &token.responder_did,
            token.monotonic_counter,
            &token.epoch_subkey_id,
            &token.capsule_id,
            &token.capsule_digest,
            &token.guardian_quorum_dids,
            token.decrypted_at_unix,
        );
        pqc.verify_did_proof(
            &token.responder_did,
            None,
            QECP_DOMAIN_TEE_AUDIT_TOKEN,
            &payload,
            &token.tee_cosignature,
        )
        .map(|_| ())
        .map_err(|e| TeeLockError::PqcError(e.to_string()))
    }

    /// Creates a guardian Databox flush acknowledgment receipt (test/runtime helper).
    pub fn build_databox_flush_receipt(
        &self,
        flush_id: &str,
        guardian_did: &str,
        flushed_at_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<DataboxAuditFlushReceipt, TeeLockError> {
        validate_did_qi(guardian_did).map_err(|e| TeeLockError::PqcError(e.to_string()))?;
        let token_ids: Vec<String> = self
            .pending_audit_tokens
            .iter()
            .map(|t| t.token_id.clone())
            .collect();
        let payload = encode_databox_flush_payload(
            flush_id,
            &self.anvil_np64_device_uuid,
            guardian_did,
            &token_ids,
            flushed_at_unix,
        );
        let sig = pqc
            .sign_did_proof(guardian_did, QECP_DOMAIN_DATABOX_FLUSH_ACK, &payload)
            .map_err(|e| TeeLockError::PqcError(e.to_string()))?;
        Ok(DataboxAuditFlushReceipt {
            flush_id: flush_id.to_string(),
            anvil_np64_device_uuid: self.anvil_np64_device_uuid.clone(),
            guardian_did: guardian_did.to_string(),
            acknowledged_token_ids: token_ids,
            flushed_at_unix,
            databox_ack_signature: sig,
        })
    }

    /// Flushes acknowledged [`DelayedStoreAndForwardAuditToken`]s to the guardian's Databox inbox,
    /// lifting the 72-hour hardware audit lock only once every pending token is verified & cleared.
    pub fn flush_audit_tokens_to_databox(
        &mut self,
        receipt: &DataboxAuditFlushReceipt,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<usize, TeeLockError> {
        if receipt.anvil_np64_device_uuid != self.anvil_np64_device_uuid {
            return Err(TeeLockError::AuditFlushRejected(
                "device UUID mismatch on Databox receipt".to_string(),
            ));
        }
        if receipt.flushed_at_unix < self.last_network_reconnection_unix {
            return Err(TeeLockError::ClockRollbackDetected {
                last_reconnection_unix: self.last_network_reconnection_unix,
                now_unix: receipt.flushed_at_unix,
            });
        }
        for tok in &self.pending_audit_tokens {
            if !tok.guardian_quorum_dids.iter().any(|g| g == &receipt.guardian_did) {
                return Err(TeeLockError::AuditFlushRejected(format!(
                    "guardian '{}' is not authorized for capsule '{}'",
                    receipt.guardian_did, tok.capsule_id
                )));
            }
            if !receipt
                .acknowledged_token_ids
                .iter()
                .any(|id| id == &tok.token_id)
            {
                return Err(TeeLockError::AuditFlushRejected(format!(
                    "receipt missing acknowledgment for pending token '{}'",
                    tok.token_id
                )));
            }
            Self::verify_audit_token(tok, pqc)?;
        }

        let payload = encode_databox_flush_payload(
            &receipt.flush_id,
            &receipt.anvil_np64_device_uuid,
            &receipt.guardian_did,
            &receipt.acknowledged_token_ids,
            receipt.flushed_at_unix,
        );
        pqc.verify_did_proof(
            &receipt.guardian_did,
            None,
            QECP_DOMAIN_DATABOX_FLUSH_ACK,
            &payload,
            &receipt.databox_ack_signature,
        )
        .map_err(|e| TeeLockError::AuditFlushRejected(e.to_string()))?;

        let flushed_count = self.pending_audit_tokens.len();
        for tok in self.pending_audit_tokens.drain(..) {
            self.flushed_audit_token_ids.push(tok.token_id);
        }
        self.last_network_reconnection_unix = receipt.flushed_at_unix;
        Ok(flushed_count)
    }
}

#[allow(clippy::too_many_arguments)]
fn encode_audit_token_payload(
    token_id: &str,
    anvil_np64_device_uuid: &str,
    responder_did: &str,
    monotonic_counter: u64,
    epoch_subkey_id: &str,
    capsule_id: &str,
    capsule_digest: &[u8; 32],
    guardian_quorum_dids: &[String],
    decrypted_at_unix: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(b"TEE-AUDIT-TOKEN-V1\0");
    push_len_str(&mut out, token_id);
    push_len_str(&mut out, anvil_np64_device_uuid);
    push_len_str(&mut out, responder_did);
    out.extend_from_slice(&monotonic_counter.to_le_bytes());
    push_len_str(&mut out, epoch_subkey_id);
    push_len_str(&mut out, capsule_id);
    out.extend_from_slice(capsule_digest);
    out.extend_from_slice(&(guardian_quorum_dids.len() as u32).to_le_bytes());
    for g in guardian_quorum_dids {
        push_len_str(&mut out, g);
    }
    out.extend_from_slice(&decrypted_at_unix.to_le_bytes());
    out
}

fn encode_databox_flush_payload(
    flush_id: &str,
    device_uuid: &str,
    guardian_did: &str,
    token_ids: &[String],
    flushed_at_unix: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(192 + token_ids.len() * 48);
    out.extend_from_slice(b"DATABOX-FLUSH-V1\0");
    push_len_str(&mut out, flush_id);
    push_len_str(&mut out, device_uuid);
    push_len_str(&mut out, guardian_did);
    out.extend_from_slice(&(token_ids.len() as u32).to_le_bytes());
    for id in token_ids {
        push_len_str(&mut out, id);
    }
    out.extend_from_slice(&flushed_at_unix.to_le_bytes());
    out
}

/// Format helper for NQuin parity check / audit summary strings.
pub fn capsule_digest_hex(capsule: &ChildEmergencyCapsule) -> String {
    hex_encode(&capsule.approval_digest())
}
