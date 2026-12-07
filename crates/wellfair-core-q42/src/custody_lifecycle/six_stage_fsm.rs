//! Six-Stage Physical Anchor Custody State Machine, 32-Byte `sk_0_seed` QR Provisioning,
//! Checkout Privacy Airlock, Stage 5 Return Escrow, and `AnchorPqcProvider` Trait Seam (`WP-ANCHOR-09`).
//!
//! Governance & Ontological Alignment (`physical-anchor-custody.n3`, `physical-anchor-custody.shacl.n3`):
//! - Supports both Profile A (`Anchor128`, 23-byte `CreationTreeAnchor` frame) and Profile B
//!   (`Anchor92`, 14-byte `CA-Polar(256, 112)` frame) with shared 12-bit K-anonymous `shard_id`.
//! - Stage 1 (`Dormant`): Minted item + 32-byte `sk_0_seed` (fits inside `29x29` Version 3 retail QR)
//!   + blinded commitment `c_i = H(anchor_bytes || salt_i)` + QECP-signed Batch Merkle Root `R_batch`.
//! - Stage 2 (`InTransit`): UNTP Digital Traceability Event delegation of `R_batch` with `O(1)`
//!   stolen-carton root revocation (`HashSet<[u8; 32]>`).
//! - Stage 3 (`RetailStock`): Wholesale carton sub-root `R_carton` delegation.
//! - Stage 4 (`Active`): Checkout Privacy Airlock — POS signs `PurchaseReceiptCredential` over
//!   blinded `c_i` ONLY (never receives raw `Anchor_i` and cannot link `c_i` to street `Anchor_i`);
//!   buyer scans unwrapped 32B `sk_0_seed` + item anchor, proves Merkle inclusion, rotates to local
//!   `did:qi` vault key `pk_1`, and volatile-zeroizes `sk_0_seed`.
//! - Stage 5 (`RetailReSealEscrow`): Buyer co-signs `CustodyRelinquish` rotating `pk_1 -> RetailReSealEscrow`
//!   paired with replacement sealed seed `sk_0_seed'`, blocking buy-claim-return shelf hijacking.
//! - Stage 6 (`Rebound` / `BearerClaimable`): P2P `CustodyTransferCredential` (`pk_1 -> pk_2`) or
//!   `BearerClaimable` op-shop release wiping prior owner endpoints cleanly.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use std::collections::{BTreeMap, HashSet};

use qap_format_core::{
    compute_entry_digest32, hex_encode, q_hash_u64, NQuin48, QecpKeypair, QecpPublicKey,
    QecpSignatureEnvelope,
};
use serde::{Deserialize, Serialize};

use crate::sanctuary_bioseal::{ct_eq_32, zeroize_bytes};

/// Version 3 (`29x29`) QR binary byte capacity at Error Correction Level Q (`32` bytes).
pub const QR_V3_29X29_ECC_Q_BYTES: usize = 32;
/// Version 3 (`29x29`) QR binary byte capacity at Error Correction Level M (`42` bytes).
pub const QR_V3_29X29_ECC_M_BYTES: usize = 42;
/// Mandatory byte length of the unwrapped retail genesis seed `sk_0_seed`.
pub const GENESIS_SEED_BYTES: usize = 32;
/// Maximum valid 12-bit K-anonymous shard identifier (`2^12 - 1`).
pub const MAX_SHARD_ID_12BIT: u16 = 0x0FFF;

const ANCHOR_V1_PREAMBLE: [u8; 2] = [0xF9, 0xAD];
const ANCHOR_V1_PROTOCOL: u8 = 1;

const DOMAIN_BLINDED_COMMIT: &[u8] = b"ANCHOR-BLINDED-COMMIT-V1\0";
const DOMAIN_MERKLE_LEAF: &[u8] = b"ANCHOR-MERKLE-LEAF-V1\0";
const DOMAIN_MERKLE_NODE: &[u8] = b"ANCHOR-MERKLE-NODE-V1\0";
const DOMAIN_GENESIS_ED25519: &[u8] = b"ANCHOR-GENESIS-ED25519-V1\0";
const DOMAIN_GENESIS_MLDSA87: &[u8] = b"ANCHOR-GENESIS-MLDSA87-V1\0";
const DOMAIN_TEST_DID_IDENTITY: &[u8] = b"ANCHOR-TEST-DID-QECP-V1\0";
const DOMAIN_BEARER_TOKEN_COMMIT: &[u8] = b"ANCHOR-BEARER-TOKEN-V1\0";

pub const QECP_DOMAIN_BATCH_ROOT: &str = "ANCHOR-BATCH-ROOT-V1";
pub const QECP_DOMAIN_UNTP_DELEGATION: &str = "ANCHOR-UNTP-DELEGATION-V1";
pub const QECP_DOMAIN_POS_RECEIPT: &str = "ANCHOR-POS-PURCHASE-RECEIPT-V1";
pub const QECP_DOMAIN_GENESIS_ROTATE: &str = "ANCHOR-GENESIS-ROTATE-PK1-V1";
pub const QECP_DOMAIN_BUYER_CLAIM: &str = "ANCHOR-BUYER-CLAIM-PK1-V1";
pub const QECP_DOMAIN_CUSTODY_RELINQUISH: &str = "ANCHOR-CUSTODY-RELINQUISH-V1";
pub const QECP_DOMAIN_RESEAL_ATTEST: &str = "ANCHOR-RESEAL-RETAIL-V1";
pub const QECP_DOMAIN_P2P_TRANSFER: &str = "ANCHOR-P2P-TRANSFER-V1";
pub const QECP_DOMAIN_BEARER_CLAIM: &str = "ANCHOR-BEARER-CLAIM-V1";

// ---------------------------------------------------------------------------
// Shared Helpers & Errors
// ---------------------------------------------------------------------------

#[inline(never)]
pub(crate) fn ct_eq_slice(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub(crate) struct Seed32ZeroizeGuard<'a>(pub &'a mut [u8; 32]);

impl Drop for Seed32ZeroizeGuard<'_> {
    fn drop(&mut self) {
        zeroize_bytes(self.0);
    }
}

/// Errors returned across the 6-stage custody FSM, ACL receipts, and policy gates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CustodyLifecycleError {
    InvalidDidQi(String),
    InvalidPhysicalAnchor(String),
    InvalidSeed(String),
    InvalidSalt,
    InvalidStageTransition {
        expected: &'static str,
        actual: CustodyStage,
    },
    CartonRevoked(String),
    CommitmentMismatch,
    GenesisKeyMismatch,
    MerkleVerificationFailed(String),
    PqcVerificationFailed(String),
    ReturnHijackBlocked(String),
    PriorEndpointsNotWiped,
    UnauthorizedCustodian,
    ReceiptValidationFailed(String),
    RecallBulletinInvalid(String),
    PriceDisclosureVerificationFailed,
    RecordAlreadyExists(String),
    RecordNotFound(String),
}

impl fmt::Display for CustodyLifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDidQi(did) => write!(f, "invalid did:qi identifier '{did}'"),
            Self::InvalidPhysicalAnchor(msg) => write!(f, "invalid physical anchor: {msg}"),
            Self::InvalidSeed(msg) => write!(f, "invalid 32-byte genesis seed: {msg}"),
            Self::InvalidSalt => write!(f, "blinding salt cannot be all-zero"),
            Self::InvalidStageTransition { expected, actual } => write!(
                f,
                "invalid custody stage transition: expected {expected}, found {actual:?}"
            ),
            Self::CartonRevoked(root) => {
                write!(f, "carton sub-root {root} revoked in O(1) stolen carton registry")
            }
            Self::CommitmentMismatch => {
                write!(f, "salted anchor commitment c_i mismatch (Checkout Privacy Airlock)")
            }
            Self::GenesisKeyMismatch => write!(f, "derived genesis public key pk_0 mismatch"),
            Self::MerkleVerificationFailed(msg) => {
                write!(f, "batch/carton Merkle inclusion verification failed: {msg}")
            }
            Self::PqcVerificationFailed(msg) => {
                write!(f, "QECP signature verification failed: {msg}")
            }
            Self::ReturnHijackBlocked(msg) => {
                write!(f, "Stage 5 buy-claim-return shelf hijacking blocked: {msg}")
            }
            Self::PriorEndpointsNotWiped => {
                write!(f, "Stage 6 transfer failed: prior owner endpoints not wiped")
            }
            Self::UnauthorizedCustodian => {
                write!(f, "caller is not the authorized custodian for this stage")
            }
            Self::ReceiptValidationFailed(msg) => {
                write!(f, "ACL s 100(4) receipt validation failed: {msg}")
            }
            Self::RecallBulletinInvalid(msg) => {
                write!(f, "safety recall bulletin verification failed: {msg}")
            }
            Self::PriceDisclosureVerificationFailed => {
                write!(f, "price-blinded gift voucher verification failed")
            }
            Self::RecordAlreadyExists(id) => write!(f, "custody record '{id}' already exists"),
            Self::RecordNotFound(id) => write!(f, "custody record '{id}' not found"),
        }
    }
}

impl std::error::Error for CustodyLifecycleError {}

/// Validate canonical `did:qi:z<base58btc>` syntax fail-closed.
pub fn validate_did_qi(did: &str) -> Result<(), CustodyLifecycleError> {
    let Some(rest) = did.strip_prefix("did:qi:z") else {
        return Err(CustodyLifecycleError::InvalidDidQi(did.to_string()));
    };
    if rest.is_empty()
        || !rest.bytes().all(|b| {
            matches!(
                b,
                b'1'..=b'9' | b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'a'..=b'k' | b'm'..=b'z'
            )
        })
    {
        return Err(CustodyLifecycleError::InvalidDidQi(did.to_string()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Physical Anchor Specifications (`Anchor128` & `Anchor92`) & `29x29` QR Seed
// ---------------------------------------------------------------------------

/// Physical anchor payload matching Profile A (`Anchor128`) or Profile B (`Anchor92`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhysicalAnchorSpec {
    Anchor128 {
        carrier_id: u8,
        digest_128: [u8; 16],
        bom_slot: u16,
        governance_flags: u8,
    },
    Anchor92 {
        mode: u8,
        shard_id: u16,
        digest_80: [u8; 10],
    },
}

fn crc8_anchor(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &byte in bytes {
        crc ^= byte;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc & 0x80 == 0 { 0 } else { 0x07 };
        }
    }
    crc
}

fn crc16_ccitt_false(bytes: &[u8]) -> u16 {
    let mut crc = 0xFFFFu16;
    for &b in bytes {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if (crc & 0x8000) != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

impl PhysicalAnchorSpec {
    pub fn validate(&self) -> Result<(), CustodyLifecycleError> {
        match *self {
            Self::Anchor128 { carrier_id, .. } => {
                if !(1..=6).contains(&carrier_id) {
                    return Err(CustodyLifecycleError::InvalidPhysicalAnchor(format!(
                        "Anchor128 carrier_id must be 1..=6, got {carrier_id}"
                    )));
                }
                Ok(())
            }
            Self::Anchor92 { mode, shard_id, .. } => {
                if !(1..=5).contains(&mode) {
                    return Err(CustodyLifecycleError::InvalidPhysicalAnchor(format!(
                        "Anchor92 mode nibble must be 1..=5, got {mode}"
                    )));
                }
                if shard_id > MAX_SHARD_ID_12BIT {
                    return Err(CustodyLifecycleError::InvalidPhysicalAnchor(format!(
                        "Anchor92 shard_id must be <= {MAX_SHARD_ID_12BIT}, got {shard_id}"
                    )));
                }
                Ok(())
            }
        }
    }

    /// Returns the shared 12-bit K-anonymous routing shard key (`0..=4095`).
    pub const fn shard_id(&self) -> u16 {
        match *self {
            Self::Anchor128 { digest_128, .. } => {
                ((digest_128[0] as u16) << 4) | ((digest_128[1] as u16) >> 4)
            }
            Self::Anchor92 { shard_id, .. } => shard_id & MAX_SHARD_ID_12BIT,
        }
    }

    /// Serializes to the canonical binary wire frame (`23` bytes for `Anchor128`, `14` bytes for `Anchor92`).
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, CustodyLifecycleError> {
        self.validate()?;
        match *self {
            Self::Anchor128 {
                carrier_id,
                digest_128,
                bom_slot,
                governance_flags,
            } => {
                let mut out = Vec::with_capacity(23);
                out.extend_from_slice(&ANCHOR_V1_PREAMBLE);
                out.push((ANCHOR_V1_PROTOCOL << 4) | carrier_id);
                out.extend_from_slice(&digest_128);
                out.extend_from_slice(&bom_slot.to_be_bytes());
                out.push(governance_flags);
                let c = crc8_anchor(&out);
                out.push(c);
                Ok(out)
            }
            Self::Anchor92 {
                mode,
                shard_id,
                digest_80,
            } => {
                let shard = shard_id & MAX_SHARD_ID_12BIT;
                let mut out = Vec::with_capacity(14);
                out.push((mode << 4) | ((shard >> 8) as u8 & 0x0F));
                out.push((shard & 0xFF) as u8);
                out.extend_from_slice(&digest_80);
                let c = crc16_ccitt_false(&out);
                out.push((c >> 8) as u8);
                out.push((c & 0xFF) as u8);
                Ok(out)
            }
        }
    }

    /// Deterministic hex identifier for local Sanctuary indexing (`SHA-256` of canonical frame).
    pub fn canonical_digest_hex(&self) -> Result<String, CustodyLifecycleError> {
        let bytes = self.to_canonical_bytes()?;
        Ok(hex_encode(&compute_entry_digest32(&bytes)))
    }
}

/// Tamper-evident 32-byte genesis seed printed inside sealed retail packaging (`29x29` Version 3 QR).
///
/// Automatically volatile-zeroized on `Drop` so no stray copies persist in heap/stack memory.
pub struct SealedRetailQrSeed {
    sk_0_seed: [u8; GENESIS_SEED_BYTES],
}

impl SealedRetailQrSeed {
    pub fn from_seed(seed: [u8; GENESIS_SEED_BYTES]) -> Result<Self, CustodyLifecycleError> {
        if seed == [0u8; GENESIS_SEED_BYTES] {
            return Err(CustodyLifecycleError::InvalidSeed(
                "sk_0_seed cannot be all-zero".to_string(),
            ));
        }
        Ok(Self { sk_0_seed: seed })
    }

    /// Emits the raw 32-byte QR Version 3 (`29x29`, ECC-Q = 32B, ECC-M = 42B) payload.
    pub fn export_qr_v3_payload(&self) -> Result<[u8; GENESIS_SEED_BYTES], CustodyLifecycleError> {
        const _: () = assert!(GENESIS_SEED_BYTES <= QR_V3_29X29_ECC_Q_BYTES);
        const _: () = assert!(GENESIS_SEED_BYTES <= QR_V3_29X29_ECC_M_BYTES);
        if self.sk_0_seed == [0u8; GENESIS_SEED_BYTES] {
            return Err(CustodyLifecycleError::InvalidSeed(
                "sealed QR seed has already been zeroized".to_string(),
            ));
        }
        Ok(self.sk_0_seed)
    }

    /// Returns mutable access to the 32-byte seed for one-shot consumption and volatile zeroization.
    pub fn expose_mut_for_claim(&mut self) -> &mut [u8; GENESIS_SEED_BYTES] {
        &mut self.sk_0_seed
    }

    pub fn is_zeroized(&self) -> bool {
        self.sk_0_seed == [0u8; GENESIS_SEED_BYTES]
    }
}

impl Drop for SealedRetailQrSeed {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.sk_0_seed);
    }
}

// ---------------------------------------------------------------------------
// PQC Trait Seam (`AnchorPqcProvider`) & Deterministic Test Implementation
// ---------------------------------------------------------------------------

/// Post-quantum cryptography trait seam decoupling `wellfair-core-q42` custody workflows
/// from `qualia-core-db/src/crypto/**` until Wave 4 (`WP-ANCHOR-11`) QECP/BLAKE3 wiring.
pub trait AnchorPqcProvider {
    fn suite_id(&self) -> &'static str;

    /// Computes blinded outer commitment `c_i = H(anchor_bytes || salt_i)`.
    fn commit_anchor(
        &self,
        anchor_bytes: &[u8],
        salt: &[u8; 32],
    ) -> Result<[u8; 32], CustodyLifecycleError>;

    /// Deterministically derives genesis public key `pk_0` from the 32-byte `sk_0_seed`.
    fn derive_genesis_public_key(
        &self,
        sk_0_seed: &[u8; 32],
    ) -> Result<Vec<u8>, CustodyLifecycleError>;

    /// Signs a payload with the genesis keypair derived from `sk_0_seed`.
    fn sign_with_genesis_seed(
        &self,
        sk_0_seed: &[u8; 32],
        signer_did: &str,
        domain: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, CustodyLifecycleError>;

    /// Verifies a genesis signature using only the public key `genesis_pk` (no seed needed).
    fn verify_genesis_signature(
        &self,
        genesis_pk: &[u8],
        signer_did: &str,
        domain: &str,
        payload: &[u8],
        signature: &[u8],
    ) -> Result<(), CustodyLifecycleError>;

    /// Derives/looks up the QECP public key for a `did:qi` participant.
    fn derive_did_public_key(&self, signer_did: &str) -> Result<Vec<u8>, CustodyLifecycleError>;

    /// Signs `payload` under `domain` as `signer_did` (`did:qi`).
    fn sign_did_proof(
        &self,
        signer_did: &str,
        domain: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, CustodyLifecycleError>;

    /// Verifies a QECP `did:qi` proof over `domain` and `payload`, pinning `expected_pk` when supplied.
    fn verify_did_proof(
        &self,
        signer_did: &str,
        expected_pk: Option<&[u8]>,
        domain: &str,
        payload: &[u8],
        signature: &[u8],
    ) -> Result<Vec<u8>, CustodyLifecycleError>;
}

/// Deterministic QECP (`Ed25519 + ML-DSA-87`) + SHA-256 commitment provider for Waves 0-3 unit tests.
#[derive(Debug, Clone)]
pub struct TestAnchorPqcProvider {
    identity_secret: [u8; 32],
}

impl Default for TestAnchorPqcProvider {
    fn default() -> Self {
        Self::new(compute_entry_digest32(b"WELLFAIR-TEST-ANCHOR-PQC-2026"))
    }
}

impl TestAnchorPqcProvider {
    pub const fn new(identity_secret: [u8; 32]) -> Self {
        Self { identity_secret }
    }

    fn keypair_from_genesis_seed(
        sk_0_seed: &[u8; 32],
    ) -> Result<QecpKeypair, CustodyLifecycleError> {
        if *sk_0_seed == [0u8; 32] {
            return Err(CustodyLifecycleError::InvalidSeed(
                "sk_0_seed cannot be all-zero".to_string(),
            ));
        }
        let mut buf_ed = [0u8; 64];
        let mut buf_ml = [0u8; 64];
        let ed_dlen = DOMAIN_GENESIS_ED25519.len();
        buf_ed[..ed_dlen].copy_from_slice(DOMAIN_GENESIS_ED25519);
        buf_ed[ed_dlen..ed_dlen + 32].copy_from_slice(sk_0_seed);
        let mut ed_seed = compute_entry_digest32(&buf_ed[..ed_dlen + 32]);
        zeroize_bytes(&mut buf_ed);

        let ml_dlen = DOMAIN_GENESIS_MLDSA87.len();
        buf_ml[..ml_dlen].copy_from_slice(DOMAIN_GENESIS_MLDSA87);
        buf_ml[ml_dlen..ml_dlen + 32].copy_from_slice(sk_0_seed);
        let mut ml_seed = compute_entry_digest32(&buf_ml[..ml_dlen + 32]);
        zeroize_bytes(&mut buf_ml);

        let kp = QecpKeypair::from_seed_pair(ed_seed, ml_seed)
            .map_err(CustodyLifecycleError::PqcVerificationFailed);
        zeroize_bytes(&mut ed_seed);
        zeroize_bytes(&mut ml_seed);
        kp
    }

    fn keypair_for_did(&self, signer_did: &str) -> Result<QecpKeypair, CustodyLifecycleError> {
        validate_did_qi(signer_did)?;
        let domain = std::str::from_utf8(&DOMAIN_TEST_DID_IDENTITY[..DOMAIN_TEST_DID_IDENTITY.len() - 1])
            .unwrap_or("ANCHOR-TEST-DID-QECP-V1");
        QecpKeypair::derive_for_identity(domain, signer_did, &self.identity_secret)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)
    }
}

impl Drop for TestAnchorPqcProvider {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.identity_secret);
    }
}

impl AnchorPqcProvider for TestAnchorPqcProvider {
    fn suite_id(&self) -> &'static str {
        "test-qecp-ed25519-mldsa87-sha256-v1"
    }

    fn commit_anchor(
        &self,
        anchor_bytes: &[u8],
        salt: &[u8; 32],
    ) -> Result<[u8; 32], CustodyLifecycleError> {
        if anchor_bytes.is_empty() {
            return Err(CustodyLifecycleError::InvalidPhysicalAnchor(
                "anchor_bytes cannot be empty".to_string(),
            ));
        }
        if *salt == [0u8; 32] {
            return Err(CustodyLifecycleError::InvalidSalt);
        }
        let mut buf = Vec::with_capacity(DOMAIN_BLINDED_COMMIT.len() + 4 + anchor_bytes.len() + 32);
        buf.extend_from_slice(DOMAIN_BLINDED_COMMIT);
        buf.extend_from_slice(&(anchor_bytes.len() as u32).to_le_bytes());
        buf.extend_from_slice(anchor_bytes);
        buf.extend_from_slice(salt);
        let out = compute_entry_digest32(&buf);
        zeroize_bytes(&mut buf);
        Ok(out)
    }

    fn derive_genesis_public_key(
        &self,
        sk_0_seed: &[u8; 32],
    ) -> Result<Vec<u8>, CustodyLifecycleError> {
        let kp = Self::keypair_from_genesis_seed(sk_0_seed)?;
        Ok(kp.public_key().to_wire_bytes())
    }

    fn sign_with_genesis_seed(
        &self,
        sk_0_seed: &[u8; 32],
        signer_did: &str,
        domain: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, CustodyLifecycleError> {
        if signer_did.trim().is_empty() {
            return Err(CustodyLifecycleError::InvalidDidQi(signer_did.to_string()));
        }
        let kp = Self::keypair_from_genesis_seed(sk_0_seed)?;
        let env = kp
            .sign_deterministic(domain, signer_did, payload)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        Ok(env.to_wire_bytes())
    }

    fn verify_genesis_signature(
        &self,
        genesis_pk: &[u8],
        signer_did: &str,
        domain: &str,
        payload: &[u8],
        signature: &[u8],
    ) -> Result<(), CustodyLifecycleError> {
        let trusted_pk = QecpPublicKey::from_wire_bytes(genesis_pk)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        let env = QecpSignatureEnvelope::from_bytes(signature)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        if env.signer_did != signer_did {
            return Err(CustodyLifecycleError::PqcVerificationFailed(format!(
                "genesis signer_did mismatch: expected '{signer_did}', got '{}'",
                env.signer_did
            )));
        }
        env.verify_with_trusted_key(domain, payload, &trusted_pk)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)
    }

    fn derive_did_public_key(&self, signer_did: &str) -> Result<Vec<u8>, CustodyLifecycleError> {
        let kp = self.keypair_for_did(signer_did)?;
        Ok(kp.public_key().to_wire_bytes())
    }

    fn sign_did_proof(
        &self,
        signer_did: &str,
        domain: &str,
        payload: &[u8],
    ) -> Result<Vec<u8>, CustodyLifecycleError> {
        let kp = self.keypair_for_did(signer_did)?;
        let env = kp
            .sign_deterministic(domain, signer_did, payload)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        Ok(env.to_wire_bytes())
    }

    fn verify_did_proof(
        &self,
        signer_did: &str,
        expected_pk: Option<&[u8]>,
        domain: &str,
        payload: &[u8],
        signature: &[u8],
    ) -> Result<Vec<u8>, CustodyLifecycleError> {
        validate_did_qi(signer_did)?;
        let env = QecpSignatureEnvelope::from_bytes(signature)
            .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        if env.signer_did != signer_did {
            return Err(CustodyLifecycleError::PqcVerificationFailed(format!(
                "did:qi proof signer mismatch: expected '{signer_did}', got '{}'",
                env.signer_did
            )));
        }
        if let Some(pk_bytes) = expected_pk {
            let trusted_pk = QecpPublicKey::from_wire_bytes(pk_bytes)
                .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
            env.verify_with_trusted_key(domain, payload, &trusted_pk)
                .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        } else {
            env.verify(domain, payload)
                .map_err(CustodyLifecycleError::PqcVerificationFailed)?;
        }
        Ok(env.public_key().to_wire_bytes())
    }
}

// ---------------------------------------------------------------------------
// Merkle Batch & Carton Sub-Root Tree
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerkleBranchStep {
    pub sibling: [u8; 32],
    pub sibling_is_left: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerkleProof {
    pub leaf_or_subroot: [u8; 32],
    pub steps: Vec<MerkleBranchStep>,
    pub root: [u8; 32],
}

pub fn merkle_item_leaf(c_i: &[u8; 32], genesis_pk_0: &[u8]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(DOMAIN_MERKLE_LEAF.len() + 36 + genesis_pk_0.len());
    buf.extend_from_slice(DOMAIN_MERKLE_LEAF);
    buf.extend_from_slice(c_i);
    buf.extend_from_slice(&(genesis_pk_0.len() as u32).to_le_bytes());
    buf.extend_from_slice(genesis_pk_0);
    compute_entry_digest32(&buf)
}

fn merkle_parent_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; DOMAIN_MERKLE_NODE.len() + 64];
    let dlen = DOMAIN_MERKLE_NODE.len();
    buf[..dlen].copy_from_slice(DOMAIN_MERKLE_NODE);
    buf[dlen..dlen + 32].copy_from_slice(left);
    buf[dlen + 32..dlen + 64].copy_from_slice(right);
    compute_entry_digest32(&buf)
}

pub fn build_merkle_root_and_proof(
    leaves: &[[u8; 32]],
    target_index: usize,
) -> Result<MerkleProof, CustodyLifecycleError> {
    if leaves.is_empty() || target_index >= leaves.len() {
        return Err(CustodyLifecycleError::MerkleVerificationFailed(
            "empty Merkle tree or out-of-range index".to_string(),
        ));
    }
    let leaf = leaves[target_index];
    let mut level: Vec<[u8; 32]> = leaves.to_vec();
    let mut idx = target_index;
    let mut steps = Vec::new();

    while level.len() > 1 {
        if level.len() % 2 == 1 {
            let last = *level.last().expect("non-empty level");
            level.push(last);
        }
        let sibling_is_left = idx % 2 == 1;
        let sibling_idx = if sibling_is_left { idx - 1 } else { idx + 1 };
        steps.push(MerkleBranchStep {
            sibling: level[sibling_idx],
            sibling_is_left,
        });

        let mut next = Vec::with_capacity(level.len() / 2);
        let (pairs, _) = level.as_chunks::<2>();
        for pair in pairs {
            next.push(merkle_parent_node(&pair[0], &pair[1]));
        }
        level = next;
        idx /= 2;
    }

    Ok(MerkleProof {
        leaf_or_subroot: leaf,
        steps,
        root: level[0],
    })
}

pub fn verify_merkle_proof(proof: &MerkleProof) -> bool {
    let mut acc = proof.leaf_or_subroot;
    for step in &proof.steps {
        acc = if step.sibling_is_left {
            merkle_parent_node(&step.sibling, &acc)
        } else {
            merkle_parent_node(&acc, &step.sibling)
        };
    }
    ct_eq_32(&acc, &proof.root)
}

/// Complete inclusion proof tying item `L_i = H(c_i || pk_0)` -> `R_carton` -> `R_batch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchInclusionProof {
    pub item_to_carton: MerkleProof,
    pub carton_to_batch: MerkleProof,
    pub manufacturer_did: String,
    pub manufacturer_pk: Vec<u8>,
    pub batch_root_signature: Vec<u8>,
}

// ---------------------------------------------------------------------------
// 6-Stage Custody State Machine Types & Credentials
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CustodyStage {
    Dormant,
    InTransit,
    RetailStock,
    Active,
    RetailReSealEscrow,
    Rebound,
    BearerClaimable,
}

impl CustodyStage {
    pub const fn n3_token(self) -> &'static str {
        match self {
            Self::Dormant => "custody:Dormant",
            Self::InTransit => "custody:InTransit",
            Self::RetailStock => "custody:RetailStock",
            Self::Active => "custody:Active",
            Self::RetailReSealEscrow => "custody:RetailReSealEscrow",
            Self::Rebound => "custody:Active",
            Self::BearerClaimable => "custody:BearerClaimable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UntpTraceabilityDelegation {
    pub event_id: String,
    pub batch_merkle_root: [u8; 32],
    pub carton_sub_roots: Vec<[u8; 32]>,
    pub delegator_did: String,
    pub delegate_did: String,
    pub untp_event_uri: String,
    pub timestamp_unix: u64,
    pub delegation_proof: Vec<u8>,
}

/// Stage 4 POS checkout payload (**Checkout Privacy Airlock**).
///
/// Deliberately contains NO `PhysicalAnchorSpec`, NO `anchor_bytes`, NO `item_salt`,
/// and NO `sk_0_seed` — POS sees and signs ONLY the blinded outer commitment `c_i` and `R_carton`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PosCheckoutRequest {
    pub receipt_id: String,
    pub sale_commitment_c_i: [u8; 32],
    pub carton_sub_root: [u8; 32],
    pub carton_id: String,
    pub pos_did: String,
    pub untp_passport_uri: String,
    pub purchased_at_unix: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseReceiptCredential {
    pub receipt_id: String,
    pub sale_commitment_c_i: [u8; 32],
    pub carton_sub_root: [u8; 32],
    pub pos_did: String,
    pub pos_pk: Vec<u8>,
    pub untp_passport_uri: String,
    pub issued_at_unix: u64,
    pub pos_signature: Vec<u8>,
}

/// Stage 5 buyer-co-signed return relinquishment (`Active -> RetailReSealEscrow`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustodyRelinquish {
    pub relinquish_id: String,
    pub item_id: String,
    pub buyer_did: String,
    pub buyer_pk_1: Vec<u8>,
    pub retailer_did: String,
    pub old_commitment_c_i: [u8; 32],
    pub replacement_commitment_c_i: [u8; 32],
    pub replacement_genesis_pk_0: Vec<u8>,
    pub relinquished_at_unix: u64,
    pub buyer_signature: Vec<u8>,
    pub retailer_countersignature: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CustodyTransferTarget {
    PeerRecipient {
        recipient_did: String,
        recipient_pk_2: Vec<u8>,
    },
    OpShopBearerClaimable {
        bearer_claim_commitment: [u8; 32],
    },
}

/// Stage 6 P2P resale/gift or `BearerClaimable` op-shop release credential.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustodyTransferCredential {
    pub transfer_id: String,
    pub item_id: String,
    pub from_did: String,
    pub from_pk: Vec<u8>,
    pub target: CustodyTransferTarget,
    pub prior_endpoints_wiped: bool,
    pub transferred_at_unix: u64,
    pub owner_signature: Vec<u8>,
}

/// Authoritative custody state record tracked per physical artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustodyRecord {
    pub item_id: String,
    pub anchor_digest_hex: String,
    pub shard_id: u16,
    pub stage: CustodyStage,
    pub manufacturer_did: String,
    pub manufacturer_pk: Vec<u8>,
    pub wholesale_did: Option<String>,
    pub retailer_did: Option<String>,
    pub batch_merkle_root: [u8; 32],
    pub carton_sub_root: [u8; 32],
    pub carton_id: String,
    pub sale_commitment_c_i: [u8; 32],
    pub genesis_pk_0: Vec<u8>,
    pub custodian_did: Option<String>,
    pub active_custodian_pk: Option<Vec<u8>>,
    pub payment_endpoints: Vec<String>,
    pub ar_endpoints: Vec<String>,
    pub bearer_claim_commitment: Option<[u8; 32]>,
    pub nquin_history: Vec<NQuin48>,
}

/// Input specification for minting one item inside a manufacturing carton.
pub struct MintItemInput {
    pub item_id: String,
    pub anchor: PhysicalAnchorSpec,
    pub item_salt: [u8; 32],
    pub sk_0_seed: [u8; 32],
}

/// Minted carton specification returned at Stage 1 (`Dormant`).
pub struct MintedCartonBundle {
    pub carton_id: String,
    pub carton_sub_root: [u8; 32],
    pub item_leaves: Vec<[u8; 32]>,
    pub sealed_qr_seeds: Vec<SealedRetailQrSeed>,
}

/// Registry enforcing the 6-stage custody FSM and `O(1)` stolen-carton revocation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustodyLifecycleRegistry {
    records: BTreeMap<String, CustodyRecord>,
    revoked_carton_roots: HashSet<[u8; 32]>,
    pub batch_root_signatures: BTreeMap<[u8; 32], (String, Vec<u8>, Vec<u8>)>,
    pub untp_delegations: Vec<UntpTraceabilityDelegation>,
}

impl CustodyLifecycleRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_record(&self, item_id: &str) -> Option<&CustodyRecord> {
        self.records.get(item_id)
    }

    /// `O(1)` amortized lookup in `HashSet<[u8; 32]>` for stolen/compromised carton sub-roots.
    pub fn is_carton_revoked(&self, carton_sub_root: &[u8; 32]) -> bool {
        self.revoked_carton_roots.contains(carton_sub_root)
    }

    /// Stage 2/3 `O(1)` stolen carton sub-root revocation.
    pub fn revoke_stolen_carton_root(&mut self, carton_sub_root: [u8; 32]) {
        self.revoked_carton_roots.insert(carton_sub_root);
    }

    /// Stage 1 Minting (`Dormant`):
    /// Mints items across one or more cartons, derives `c_i` & `pk_0`, constructs `R_carton` -> `R_batch`,
    /// signs `R_batch` via `manufacturer_did`, and returns sealed `32B` `sk_0_seed` QR payloads.
    pub fn stage1_mint_batch(
        &mut self,
        manufacturer_did: &str,
        cartons_input: Vec<(String, Vec<MintItemInput>)>,
        epoch_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<([u8; 32], Vec<MintedCartonBundle>), CustodyLifecycleError> {
        validate_did_qi(manufacturer_did)?;
        if cartons_input.is_empty() {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "batch must contain at least one carton".to_string(),
            ));
        }

        let mfg_pk = pqc.derive_did_public_key(manufacturer_did)?;
        let mut carton_sub_roots = Vec::with_capacity(cartons_input.len());
        let mut staged_bundles = Vec::with_capacity(cartons_input.len());
        let mut staged_records = Vec::new();

        for (carton_id, items) in cartons_input {
            if carton_id.trim().is_empty() || items.is_empty() {
                return Err(CustodyLifecycleError::MerkleVerificationFailed(
                    "carton_id and items must be non-empty".to_string(),
                ));
            }
            let mut leaves = Vec::with_capacity(items.len());
            let mut seeds = Vec::with_capacity(items.len());
            let mut carton_records = Vec::with_capacity(items.len());

            for mut item in items {
                let _seed_guard = Seed32ZeroizeGuard(&mut item.sk_0_seed);
                let _salt_guard = Seed32ZeroizeGuard(&mut item.item_salt);

                if item.item_id.trim().is_empty() {
                    return Err(CustodyLifecycleError::InvalidPhysicalAnchor(
                        "item_id cannot be empty".to_string(),
                    ));
                }
                if self.records.contains_key(&item.item_id) {
                    return Err(CustodyLifecycleError::RecordAlreadyExists(item.item_id));
                }

                let anchor_bytes = item.anchor.to_canonical_bytes()?;
                let c_i = pqc.commit_anchor(&anchor_bytes, _salt_guard.0)?;
                let pk_0 = pqc.derive_genesis_public_key(_seed_guard.0)?;
                let leaf = merkle_item_leaf(&c_i, &pk_0);
                let sealed_qr = SealedRetailQrSeed::from_seed(*_seed_guard.0)?;

                leaves.push(leaf);
                seeds.push(sealed_qr);
                carton_records.push((
                    item.item_id,
                    item.anchor.canonical_digest_hex()?,
                    item.anchor.shard_id(),
                    c_i,
                    pk_0,
                ));
            }

            let carton_proof = build_merkle_root_and_proof(&leaves, 0)?;
            let r_carton = carton_proof.root;
            carton_sub_roots.push(r_carton);
            staged_bundles.push((carton_id.clone(), r_carton, leaves, seeds, carton_records));
        }

        let batch_proof = build_merkle_root_and_proof(&carton_sub_roots, 0)?;
        let r_batch = batch_proof.root;
        let batch_sig = pqc.sign_did_proof(manufacturer_did, QECP_DOMAIN_BATCH_ROOT, &r_batch)?;
        self.batch_root_signatures
            .insert(r_batch, (manufacturer_did.to_string(), mfg_pk.clone(), batch_sig));

        let mut output_bundles = Vec::with_capacity(staged_bundles.len());
        for (carton_id, r_carton, leaves, seeds, carton_records) in staged_bundles {
            for (item_id, anchor_digest_hex, shard_id, c_i, pk_0) in carton_records {
                let nquin = NQuin48::new(
                    q_hash_u64(&item_id),
                    q_hash_u64("custody:custodyState"),
                    q_hash_u64(CustodyStage::Dormant.n3_token()),
                    q_hash_u64(&hex_encode(&c_i)),
                    epoch_unix,
                );
                staged_records.push(CustodyRecord {
                    item_id,
                    anchor_digest_hex,
                    shard_id,
                    stage: CustodyStage::Dormant,
                    manufacturer_did: manufacturer_did.to_string(),
                    manufacturer_pk: mfg_pk.clone(),
                    wholesale_did: None,
                    retailer_did: None,
                    batch_merkle_root: r_batch,
                    carton_sub_root: r_carton,
                    carton_id: carton_id.clone(),
                    sale_commitment_c_i: c_i,
                    genesis_pk_0: pk_0,
                    custodian_did: None,
                    active_custodian_pk: None,
                    payment_endpoints: Vec::new(),
                    ar_endpoints: Vec::new(),
                    bearer_claim_commitment: None,
                    nquin_history: vec![nquin],
                });
            }
            output_bundles.push(MintedCartonBundle {
                carton_id,
                carton_sub_root: r_carton,
                item_leaves: leaves,
                sealed_qr_seeds: seeds,
            });
        }

        for rec in staged_records {
            self.records.insert(rec.item_id.clone(), rec);
        }

        Ok((r_batch, output_bundles))
    }

    /// Build a full Stage 1..4 [`BatchInclusionProof`] for an item given its batch & carton leaves.
    pub fn build_batch_inclusion_proof(
        &self,
        item_leaves: &[[u8; 32]],
        item_index: usize,
        carton_sub_roots: &[[u8; 32]],
        carton_index: usize,
    ) -> Result<BatchInclusionProof, CustodyLifecycleError> {
        let item_to_carton = build_merkle_root_and_proof(item_leaves, item_index)?;
        let carton_to_batch = build_merkle_root_and_proof(carton_sub_roots, carton_index)?;
        if !ct_eq_32(&item_to_carton.root, &carton_to_batch.leaf_or_subroot) {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "item carton root does not match carton entry in batch".to_string(),
            ));
        }
        let (mfg_did, mfg_pk, batch_sig) = self
            .batch_root_signatures
            .get(&carton_to_batch.root)
            .ok_or_else(|| {
                CustodyLifecycleError::MerkleVerificationFailed(
                    "missing manufacturer QECP signature for batch_merkle_root".to_string(),
                )
            })?;
        Ok(BatchInclusionProof {
            item_to_carton,
            carton_to_batch,
            manufacturer_did: mfg_did.clone(),
            manufacturer_pk: mfg_pk.clone(),
            batch_root_signature: batch_sig.clone(),
        })
    }

    /// Stage 2 Wholesale (`Dormant -> InTransit`):
    /// Delegates `R_batch` and authorized `carton_sub_roots` via a QECP-signed UNTP Traceability Event.
    #[allow(clippy::too_many_arguments)]
    pub fn stage2_delegate_wholesale_batch(
        &mut self,
        batch_merkle_root: [u8; 32],
        carton_sub_roots: Vec<[u8; 32]>,
        manufacturer_did: &str,
        wholesaler_did: &str,
        untp_event_uri: &str,
        event_id: &str,
        epoch_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<UntpTraceabilityDelegation, CustodyLifecycleError> {
        validate_did_qi(manufacturer_did)?;
        validate_did_qi(wholesaler_did)?;
        if untp_event_uri.trim().is_empty() || event_id.trim().is_empty() {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "UNTP delegation requires non-empty event_id and untp_event_uri".to_string(),
            ));
        }
        for r_carton in &carton_sub_roots {
            if self.is_carton_revoked(r_carton) {
                return Err(CustodyLifecycleError::CartonRevoked(hex_encode(r_carton)));
            }
        }
        let payload = encode_untp_delegation_payload(
            event_id,
            &batch_merkle_root,
            &carton_sub_roots,
            manufacturer_did,
            wholesaler_did,
            untp_event_uri,
            epoch_unix,
        );
        let proof = pqc.sign_did_proof(manufacturer_did, QECP_DOMAIN_UNTP_DELEGATION, &payload)?;

        let mut matched = 0usize;
        for rec in self.records.values_mut() {
            if ct_eq_32(&rec.batch_merkle_root, &batch_merkle_root)
                && carton_sub_roots.iter().any(|r| ct_eq_32(r, &rec.carton_sub_root))
            {
                if rec.manufacturer_did != manufacturer_did {
                    return Err(CustodyLifecycleError::UnauthorizedCustodian);
                }
                if rec.stage != CustodyStage::Dormant {
                    return Err(CustodyLifecycleError::InvalidStageTransition {
                        expected: "Dormant",
                        actual: rec.stage,
                    });
                }
                rec.stage = CustodyStage::InTransit;
                rec.wholesale_did = Some(wholesaler_did.to_string());
                rec.nquin_history.push(NQuin48::new(
                    q_hash_u64(&rec.item_id),
                    q_hash_u64("custody:custodyState"),
                    q_hash_u64(CustodyStage::InTransit.n3_token()),
                    q_hash_u64(wholesaler_did),
                    epoch_unix,
                ));
                matched += 1;
            }
        }
        if matched == 0 {
            return Err(CustodyLifecycleError::RecordNotFound(hex_encode(
                &batch_merkle_root,
            )));
        }

        let event = UntpTraceabilityDelegation {
            event_id: event_id.to_string(),
            batch_merkle_root,
            carton_sub_roots,
            delegator_did: manufacturer_did.to_string(),
            delegate_did: wholesaler_did.to_string(),
            untp_event_uri: untp_event_uri.to_string(),
            timestamp_unix: epoch_unix,
            delegation_proof: proof,
        };
        self.untp_delegations.push(event.clone());
        Ok(event)
    }

    /// Stage 3 Retail Stock (`InTransit -> RetailStock`):
    /// Wholesale delegates a non-revoked `carton_sub_root` to a retailer (`O(1)` stolen-carton check).
    #[allow(clippy::too_many_arguments)]
    pub fn stage3_delegate_retail_carton(
        &mut self,
        carton_sub_root: [u8; 32],
        wholesaler_did: &str,
        retailer_did: &str,
        untp_event_uri: &str,
        event_id: &str,
        epoch_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<UntpTraceabilityDelegation, CustodyLifecycleError> {
        validate_did_qi(wholesaler_did)?;
        validate_did_qi(retailer_did)?;
        if self.is_carton_revoked(&carton_sub_root) {
            return Err(CustodyLifecycleError::CartonRevoked(hex_encode(
                &carton_sub_root,
            )));
        }

        let mut batch_root_opt = None;
        for rec in self.records.values() {
            if ct_eq_32(&rec.carton_sub_root, &carton_sub_root) {
                if rec.wholesale_did.as_deref() != Some(wholesaler_did) {
                    return Err(CustodyLifecycleError::UnauthorizedCustodian);
                }
                if rec.stage != CustodyStage::InTransit {
                    return Err(CustodyLifecycleError::InvalidStageTransition {
                        expected: "InTransit",
                        actual: rec.stage,
                    });
                }
                batch_root_opt = Some(rec.batch_merkle_root);
            }
        }
        let batch_merkle_root = batch_root_opt
            .ok_or_else(|| CustodyLifecycleError::RecordNotFound(hex_encode(&carton_sub_root)))?;

        let payload = encode_untp_delegation_payload(
            event_id,
            &batch_merkle_root,
            &[carton_sub_root],
            wholesaler_did,
            retailer_did,
            untp_event_uri,
            epoch_unix,
        );
        let proof = pqc.sign_did_proof(wholesaler_did, QECP_DOMAIN_UNTP_DELEGATION, &payload)?;

        for rec in self.records.values_mut() {
            if ct_eq_32(&rec.carton_sub_root, &carton_sub_root) {
                rec.stage = CustodyStage::RetailStock;
                rec.retailer_did = Some(retailer_did.to_string());
                rec.nquin_history.push(NQuin48::new(
                    q_hash_u64(&rec.item_id),
                    q_hash_u64("custody:custodyState"),
                    q_hash_u64(CustodyStage::RetailStock.n3_token()),
                    q_hash_u64(retailer_did),
                    epoch_unix,
                ));
            }
        }

        let event = UntpTraceabilityDelegation {
            event_id: event_id.to_string(),
            batch_merkle_root,
            carton_sub_roots: vec![carton_sub_root],
            delegator_did: wholesaler_did.to_string(),
            delegate_did: retailer_did.to_string(),
            untp_event_uri: untp_event_uri.to_string(),
            timestamp_unix: epoch_unix,
            delegation_proof: proof,
        };
        self.untp_delegations.push(event.clone());
        Ok(event)
    }

    /// Stage 4a POS Purchase Credential (**Checkout Privacy Airlock**):
    /// POS signs `PurchaseReceiptCredential` over blinded `c_i` and `R_carton` ONLY.
    /// POS never sees raw `Anchor_i` or `item_salt` and cannot link `c_i` to street `Anchor_i`.
    pub fn stage4_issue_pos_purchase_credential(
        &self,
        req: &PosCheckoutRequest,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<PurchaseReceiptCredential, CustodyLifecycleError> {
        validate_did_qi(&req.pos_did)?;
        if req.receipt_id.trim().is_empty()
            || req.carton_id.trim().is_empty()
            || req.untp_passport_uri.trim().is_empty()
        {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "POS checkout requires non-empty receipt_id, carton_id, and untp_passport_uri"
                    .to_string(),
            ));
        }
        if req.sale_commitment_c_i == [0u8; 32] {
            return Err(CustodyLifecycleError::CommitmentMismatch);
        }
        if self.is_carton_revoked(&req.carton_sub_root) {
            return Err(CustodyLifecycleError::CartonRevoked(hex_encode(
                &req.carton_sub_root,
            )));
        }

        let pos_pk = pqc.derive_did_public_key(&req.pos_did)?;
        let payload = encode_pos_receipt_payload(
            &req.receipt_id,
            &req.sale_commitment_c_i,
            &req.carton_sub_root,
            &req.pos_did,
            &req.untp_passport_uri,
            req.purchased_at_unix,
        );
        let pos_signature = pqc.sign_did_proof(&req.pos_did, QECP_DOMAIN_POS_RECEIPT, &payload)?;

        Ok(PurchaseReceiptCredential {
            receipt_id: req.receipt_id.clone(),
            sale_commitment_c_i: req.sale_commitment_c_i,
            carton_sub_root: req.carton_sub_root,
            pos_did: req.pos_did.clone(),
            pos_pk,
            untp_passport_uri: req.untp_passport_uri.clone(),
            issued_at_unix: req.purchased_at_unix,
            pos_signature,
        })
    }

    /// Stage 4b Consumer Claim (`RetailStock -> Active`):
    /// Buyer presents unwrapped `sk_0_seed`, physical `anchor`, `item_salt`, POS `PurchaseReceiptCredential`,
    /// and `BatchInclusionProof`. Rotates genesis key `pk_0` to local `did:qi` vault key `pk_1`
    /// and ALWAYS volatile-zeroizes `sk_0_seed` & `item_salt` before returning!
    #[allow(clippy::too_many_arguments)]
    pub fn stage4_claim_to_active_vault(
        &mut self,
        item_id: &str,
        buyer_did: &str,
        anchor: &PhysicalAnchorSpec,
        item_salt: &mut [u8; 32],
        sk_0_seed: &mut [u8; 32],
        purchase_receipt: &PurchaseReceiptCredential,
        inclusion_proof: &BatchInclusionProof,
        claim_epoch_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(), CustodyLifecycleError> {
        let _seed_guard = Seed32ZeroizeGuard(sk_0_seed);
        let _salt_guard = Seed32ZeroizeGuard(item_salt);

        validate_did_qi(buyer_did)?;
        let anchor_bytes = anchor.to_canonical_bytes()?;
        let computed_c_i = pqc.commit_anchor(&anchor_bytes, _salt_guard.0)?;

        // Check stolen carton O(1) before accepting claim.
        if self.is_carton_revoked(&purchase_receipt.carton_sub_root) {
            return Err(CustodyLifecycleError::CartonRevoked(hex_encode(
                &purchase_receipt.carton_sub_root,
            )));
        }

        // Verify POS receipt over blinded `c_i` only.
        if !ct_eq_32(&computed_c_i, &purchase_receipt.sale_commitment_c_i) {
            return Err(CustodyLifecycleError::CommitmentMismatch);
        }
        let pos_payload = encode_pos_receipt_payload(
            &purchase_receipt.receipt_id,
            &purchase_receipt.sale_commitment_c_i,
            &purchase_receipt.carton_sub_root,
            &purchase_receipt.pos_did,
            &purchase_receipt.untp_passport_uri,
            purchase_receipt.issued_at_unix,
        );
        pqc.verify_did_proof(
            &purchase_receipt.pos_did,
            Some(&purchase_receipt.pos_pk),
            QECP_DOMAIN_POS_RECEIPT,
            &pos_payload,
            &purchase_receipt.pos_signature,
        )?;

        let rec = self
            .records
            .get(item_id)
            .ok_or_else(|| CustodyLifecycleError::RecordNotFound(item_id.to_string()))?;

        if rec.stage != CustodyStage::RetailStock {
            return Err(CustodyLifecycleError::InvalidStageTransition {
                expected: "RetailStock",
                actual: rec.stage,
            });
        }
        if self.is_carton_revoked(&rec.carton_sub_root) {
            return Err(CustodyLifecycleError::CartonRevoked(hex_encode(
                &rec.carton_sub_root,
            )));
        }
        if !ct_eq_32(&rec.sale_commitment_c_i, &computed_c_i) {
            return Err(CustodyLifecycleError::CommitmentMismatch);
        }
        if !ct_eq_32(&rec.carton_sub_root, &purchase_receipt.carton_sub_root) {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "receipt carton_sub_root mismatch".to_string(),
            ));
        }

        let pk_0 = pqc.derive_genesis_public_key(_seed_guard.0)?;
        if !ct_eq_slice(&pk_0, &rec.genesis_pk_0) {
            return Err(CustodyLifecycleError::GenesisKeyMismatch);
        }

        // Verify Merkle inclusion: L_i -> R_carton -> R_batch + manufacturer signature on R_batch.
        let expected_leaf = merkle_item_leaf(&computed_c_i, &pk_0);
        if !ct_eq_32(&expected_leaf, &inclusion_proof.item_to_carton.leaf_or_subroot) {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "item leaf does not match c_i || pk_0".to_string(),
            ));
        }
        if !verify_merkle_proof(&inclusion_proof.item_to_carton)
            || !ct_eq_32(&inclusion_proof.item_to_carton.root, &rec.carton_sub_root)
        {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "item-to-carton Merkle branch invalid".to_string(),
            ));
        }
        if !ct_eq_32(
            &inclusion_proof.carton_to_batch.leaf_or_subroot,
            &rec.carton_sub_root,
        ) || !verify_merkle_proof(&inclusion_proof.carton_to_batch)
            || !ct_eq_32(&inclusion_proof.carton_to_batch.root, &rec.batch_merkle_root)
        {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "carton-to-batch Merkle branch invalid".to_string(),
            ));
        }
        if inclusion_proof.manufacturer_did != rec.manufacturer_did
            || !ct_eq_slice(&inclusion_proof.manufacturer_pk, &rec.manufacturer_pk)
        {
            return Err(CustodyLifecycleError::MerkleVerificationFailed(
                "manufacturer identity mismatch on batch root".to_string(),
            ));
        }
        pqc.verify_did_proof(
            &inclusion_proof.manufacturer_did,
            Some(&inclusion_proof.manufacturer_pk),
            QECP_DOMAIN_BATCH_ROOT,
            &rec.batch_merkle_root,
            &inclusion_proof.batch_root_signature,
        )?;

        // Rotate genesis key `pk_0` -> local vault `pk_1` with genesis signature + buyer co-signature.
        let pk_1 = pqc.derive_did_public_key(buyer_did)?;
        let rotation_payload = encode_key_rotation_payload(
            item_id,
            &computed_c_i,
            &pk_0,
            buyer_did,
            &pk_1,
            claim_epoch_unix,
        );
        let genesis_rot_sig = pqc.sign_with_genesis_seed(
            _seed_guard.0,
            buyer_did,
            QECP_DOMAIN_GENESIS_ROTATE,
            &rotation_payload,
        )?;
        pqc.verify_genesis_signature(
            &pk_0,
            buyer_did,
            QECP_DOMAIN_GENESIS_ROTATE,
            &rotation_payload,
            &genesis_rot_sig,
        )?;
        let buyer_accept_sig =
            pqc.sign_did_proof(buyer_did, QECP_DOMAIN_BUYER_CLAIM, &rotation_payload)?;
        pqc.verify_did_proof(
            buyer_did,
            Some(&pk_1),
            QECP_DOMAIN_BUYER_CLAIM,
            &rotation_payload,
            &buyer_accept_sig,
        )?;

        let rec_mut = self.records.get_mut(item_id).expect("verified record");
        rec_mut.stage = CustodyStage::Active;
        rec_mut.custodian_did = Some(buyer_did.to_string());
        rec_mut.active_custodian_pk = Some(pk_1);
        rec_mut.payment_endpoints = vec![format!("pay://{buyer_did}/{item_id}")];
        rec_mut.ar_endpoints = vec![format!("ar://{buyer_did}/aura/{item_id}")];
        rec_mut.nquin_history.push(NQuin48::new(
            q_hash_u64(item_id),
            q_hash_u64("custody:custodyState"),
            q_hash_u64(CustodyStage::Active.n3_token()),
            q_hash_u64(buyer_did),
            claim_epoch_unix,
        ));
        Ok(())
    }

    /// Stage 5a Retail Return (`Active -> RetailReSealEscrow`):
    /// Requires BOTH a valid buyer-signed + retailer-co-signed [`CustodyRelinquish`]
    /// AND a fresh replacement sealed seed `sk_0_seed'` (`replacement_pk_0 != old_genesis_pk_0`),
    /// preventing buy-claim-return shelf hijacking. Always volatile-zeroizes `replacement_sk_0_seed`.
    pub fn stage5_initiate_retail_return(
        &mut self,
        item_id: &str,
        relinquish: &CustodyRelinquish,
        anchor: &PhysicalAnchorSpec,
        replacement_salt: &mut [u8; 32],
        replacement_sk_0_seed: &mut [u8; 32],
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<SealedRetailQrSeed, CustodyLifecycleError> {
        let _new_seed_guard = Seed32ZeroizeGuard(replacement_sk_0_seed);
        let _new_salt_guard = Seed32ZeroizeGuard(replacement_salt);

        validate_did_qi(&relinquish.buyer_did)?;
        validate_did_qi(&relinquish.retailer_did)?;

        let rec = self
            .records
            .get(item_id)
            .ok_or_else(|| CustodyLifecycleError::RecordNotFound(item_id.to_string()))?;

        if rec.stage != CustodyStage::Active {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(format!(
                "return only allowed from Active custody, current stage is {:?}",
                rec.stage
            )));
        }
        if rec.custodian_did.as_deref() != Some(relinquish.buyer_did.as_str()) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "relinquish buyer_did does not match active custodian".to_string(),
            ));
        }
        let Some(active_pk) = rec.active_custodian_pk.as_deref() else {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "missing active custodian pk_1".to_string(),
            ));
        };
        if !ct_eq_slice(active_pk, &relinquish.buyer_pk_1) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "relinquish buyer_pk_1 does not match active pk_1".to_string(),
            ));
        }
        if rec.retailer_did.as_deref() != Some(relinquish.retailer_did.as_str()) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "retailer_did mismatch on return escrow".to_string(),
            ));
        }
        if !ct_eq_32(&rec.sale_commitment_c_i, &relinquish.old_commitment_c_i) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "old_commitment_c_i mismatch".to_string(),
            ));
        }

        let anchor_bytes = anchor.to_canonical_bytes()?;
        let new_c_i = pqc.commit_anchor(&anchor_bytes, _new_salt_guard.0)?;
        if ct_eq_32(&new_c_i, &rec.sale_commitment_c_i) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "replacement commitment c_i' must rotate from old commitment".to_string(),
            ));
        }
        if !ct_eq_32(&new_c_i, &relinquish.replacement_commitment_c_i) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "CustodyRelinquish replacement_commitment_c_i mismatch".to_string(),
            ));
        }

        let new_pk_0 = pqc.derive_genesis_public_key(_new_seed_guard.0)?;
        if ct_eq_slice(&new_pk_0, &rec.genesis_pk_0) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "replacement sealed seed sk_0_seed' must be distinct from prior seed".to_string(),
            ));
        }
        if !ct_eq_slice(&new_pk_0, &relinquish.replacement_genesis_pk_0) {
            return Err(CustodyLifecycleError::ReturnHijackBlocked(
                "CustodyRelinquish replacement_genesis_pk_0 mismatch".to_string(),
            ));
        }

        let payload = encode_relinquish_payload(relinquish);
        pqc.verify_did_proof(
            &relinquish.buyer_did,
            Some(active_pk),
            QECP_DOMAIN_CUSTODY_RELINQUISH,
            &payload,
            &relinquish.buyer_signature,
        )
        .map_err(|e| {
            CustodyLifecycleError::ReturnHijackBlocked(format!(
                "missing/invalid buyer CustodyRelinquish signature: {e}"
            ))
        })?;
        pqc.verify_did_proof(
            &relinquish.retailer_did,
            None,
            QECP_DOMAIN_CUSTODY_RELINQUISH,
            &payload,
            &relinquish.retailer_countersignature,
        )
        .map_err(|e| {
            CustodyLifecycleError::ReturnHijackBlocked(format!(
                "missing/invalid retailer CustodyRelinquish countersignature: {e}"
            ))
        })?;

        let new_sealed_qr = SealedRetailQrSeed::from_seed(*_new_seed_guard.0)?;
        let rec_mut = self.records.get_mut(item_id).expect("verified record");
        rec_mut.stage = CustodyStage::RetailReSealEscrow;
        rec_mut.custodian_did = None;
        rec_mut.active_custodian_pk = None;
        rec_mut.payment_endpoints.clear();
        rec_mut.ar_endpoints.clear();
        rec_mut.sale_commitment_c_i = new_c_i;
        rec_mut.genesis_pk_0 = new_pk_0;
        rec_mut.nquin_history.push(NQuin48::new(
            q_hash_u64(item_id),
            q_hash_u64("custody:custodyState"),
            q_hash_u64(CustodyStage::RetailReSealEscrow.n3_token()),
            q_hash_u64(&hex_encode(&new_c_i)),
            relinquish.relinquished_at_unix,
        ));

        Ok(new_sealed_qr)
    }

    /// Stage 5b Complete Re-Seal (`RetailReSealEscrow -> RetailStock`):
    /// Binds the re-sealed item to a new carton sub-root `R_carton'` / batch root `R_batch'`
    /// after physical replacement of the tamper-evident `sk_0_seed'` QR package.
    #[allow(clippy::too_many_arguments)]
    pub fn stage5_complete_reseal_to_retail_stock(
        &mut self,
        item_id: &str,
        retailer_did: &str,
        new_batch_merkle_root: [u8; 32],
        new_carton_sub_root: [u8; 32],
        new_batch_root_signature: Vec<u8>,
        epoch_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(), CustodyLifecycleError> {
        validate_did_qi(retailer_did)?;
        if self.is_carton_revoked(&new_carton_sub_root) {
            return Err(CustodyLifecycleError::CartonRevoked(hex_encode(
                &new_carton_sub_root,
            )));
        }
        let rec = self
            .records
            .get(item_id)
            .ok_or_else(|| CustodyLifecycleError::RecordNotFound(item_id.to_string()))?;
        if rec.stage != CustodyStage::RetailReSealEscrow {
            return Err(CustodyLifecycleError::InvalidStageTransition {
                expected: "RetailReSealEscrow",
                actual: rec.stage,
            });
        }
        if rec.retailer_did.as_deref() != Some(retailer_did) {
            return Err(CustodyLifecycleError::UnauthorizedCustodian);
        }
        let retailer_pk = pqc.verify_did_proof(
            retailer_did,
            None,
            QECP_DOMAIN_RESEAL_ATTEST,
            &new_batch_merkle_root,
            &new_batch_root_signature,
        )?;
        self.batch_root_signatures.insert(
            new_batch_merkle_root,
            (
                retailer_did.to_string(),
                retailer_pk.clone(),
                new_batch_root_signature,
            ),
        );

        let rec_mut = self.records.get_mut(item_id).expect("verified record");
        rec_mut.stage = CustodyStage::RetailStock;
        rec_mut.manufacturer_did = retailer_did.to_string();
        rec_mut.manufacturer_pk = retailer_pk;
        rec_mut.batch_merkle_root = new_batch_merkle_root;
        rec_mut.carton_sub_root = new_carton_sub_root;
        rec_mut.nquin_history.push(NQuin48::new(
            q_hash_u64(item_id),
            q_hash_u64("custody:custodyState"),
            q_hash_u64(CustodyStage::RetailStock.n3_token()),
            q_hash_u64(retailer_did),
            epoch_unix,
        ));
        Ok(())
    }

    /// Stage 6a Resale / Gift / Op-Shop Release (`Active | Rebound -> Rebound | BearerClaimable`):
    /// Owner `pk_1` signs [`CustodyTransferCredential`], wiping all prior owner payment & AR endpoints.
    pub fn stage6_transfer_or_release(
        &mut self,
        transfer: &CustodyTransferCredential,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(), CustodyLifecycleError> {
        validate_did_qi(&transfer.from_did)?;
        if !transfer.prior_endpoints_wiped {
            return Err(CustodyLifecycleError::PriorEndpointsNotWiped);
        }
        let rec = self
            .records
            .get(&transfer.item_id)
            .ok_or_else(|| CustodyLifecycleError::RecordNotFound(transfer.item_id.clone()))?;

        if !matches!(rec.stage, CustodyStage::Active | CustodyStage::Rebound) {
            return Err(CustodyLifecycleError::InvalidStageTransition {
                expected: "Active or Rebound",
                actual: rec.stage,
            });
        }
        if rec.custodian_did.as_deref() != Some(transfer.from_did.as_str()) {
            return Err(CustodyLifecycleError::UnauthorizedCustodian);
        }
        let Some(active_pk) = rec.active_custodian_pk.as_deref() else {
            return Err(CustodyLifecycleError::UnauthorizedCustodian);
        };
        if !ct_eq_slice(active_pk, &transfer.from_pk) {
            return Err(CustodyLifecycleError::UnauthorizedCustodian);
        }

        if let CustodyTransferTarget::PeerRecipient {
            recipient_did,
            recipient_pk_2,
        } = &transfer.target
        {
            validate_did_qi(recipient_did)?;
            if recipient_pk_2.is_empty() {
                return Err(CustodyLifecycleError::PqcVerificationFailed(
                    "recipient_pk_2 cannot be empty".to_string(),
                ));
            }
        }

        let payload = encode_transfer_payload(transfer);
        pqc.verify_did_proof(
            &transfer.from_did,
            Some(active_pk),
            QECP_DOMAIN_P2P_TRANSFER,
            &payload,
            &transfer.owner_signature,
        )?;

        let rec_mut = self
            .records
            .get_mut(&transfer.item_id)
            .expect("verified record");
        // Cleanly wipe all prior owner payment and AR endpoints before transitioning.
        rec_mut.payment_endpoints.clear();
        rec_mut.ar_endpoints.clear();

        match &transfer.target {
            CustodyTransferTarget::PeerRecipient {
                recipient_did,
                recipient_pk_2,
            } => {
                rec_mut.stage = CustodyStage::Rebound;
                rec_mut.custodian_did = Some(recipient_did.clone());
                rec_mut.active_custodian_pk = Some(recipient_pk_2.clone());
                rec_mut.bearer_claim_commitment = None;
                rec_mut.payment_endpoints =
                    vec![format!("pay://{recipient_did}/{}", rec_mut.item_id)];
                rec_mut.ar_endpoints =
                    vec![format!("ar://{recipient_did}/aura/{}", rec_mut.item_id)];
                rec_mut.nquin_history.push(NQuin48::new(
                    q_hash_u64(&rec_mut.item_id),
                    q_hash_u64("custody:custodyState"),
                    q_hash_u64(CustodyStage::Rebound.n3_token()),
                    q_hash_u64(recipient_did),
                    transfer.transferred_at_unix,
                ));
            }
            CustodyTransferTarget::OpShopBearerClaimable {
                bearer_claim_commitment,
            } => {
                if *bearer_claim_commitment == [0u8; 32] {
                    return Err(CustodyLifecycleError::InvalidSeed(
                        "bearer_claim_commitment cannot be all-zero".to_string(),
                    ));
                }
                rec_mut.stage = CustodyStage::BearerClaimable;
                rec_mut.custodian_did = None;
                rec_mut.active_custodian_pk = None;
                rec_mut.bearer_claim_commitment = Some(*bearer_claim_commitment);
                rec_mut.nquin_history.push(NQuin48::new(
                    q_hash_u64(&rec_mut.item_id),
                    q_hash_u64("custody:custodyState"),
                    q_hash_u64(CustodyStage::BearerClaimable.n3_token()),
                    q_hash_u64(&hex_encode(bearer_claim_commitment)),
                    transfer.transferred_at_unix,
                ));
            }
        }
        Ok(())
    }

    /// Stage 6b Claim an Op-Shop / `BearerClaimable` artifact (`BearerClaimable -> Rebound`),
    /// proving physical anchor possession + bearer claim secret and volatile-zeroizing the secret.
    #[allow(clippy::too_many_arguments)]
    pub fn stage6_claim_bearer_item(
        &mut self,
        item_id: &str,
        new_custodian_did: &str,
        new_custodian_pk_2: Vec<u8>,
        anchor: &PhysicalAnchorSpec,
        bearer_claim_secret: &mut [u8; 32],
        claim_signature: &[u8],
        claim_epoch_unix: u64,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<(), CustodyLifecycleError> {
        let _secret_guard = Seed32ZeroizeGuard(bearer_claim_secret);
        validate_did_qi(new_custodian_did)?;
        let anchor_bytes = anchor.to_canonical_bytes()?;
        let computed_digest = hex_encode(&compute_entry_digest32(&anchor_bytes));

        let rec = self
            .records
            .get(item_id)
            .ok_or_else(|| CustodyLifecycleError::RecordNotFound(item_id.to_string()))?;

        if rec.stage != CustodyStage::BearerClaimable {
            return Err(CustodyLifecycleError::InvalidStageTransition {
                expected: "BearerClaimable",
                actual: rec.stage,
            });
        }
        if rec.anchor_digest_hex != computed_digest {
            return Err(CustodyLifecycleError::InvalidPhysicalAnchor(
                "physical anchor does not match BearerClaimable record".to_string(),
            ));
        }
        let Some(expected_commit) = rec.bearer_claim_commitment else {
            return Err(CustodyLifecycleError::CommitmentMismatch);
        };
        let actual_commit = compute_bearer_claim_commitment(&anchor_bytes, _secret_guard.0);
        if !ct_eq_32(&expected_commit, &actual_commit) {
            return Err(CustodyLifecycleError::CommitmentMismatch);
        }

        let claim_payload = encode_bearer_claim_payload(
            item_id,
            new_custodian_did,
            &expected_commit,
            claim_epoch_unix,
        );
        pqc.verify_did_proof(
            new_custodian_did,
            Some(&new_custodian_pk_2),
            QECP_DOMAIN_BEARER_CLAIM,
            &claim_payload,
            claim_signature,
        )?;

        let rec_mut = self.records.get_mut(item_id).expect("verified record");
        rec_mut.stage = CustodyStage::Rebound;
        rec_mut.custodian_did = Some(new_custodian_did.to_string());
        rec_mut.active_custodian_pk = Some(new_custodian_pk_2);
        rec_mut.bearer_claim_commitment = None;
        rec_mut.payment_endpoints = vec![format!("pay://{new_custodian_did}/{item_id}")];
        rec_mut.ar_endpoints = vec![format!("ar://{new_custodian_did}/aura/{item_id}")];
        rec_mut.nquin_history.push(NQuin48::new(
            q_hash_u64(item_id),
            q_hash_u64("custody:custodyState"),
            q_hash_u64(CustodyStage::Rebound.n3_token()),
            q_hash_u64(new_custodian_did),
            claim_epoch_unix,
        ));
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Canonical Encoding Helpers for Signatures & Commitments
// ---------------------------------------------------------------------------

pub fn compute_bearer_claim_commitment(anchor_bytes: &[u8], secret: &[u8; 32]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(DOMAIN_BEARER_TOKEN_COMMIT.len() + 4 + anchor_bytes.len() + 32);
    buf.extend_from_slice(DOMAIN_BEARER_TOKEN_COMMIT);
    buf.extend_from_slice(&(anchor_bytes.len() as u32).to_le_bytes());
    buf.extend_from_slice(anchor_bytes);
    buf.extend_from_slice(secret);
    let out = compute_entry_digest32(&buf);
    zeroize_bytes(&mut buf);
    out
}

pub fn encode_relinquish_payload(relinquish: &CustodyRelinquish) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 + relinquish.replacement_genesis_pk_0.len());
    out.extend_from_slice(b"RELINQUISH-V1\0");
    push_len_str(&mut out, &relinquish.relinquish_id);
    push_len_str(&mut out, &relinquish.item_id);
    push_len_str(&mut out, &relinquish.buyer_did);
    push_len_bytes(&mut out, &relinquish.buyer_pk_1);
    push_len_str(&mut out, &relinquish.retailer_did);
    out.extend_from_slice(&relinquish.old_commitment_c_i);
    out.extend_from_slice(&relinquish.replacement_commitment_c_i);
    push_len_bytes(&mut out, &relinquish.replacement_genesis_pk_0);
    out.extend_from_slice(&relinquish.relinquished_at_unix.to_le_bytes());
    out
}

pub fn encode_transfer_payload(transfer: &CustodyTransferCredential) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(b"P2P-TRANSFER-V1\0");
    push_len_str(&mut out, &transfer.transfer_id);
    push_len_str(&mut out, &transfer.item_id);
    push_len_str(&mut out, &transfer.from_did);
    push_len_bytes(&mut out, &transfer.from_pk);
    match &transfer.target {
        CustodyTransferTarget::PeerRecipient {
            recipient_did,
            recipient_pk_2,
        } => {
            out.push(0x01);
            push_len_str(&mut out, recipient_did);
            push_len_bytes(&mut out, recipient_pk_2);
        }
        CustodyTransferTarget::OpShopBearerClaimable {
            bearer_claim_commitment,
        } => {
            out.push(0x02);
            out.extend_from_slice(bearer_claim_commitment);
        }
    }
    out.push(u8::from(transfer.prior_endpoints_wiped));
    out.extend_from_slice(&transfer.transferred_at_unix.to_le_bytes());
    out
}

pub fn encode_bearer_claim_payload(
    item_id: &str,
    new_custodian_did: &str,
    bearer_claim_commitment: &[u8; 32],
    claim_epoch_unix: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(b"BEARER-CLAIM-V1\0");
    push_len_str(&mut out, item_id);
    push_len_str(&mut out, new_custodian_did);
    out.extend_from_slice(bearer_claim_commitment);
    out.extend_from_slice(&claim_epoch_unix.to_le_bytes());
    out
}

fn encode_untp_delegation_payload(
    event_id: &str,
    batch_merkle_root: &[u8; 32],
    carton_sub_roots: &[[u8; 32]],
    delegator_did: &str,
    delegate_did: &str,
    untp_event_uri: &str,
    timestamp_unix: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 + carton_sub_roots.len() * 32);
    out.extend_from_slice(b"UNTP-DELEGATION-V1\0");
    push_len_str(&mut out, event_id);
    out.extend_from_slice(batch_merkle_root);
    out.extend_from_slice(&(carton_sub_roots.len() as u32).to_le_bytes());
    for root in carton_sub_roots {
        out.extend_from_slice(root);
    }
    push_len_str(&mut out, delegator_did);
    push_len_str(&mut out, delegate_did);
    push_len_str(&mut out, untp_event_uri);
    out.extend_from_slice(&timestamp_unix.to_le_bytes());
    out
}

fn encode_pos_receipt_payload(
    receipt_id: &str,
    sale_commitment_c_i: &[u8; 32],
    carton_sub_root: &[u8; 32],
    pos_did: &str,
    untp_passport_uri: &str,
    issued_at_unix: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(192);
    out.extend_from_slice(b"POS-RECEIPT-V1\0");
    push_len_str(&mut out, receipt_id);
    out.extend_from_slice(sale_commitment_c_i);
    out.extend_from_slice(carton_sub_root);
    push_len_str(&mut out, pos_did);
    push_len_str(&mut out, untp_passport_uri);
    out.extend_from_slice(&issued_at_unix.to_le_bytes());
    out
}

fn encode_key_rotation_payload(
    item_id: &str,
    sale_commitment_c_i: &[u8; 32],
    pk_0: &[u8],
    buyer_did: &str,
    pk_1: &[u8],
    epoch_unix: u64,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(192 + pk_0.len() + pk_1.len());
    out.extend_from_slice(b"GENESIS-ROTATE-V1\0");
    push_len_str(&mut out, item_id);
    out.extend_from_slice(sale_commitment_c_i);
    push_len_bytes(&mut out, pk_0);
    push_len_str(&mut out, buyer_did);
    push_len_bytes(&mut out, pk_1);
    out.extend_from_slice(&epoch_unix.to_le_bytes());
    out
}

pub(crate) fn push_len_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

pub(crate) fn push_len_bytes(out: &mut Vec<u8>, b: &[u8]) {
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}
