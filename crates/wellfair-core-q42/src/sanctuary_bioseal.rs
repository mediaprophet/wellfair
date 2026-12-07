//! Sanctuary `BioSeal` Relationship Vault, `BioSealKeyBinder` PQC Seam,
//! SHACL `InalienableBiometricShape` Enforcement, and `ProtectiveBlockList` Revocation.
//!
//! Manages per-relationship cancelable LWE `BioSeal` records keyed by
//! `(relationship_peer_did, context_id)` with strictly independent `morph_salt`s.
//!
//! Governance & Jurisprudence (`natural-order-biometrics.shacl.n3`, `physical-anchor-custody.n3`):
//! - Living natural persons (`bio:NaturalPerson`) and their biometric endowments
//!   (`wellfair:BiometricEndowment`) are never `owl:Thing`, `poiesis:PhysicalArtifact`,
//!   `poiesis:TransferableCommodity`, vendor-issued (`poiesis:vendorIssuer`), or
//!   commercially owned (`poiesis:commercialOwner`).
//! - `wellfair:rawTemplateExportPermitted` is permanently `false` at both the Rust type
//!   boundary and the Serde deserialization boundary.
//! - Decoupled from `qualia-core-db/src/crypto/**` via the [`BioSealKeyBinder`] trait seam
//!   during Waves 0-3 (`WP-ANCHOR-11` binds the finalized QECP / X-Wing suite).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use core::fmt;
use core::sync::atomic::{compiler_fence, Ordering};
use std::collections::{BTreeMap, BTreeSet};

use qap_format_core::{compute_entry_digest32, hex_encode, q_hash_u64, NQuin48};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Number of quantized `Z_4096` helper elements per `BioSeal` projection (`qualia-vision` compatible).
pub const BIOSEAL_LWE_N: usize = 1024;
/// LWE modulus (`q = 4096`).
pub const BIOSEAL_LWE_Q: u16 = 4096;
/// Byte length of the extracted secret `R` and relationship `morph_salt`.
pub const BIOSEAL_SECRET_BYTES: usize = 32;
/// Canonical standard token matching `natural-order-biometrics.shacl.n3`.
pub const BIOSEAL_CANCELABLE_STANDARD: &str = "ISO/IEC 24745";
/// Canonical projection scheme token matching `natural-order-biometrics.shacl.n3`.
pub const BIOSEAL_PROJECTION_SCHEME: &str = "LWE-FuzzyExtractor";

const DOMAIN_COMMIT: &[u8] = b"BIOSEAL-COMMIT-V1\0";
const DOMAIN_TEST_BINDER: &[u8] = b"BIOSEAL-KEY-BIND-V1\0";
const DOMAIN_REL_TAG: &[u8] = b"BIOSEAL-REL-TAG-V1\0";
const DOMAIN_SALT_MINT: &[u8] = b"BIOSEAL-MORPH-SALT-V1\0";
const DOMAIN_SALT_DIGEST: &[u8] = b"BIOSEAL-SALT-USED-V1\0";

// ---------------------------------------------------------------------------
// Zeroization & Constant-Time Primitives
// ---------------------------------------------------------------------------

#[inline(never)]
pub fn zeroize_bytes(buf: &mut [u8]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a valid aligned mutable reference within `buf`.
        unsafe {
            core::ptr::write_volatile(slot as *mut u8, 0u8);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

#[inline(never)]
fn zeroize_u16s(buf: &mut [u16]) {
    for slot in buf.iter_mut() {
        // SAFETY: `slot` is a valid aligned mutable reference within `buf`.
        unsafe {
            core::ptr::write_volatile(slot as *mut u16, 0u16);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

struct Bytes32ZeroizeGuard<'a>(&'a mut [u8; 32]);
impl Drop for Bytes32ZeroizeGuard<'_> {
    fn drop(&mut self) {
        zeroize_bytes(self.0);
    }
}

/// Constant-time 32-byte digest comparison.
#[inline(never)]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

#[inline(never)]
fn ct_eq_slice(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// FNV-1a 64-bit hash matching `qualia-vision::semantic::q_hash`.
#[inline]
pub fn q_hash_fnv1a(text: &str) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;
    let mut h = FNV_OFFSET;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(FNV_PRIME);
    }
    h
}

/// Compute `r_commit` identically to `qualia-vision::biosense::biometrics::bioseal_lwe`.
pub fn compute_r_commit(
    morph_salt: &[u8; 32],
    controller_did_hash: u64,
    secret_r: &[u8; 32],
) -> [u8; 32] {
    let mut buf = [0u8; 90];
    let dlen = DOMAIN_COMMIT.len();
    buf[..dlen].copy_from_slice(DOMAIN_COMMIT);
    buf[dlen..dlen + 32].copy_from_slice(morph_salt);
    buf[dlen + 32..dlen + 40].copy_from_slice(&controller_did_hash.to_le_bytes());
    buf[dlen + 40..dlen + 72].copy_from_slice(secret_r);
    let out = compute_entry_digest32(&buf[..dlen + 72]);
    zeroize_bytes(&mut buf);
    out
}

/// Canonical SHA-256 digest over a `BioSeal` `Z_4096` helper vector.
pub fn compute_helper_digest(
    modulus_q: u16,
    noise_bound_permille: u16,
    helper_data_p: &[u16],
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(4 + helper_data_p.len() * 2);
    buf.extend_from_slice(&modulus_q.to_le_bytes());
    buf.extend_from_slice(&noise_bound_permille.to_le_bytes());
    for &val in helper_data_p {
        buf.extend_from_slice(&val.to_le_bytes());
    }
    let out = compute_entry_digest32(&buf);
    zeroize_bytes(&mut buf);
    out
}

// ---------------------------------------------------------------------------
// Type-Safe SHACL Invariants & Consent Gate
// ---------------------------------------------------------------------------

/// Type-level proof enforcing `wellfair:rawTemplateExportPermitted = false`.
///
/// Serializes strictly as `false` and fails closed on Serde deserialization if `true` is supplied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RawTemplateExportForbidden {
    _seal: (),
}

impl RawTemplateExportForbidden {
    pub const PERMITTED: bool = false;

    pub const fn forbidden() -> Self {
        Self { _seal: () }
    }

    pub const fn is_permitted(self) -> bool {
        false
    }
}

impl Default for RawTemplateExportForbidden {
    fn default() -> Self {
        Self::forbidden()
    }
}

impl Serialize for RawTemplateExportForbidden {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(false)
    }
}

impl<'de> Deserialize<'de> for RawTemplateExportForbidden {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let val = bool::deserialize(deserializer)?;
        if val {
            return Err(serde::de::Error::custom(
                "SHACL InalienableBiometricShape violation: rawTemplateExportPermitted must be false",
            ));
        }
        Ok(Self::forbidden())
    }
}

/// Fail-closed consent gate mirroring `qualia-vision::biosense::BiosenseConsent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BioSealConsentGate {
    pub allow_process: bool,
    pub allow_store_template: bool,
    pub purpose_is_security: bool,
}

impl BioSealConsentGate {
    pub const fn denied() -> Self {
        Self {
            allow_process: false,
            allow_store_template: false,
            purpose_is_security: false,
        }
    }

    pub const fn grant_security_template() -> Self {
        Self {
            allow_process: true,
            allow_store_template: true,
            purpose_is_security: true,
        }
    }

    pub fn revoke(&mut self) {
        self.allow_process = false;
        self.allow_store_template = false;
        self.purpose_is_security = false;
    }

    pub const fn is_valid(self) -> bool {
        self.allow_process && self.allow_store_template && self.purpose_is_security
    }
}

/// Errors emitted by [`SanctuaryBioSealVault`] and [`BioSealKeyBinder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BioSealVaultError {
    ConsentDenied,
    VendorIssuerForbidden,
    CommercialOwnerForbidden,
    RawTemplateExportForbidden,
    ForbiddenOntologicalClass(String),
    InvalidControllerDid(String),
    InvalidRelationshipKey,
    InvalidHelperData,
    InvalidMorphSalt,
    ReusedMorphSalt,
    BlockedByProtectiveBlockList(String),
    RecordNotFound,
    RelationshipRevoked,
    BindingVerificationFailed,
    CommitmentMismatch,
    ChallengeNonceMismatch,
    ProofTagMismatch,
}

impl fmt::Display for BioSealVaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ConsentDenied => write!(f, "biosense consent denied or incomplete"),
            Self::VendorIssuerForbidden => write!(
                f,
                "SHACL InalienableBiometricShape violation: poiesis:vendorIssuer is forbidden"
            ),
            Self::CommercialOwnerForbidden => write!(
                f,
                "SHACL InalienableBiometricShape violation: poiesis:commercialOwner is forbidden"
            ),
            Self::RawTemplateExportForbidden => write!(
                f,
                "SHACL InalienableBiometricShape violation: rawTemplateExportPermitted cannot be true"
            ),
            Self::ForbiddenOntologicalClass(cls) => write!(
                f,
                "SHACL NaturalPersonShape violation: forbidden ontological class '{cls}'"
            ),
            Self::InvalidControllerDid(did) => {
                write!(f, "invalid did:qi controller identifier '{did}'")
            }
            Self::InvalidRelationshipKey => {
                write!(f, "relationship_peer_did and context_id must be non-empty")
            }
            Self::InvalidHelperData => write!(f, "invalid LWE Z_4096 BioSeal helper data"),
            Self::InvalidMorphSalt => write!(f, "relationship morph_salt cannot be all-zero"),
            Self::ReusedMorphSalt => write!(
                f,
                "cross-relationship unlinkability violation: morph_salt already used"
            ),
            Self::BlockedByProtectiveBlockList(peer) => {
                write!(f, "peer '{peer}' blocked by ProtectiveBlockList (acp:deny)")
            }
            Self::RecordNotFound => write!(f, "no BioSeal record enrolled for relationship"),
            Self::RelationshipRevoked => write!(f, "BioSeal relationship has been revoked"),
            Self::BindingVerificationFailed => {
                write!(f, "BioSealKeyBinder cryptographic binding verification failed")
            }
            Self::CommitmentMismatch => write!(f, "BioSeal r_commit mismatch"),
            Self::ChallengeNonceMismatch => write!(f, "BioSeal live proof challenge nonce mismatch"),
            Self::ProofTagMismatch => write!(f, "BioSeal live relationship tag mismatch"),
        }
    }
}

impl std::error::Error for BioSealVaultError {}

// ---------------------------------------------------------------------------
// BioSealKeyBinder Trait Seam (Decoupled from `aab7c37c` PQC Refactor)
// ---------------------------------------------------------------------------

/// Relationship-scoped binding context passed across [`BioSealKeyBinder`] calls.
#[derive(Debug, Clone, Copy)]
pub struct BioSealBindingContext<'a> {
    pub controller_did: &'a str,
    pub relationship_peer_did: &'a str,
    pub context_id: &'a str,
    pub morph_salt: &'a [u8; 32],
}

/// Post-quantum key-binding seam decoupling `wellfair-core-q42` from active `qualia-core-db/src/crypto/**` work.
///
/// Wave 4 (`WP-ANCHOR-11`) wires a concrete `QECP` (`Ed25519 + ML-DSA-87`) / `X-Wing` binder
/// implementing this trait without altering any vault or SHACL logic.
pub trait BioSealKeyBinder {
    /// Human-readable cryptographic suite identifier.
    fn suite_id(&self) -> &'static str;

    /// Bind an enrolled `(r_commit, helper_digest)` to the natural person's `did:qi`, peer DID,
    /// context ID, and relationship `morph_salt`. Never outputs raw biometrics or plaintext `morph_salt`.
    fn bind_commitment(
        &self,
        ctx: &BioSealBindingContext<'_>,
        r_commit: &[u8; 32],
        helper_digest: &[u8; 32],
    ) -> Result<Vec<u8>, BioSealVaultError>;

    /// Verify a stored `binding_proof` against `ctx`, `r_commit`, and `helper_digest`.
    fn verify_binding(
        &self,
        ctx: &BioSealBindingContext<'_>,
        r_commit: &[u8; 32],
        helper_digest: &[u8; 32],
        binding_proof: &[u8],
    ) -> Result<(), BioSealVaultError>;

    /// Derive a domain-separated 32-byte relationship verification tag from reproduced secret `R`
    /// and a live verifier challenge nonce.
    fn derive_relationship_tag(
        &self,
        ctx: &BioSealBindingContext<'_>,
        reproduced_r: &[u8; 32],
        challenge_nonce: &[u8; 32],
    ) -> Result<[u8; 32], BioSealVaultError>;
}

/// Deterministic SHA-256 test binder for Waves 0-3 unit tests prior to Wave 4 QECP wiring.
#[derive(Debug, Clone)]
pub struct TestBioSealKeyBinder {
    binder_key: [u8; 32],
}

impl Default for TestBioSealKeyBinder {
    fn default() -> Self {
        Self::new(compute_entry_digest32(b"WELLFAIR-TEST-BIOSEAL-BINDER-2026"))
    }
}

impl TestBioSealKeyBinder {
    pub const fn new(binder_key: [u8; 32]) -> Self {
        Self { binder_key }
    }

    fn compute_mac(
        &self,
        ctx: &BioSealBindingContext<'_>,
        r_commit: &[u8; 32],
        helper_digest: &[u8; 32],
    ) -> [u8; 32] {
        let mut msg = Vec::with_capacity(
            DOMAIN_TEST_BINDER.len()
                + 32
                + ctx.controller_did.len()
                + ctx.relationship_peer_did.len()
                + ctx.context_id.len()
                + 96
                + 16,
        );
        msg.extend_from_slice(DOMAIN_TEST_BINDER);
        msg.extend_from_slice(&self.binder_key);
        msg.extend_from_slice(&(ctx.controller_did.len() as u32).to_le_bytes());
        msg.extend_from_slice(ctx.controller_did.as_bytes());
        msg.extend_from_slice(&(ctx.relationship_peer_did.len() as u32).to_le_bytes());
        msg.extend_from_slice(ctx.relationship_peer_did.as_bytes());
        msg.extend_from_slice(&(ctx.context_id.len() as u32).to_le_bytes());
        msg.extend_from_slice(ctx.context_id.as_bytes());
        msg.extend_from_slice(ctx.morph_salt);
        msg.extend_from_slice(r_commit);
        msg.extend_from_slice(helper_digest);
        let mac = compute_entry_digest32(&msg);
        zeroize_bytes(&mut msg);
        mac
    }
}

impl Drop for TestBioSealKeyBinder {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.binder_key);
    }
}

impl BioSealKeyBinder for TestBioSealKeyBinder {
    fn suite_id(&self) -> &'static str {
        "test-sha256-binder-v1"
    }

    fn bind_commitment(
        &self,
        ctx: &BioSealBindingContext<'_>,
        r_commit: &[u8; 32],
        helper_digest: &[u8; 32],
    ) -> Result<Vec<u8>, BioSealVaultError> {
        Ok(self.compute_mac(ctx, r_commit, helper_digest).to_vec())
    }

    fn verify_binding(
        &self,
        ctx: &BioSealBindingContext<'_>,
        r_commit: &[u8; 32],
        helper_digest: &[u8; 32],
        binding_proof: &[u8],
    ) -> Result<(), BioSealVaultError> {
        let expected = self.compute_mac(ctx, r_commit, helper_digest);
        if !ct_eq_slice(&expected, binding_proof) {
            return Err(BioSealVaultError::BindingVerificationFailed);
        }
        Ok(())
    }

    fn derive_relationship_tag(
        &self,
        ctx: &BioSealBindingContext<'_>,
        reproduced_r: &[u8; 32],
        challenge_nonce: &[u8; 32],
    ) -> Result<[u8; 32], BioSealVaultError> {
        let mut msg = Vec::with_capacity(
            DOMAIN_REL_TAG.len()
                + ctx.controller_did.len()
                + ctx.relationship_peer_did.len()
                + ctx.context_id.len()
                + 112,
        );
        msg.extend_from_slice(DOMAIN_REL_TAG);
        msg.extend_from_slice(&(ctx.controller_did.len() as u32).to_le_bytes());
        msg.extend_from_slice(ctx.controller_did.as_bytes());
        msg.extend_from_slice(&(ctx.relationship_peer_did.len() as u32).to_le_bytes());
        msg.extend_from_slice(ctx.relationship_peer_did.as_bytes());
        msg.extend_from_slice(&(ctx.context_id.len() as u32).to_le_bytes());
        msg.extend_from_slice(ctx.context_id.as_bytes());
        msg.extend_from_slice(ctx.morph_salt);
        msg.extend_from_slice(reproduced_r);
        msg.extend_from_slice(challenge_nonce);
        let tag = compute_entry_digest32(&msg);
        zeroize_bytes(&mut msg);
        Ok(tag)
    }
}

// ---------------------------------------------------------------------------
// ProtectiveBlockList (`physical-anchor-custody.n3` §4)
// ---------------------------------------------------------------------------

/// Disclosure posture returned by `ProtectiveBlockList` rule evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockListAccessPosture {
    NormalDisclosure,
    /// Constant-time public artwork fallback returned when blocked (`acp:deny`).
    GenericArtworkOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtectiveBlockEntry {
    pub blocked_agent_or_did: String,
    pub reason: String,
    pub blocked_at_epoch: u64,
}

/// Fail-closed safety guard enforcing `acp:deny` precedence and disabling `PublicAgent` fallback.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtectiveBlockList {
    pub entries: BTreeMap<String, ProtectiveBlockEntry>,
}

impl ProtectiveBlockList {
    pub fn block_peer(&mut self, peer_did: &str, reason: &str, epoch: u64) {
        self.entries.insert(
            peer_did.to_string(),
            ProtectiveBlockEntry {
                blocked_agent_or_did: peer_did.to_string(),
                reason: reason.to_string(),
                blocked_at_epoch: epoch,
            },
        );
    }

    pub fn is_blocked(&self, peer_did: &str) -> bool {
        self.entries.contains_key(peer_did)
    }

    pub fn block_list_active(&self) -> bool {
        !self.entries.is_empty()
    }

    /// Mirrors `physical-anchor-custody.n3`: disables `PublicAgent` fallback when any entry is active.
    pub fn public_agent_fallback_enabled(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn acp_rule_precedence(&self, peer_did: &str) -> &'static str {
        if self.is_blocked(peer_did) {
            "acp:deny"
        } else {
            "acp:evaluate"
        }
    }

    pub fn response_posture(&self, peer_did: &str) -> BlockListAccessPosture {
        if self.is_blocked(peer_did) {
            BlockListAccessPosture::GenericArtworkOnly
        } else {
            BlockListAccessPosture::NormalDisclosure
        }
    }
}

// ---------------------------------------------------------------------------
// Vault Records, Enrollment, Live Proof & Revocation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevocationReason {
    ExplicitRelationshipRevocation,
    ProtectiveBlockListAdded,
    SaltRotationSuperseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RelationshipSealStatus {
    Active,
    Revoked {
        reason: RevocationReason,
        revoked_at_epoch: u64,
    },
}

/// Enrollment input validated fail-closed against `natural-order-biometrics.shacl.n3`.
#[derive(Debug, Clone)]
pub struct BioSealEnrollmentRequest {
    pub consent: BioSealConsentGate,
    pub controller_did: String,
    pub relationship_peer_did: String,
    pub context_id: String,
    pub morph_salt: [u8; BIOSEAL_SECRET_BYTES],
    pub helper_data_p: Vec<u16>,
    pub noise_bound_permille: u16,
    pub r_commit: [u8; 32],
    /// Must remain `None` (enforcing `InalienableBiometric-noVendorIssuer`).
    pub vendor_issuer: Option<String>,
    /// Must remain `None` (enforcing `InalienableBiometric-noCommercialOwner`).
    pub commercial_owner: Option<String>,
    /// Must remain `false` (enforcing `InalienableBiometric-rawTemplateExportForbidden`).
    pub raw_template_export_permitted: bool,
    /// Optional declared RDF classes validated against `owl:Thing`, `PhysicalArtifact`, `TransferableCommodity`.
    pub declared_rdf_classes: Vec<String>,
    pub epoch: u64,
}

/// Per-relationship Sanctuary record keyed by `(relationship_peer_did, context_id)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioSealRecord {
    pub relationship_peer_did: String,
    pub context_id: String,
    pub controller_did: String,
    pub controller_did_hash: u64,
    morph_salt: [u8; BIOSEAL_SECRET_BYTES],
    pub helper_data_p: Vec<u16>,
    pub noise_bound_permille: u16,
    pub helper_digest: [u8; 32],
    pub r_commit: [u8; 32],
    pub binding_proof: Vec<u8>,
    pub binder_suite_id: String,
    pub cancelable_standard: String,
    pub projection_scheme: String,
    pub raw_template_export_permitted: RawTemplateExportForbidden,
    pub status: RelationshipSealStatus,
    pub enrolled_epoch: u64,
}

impl BioSealRecord {
    /// Inspect `morph_salt` only when active (returns `None` after permanent wipe/revocation).
    pub fn active_morph_salt(&self) -> Option<&[u8; BIOSEAL_SECRET_BYTES]> {
        match self.status {
            RelationshipSealStatus::Active => Some(&self.morph_salt),
            RelationshipSealStatus::Revoked { .. } => None,
        }
    }

    fn wipe_secret_material(&mut self, reason: RevocationReason, revoked_epoch: u64) {
        zeroize_bytes(&mut self.morph_salt);
        zeroize_u16s(&mut self.helper_data_p);
        self.helper_data_p.clear();
        zeroize_bytes(&mut self.r_commit);
        zeroize_bytes(&mut self.helper_digest);
        zeroize_bytes(&mut self.binding_proof);
        self.binding_proof.clear();
        self.status = RelationshipSealStatus::Revoked {
            reason,
            revoked_at_epoch: revoked_epoch,
        };
    }
}

impl Drop for BioSealRecord {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.morph_salt);
        zeroize_u16s(&mut self.helper_data_p);
        zeroize_bytes(&mut self.binding_proof);
    }
}

/// Ephemeral live verification proof carrying zero raw biometrics (`reproduced_r` zeroized on use/drop).
#[derive(Debug)]
pub struct LiveBioSealProof {
    pub controller_did: String,
    pub challenge_nonce: [u8; 32],
    pub r_commit: [u8; 32],
    pub relationship_tag: [u8; 32],
    reproduced_r: [u8; BIOSEAL_SECRET_BYTES],
    pub raw_template_export_permitted: RawTemplateExportForbidden,
}

impl LiveBioSealProof {
    /// Construct a live relationship proof from an ephemeral `reproduced_r` (from `qualia-vision::reproduce_bioseal`),
    /// immediately volatile-zeroizing the caller's `reproduced_r` buffer before returning.
    pub fn from_reproduced_secret(
        ctx: &BioSealBindingContext<'_>,
        controller_did_hash: u64,
        reproduced_r: &mut [u8; BIOSEAL_SECRET_BYTES],
        challenge_nonce: [u8; 32],
        binder: &dyn BioSealKeyBinder,
    ) -> Result<Self, BioSealVaultError> {
        let _r_guard = Bytes32ZeroizeGuard(reproduced_r);
        let r_copy = *_r_guard.0;
        let r_commit = compute_r_commit(ctx.morph_salt, controller_did_hash, &r_copy);
        let relationship_tag =
            binder.derive_relationship_tag(ctx, &r_copy, &challenge_nonce)?;
        Ok(Self {
            controller_did: ctx.controller_did.to_string(),
            challenge_nonce,
            r_commit,
            relationship_tag,
            reproduced_r: r_copy,
            raw_template_export_permitted: RawTemplateExportForbidden::forbidden(),
        })
    }
}

impl Drop for LiveBioSealProof {
    fn drop(&mut self) {
        zeroize_bytes(&mut self.reproduced_r);
    }
}

/// Receipt emitted after successful relationship enrollment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioSealEnrollmentReceipt {
    pub relationship_peer_did: String,
    pub context_id: String,
    pub r_commit_hex: String,
    pub binder_suite_id: String,
    pub nquin_audit: NQuin48,
}

/// Receipt emitted after successful fail-closed relationship verification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BioSealVerificationReceipt {
    pub controller_did: String,
    pub relationship_peer_did: String,
    pub context_id: String,
    pub relationship_tag_hex: String,
    pub binder_suite_id: String,
    pub posture: BlockListAccessPosture,
    pub nquin_audit: NQuin48,
}

/// Personal Sanctuary `BioSeal` vault managing unlinkable per-relationship projections.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SanctuaryBioSealVault {
    records: BTreeMap<(String, String), BioSealRecord>,
    used_salt_digests: BTreeSet<[u8; 32]>,
    pub protective_blocklist: ProtectiveBlockList,
}

impl SanctuaryBioSealVault {
    pub fn new() -> Self {
        Self::default()
    }

    /// Deterministically derive an independent per-relationship `morph_salt` from vault master entropy.
    pub fn derive_relationship_morph_salt(
        controller_did: &str,
        relationship_peer_did: &str,
        context_id: &str,
        vault_entropy: &[u8; 32],
        epoch: u64,
    ) -> [u8; BIOSEAL_SECRET_BYTES] {
        let mut msg = Vec::with_capacity(
            DOMAIN_SALT_MINT.len()
                + 40
                + controller_did.len()
                + relationship_peer_did.len()
                + context_id.len()
                + 16,
        );
        msg.extend_from_slice(DOMAIN_SALT_MINT);
        msg.extend_from_slice(vault_entropy);
        msg.extend_from_slice(&epoch.to_le_bytes());
        msg.extend_from_slice(&(controller_did.len() as u32).to_le_bytes());
        msg.extend_from_slice(controller_did.as_bytes());
        msg.extend_from_slice(&(relationship_peer_did.len() as u32).to_le_bytes());
        msg.extend_from_slice(relationship_peer_did.as_bytes());
        msg.extend_from_slice(&(context_id.len() as u32).to_le_bytes());
        msg.extend_from_slice(context_id.as_bytes());
        let salt = compute_entry_digest32(&msg);
        zeroize_bytes(&mut msg);
        salt
    }

    /// Inspect a relationship record (never exposes raw biometrics).
    pub fn get_record(&self, peer_did: &str, context_id: &str) -> Option<&BioSealRecord> {
        self.records
            .get(&(peer_did.to_string(), context_id.to_string()))
    }

    /// Count currently active relationship projections.
    pub fn active_count(&self) -> usize {
        self.records
            .values()
            .filter(|r| matches!(r.status, RelationshipSealStatus::Active))
            .count()
    }

    /// Enroll a relationship-salted `BioSeal` projection with strict SHACL `InalienableBiometricShape`
    /// and `BiosenseConsent` fail-closed validation.
    pub fn enroll_relationship(
        &mut self,
        req: BioSealEnrollmentRequest,
        binder: &dyn BioSealKeyBinder,
    ) -> Result<BioSealEnrollmentReceipt, BioSealVaultError> {
        if !req.consent.is_valid() {
            return Err(BioSealVaultError::ConsentDenied);
        }
        if req.vendor_issuer.is_some() {
            return Err(BioSealVaultError::VendorIssuerForbidden);
        }
        if req.commercial_owner.is_some() {
            return Err(BioSealVaultError::CommercialOwnerForbidden);
        }
        if req.raw_template_export_permitted {
            return Err(BioSealVaultError::RawTemplateExportForbidden);
        }
        for cls in &req.declared_rdf_classes {
            if is_forbidden_ontological_class(cls) {
                return Err(BioSealVaultError::ForbiddenOntologicalClass(cls.clone()));
            }
        }
        validate_did_qi(&req.controller_did)?;
        if req.relationship_peer_did.trim().is_empty() || req.context_id.trim().is_empty() {
            return Err(BioSealVaultError::InvalidRelationshipKey);
        }
        if self.protective_blocklist.is_blocked(&req.relationship_peer_did) {
            return Err(BioSealVaultError::BlockedByProtectiveBlockList(
                req.relationship_peer_did,
            ));
        }
        if req.morph_salt == [0u8; 32] {
            return Err(BioSealVaultError::InvalidMorphSalt);
        }
        let salt_digest = hash_used_salt(&req.morph_salt);
        if self.used_salt_digests.contains(&salt_digest) {
            return Err(BioSealVaultError::ReusedMorphSalt);
        }
        if req.helper_data_p.len() != BIOSEAL_LWE_N
            || req.helper_data_p.iter().any(|&v| v >= BIOSEAL_LWE_Q)
        {
            return Err(BioSealVaultError::InvalidHelperData);
        }

        let helper_digest = compute_helper_digest(
            BIOSEAL_LWE_Q,
            req.noise_bound_permille,
            &req.helper_data_p,
        );
        let bind_ctx = BioSealBindingContext {
            controller_did: &req.controller_did,
            relationship_peer_did: &req.relationship_peer_did,
            context_id: &req.context_id,
            morph_salt: &req.morph_salt,
        };
        let binding_proof = binder.bind_commitment(&bind_ctx, &req.r_commit, &helper_digest)?;

        let controller_did_hash = q_hash_fnv1a(&req.controller_did);
        let record = BioSealRecord {
            relationship_peer_did: req.relationship_peer_did.clone(),
            context_id: req.context_id.clone(),
            controller_did: req.controller_did.clone(),
            controller_did_hash,
            morph_salt: req.morph_salt,
            helper_data_p: req.helper_data_p,
            noise_bound_permille: req.noise_bound_permille,
            helper_digest,
            r_commit: req.r_commit,
            binding_proof,
            binder_suite_id: binder.suite_id().to_string(),
            cancelable_standard: BIOSEAL_CANCELABLE_STANDARD.to_string(),
            projection_scheme: BIOSEAL_PROJECTION_SCHEME.to_string(),
            raw_template_export_permitted: RawTemplateExportForbidden::forbidden(),
            status: RelationshipSealStatus::Active,
            enrolled_epoch: req.epoch,
        };

        let key = (req.relationship_peer_did.clone(), req.context_id.clone());
        if let Some(mut prior) = self.records.insert(key, record) {
            prior.wipe_secret_material(RevocationReason::SaltRotationSuperseded, req.epoch);
        }
        self.used_salt_digests.insert(salt_digest);

        let audit = NQuin48::new(
            q_hash_u64(&req.controller_did),
            q_hash_u64("https://ns.webcivics.net/wellfair#enrolledBioSealProjection"),
            q_hash_u64(&req.relationship_peer_did),
            q_hash_u64(&req.context_id),
            req.epoch,
        );

        Ok(BioSealEnrollmentReceipt {
            relationship_peer_did: req.relationship_peer_did,
            context_id: req.context_id,
            r_commit_hex: hex_encode(&req.r_commit),
            binder_suite_id: binder.suite_id().to_string(),
            nquin_audit: audit,
        })
    }

    /// Verify a live [`LiveBioSealProof`] against the stored per-relationship commitment.
    ///
    /// Always zeroizes `proof.reproduced_r` before returning on every code path.
    pub fn verify_relationship(
        &self,
        relationship_peer_did: &str,
        context_id: &str,
        consent: BioSealConsentGate,
        proof: &mut LiveBioSealProof,
        expected_challenge_nonce: &[u8; 32],
        binder: &dyn BioSealKeyBinder,
    ) -> Result<BioSealVerificationReceipt, BioSealVaultError> {
        let mut ephemeral_r = proof.reproduced_r;
        zeroize_bytes(&mut proof.reproduced_r);
        let _r_guard = Bytes32ZeroizeGuard(&mut ephemeral_r);

        if !consent.is_valid() {
            return Err(BioSealVaultError::ConsentDenied);
        }
        if self.protective_blocklist.is_blocked(relationship_peer_did) {
            return Err(BioSealVaultError::BlockedByProtectiveBlockList(
                relationship_peer_did.to_string(),
            ));
        }

        let record = self
            .records
            .get(&(relationship_peer_did.to_string(), context_id.to_string()))
            .ok_or(BioSealVaultError::RecordNotFound)?;

        if !matches!(record.status, RelationshipSealStatus::Active) {
            return Err(BioSealVaultError::RelationshipRevoked);
        }
        if proof.raw_template_export_permitted.is_permitted()
            || record.raw_template_export_permitted.is_permitted()
        {
            return Err(BioSealVaultError::RawTemplateExportForbidden);
        }
        if proof.controller_did != record.controller_did {
            return Err(BioSealVaultError::InvalidControllerDid(
                proof.controller_did.clone(),
            ));
        }
        if !ct_eq_32(&proof.challenge_nonce, expected_challenge_nonce) {
            return Err(BioSealVaultError::ChallengeNonceMismatch);
        }

        let bind_ctx = BioSealBindingContext {
            controller_did: &record.controller_did,
            relationship_peer_did: &record.relationship_peer_did,
            context_id: &record.context_id,
            morph_salt: &record.morph_salt,
        };
        binder.verify_binding(
            &bind_ctx,
            &record.r_commit,
            &record.helper_digest,
            &record.binding_proof,
        )?;

        let recomputed_commit = compute_r_commit(
            &record.morph_salt,
            record.controller_did_hash,
            _r_guard.0,
        );
        if !ct_eq_32(&recomputed_commit, &record.r_commit)
            || !ct_eq_32(&proof.r_commit, &record.r_commit)
        {
            return Err(BioSealVaultError::CommitmentMismatch);
        }

        let expected_tag =
            binder.derive_relationship_tag(&bind_ctx, _r_guard.0, expected_challenge_nonce)?;
        if !ct_eq_32(&expected_tag, &proof.relationship_tag) {
            return Err(BioSealVaultError::ProofTagMismatch);
        }

        let audit = NQuin48::new(
            q_hash_u64(&record.controller_did),
            q_hash_u64("https://ns.webcivics.net/wellfair#verifiedBioSealRelationship"),
            q_hash_u64(relationship_peer_did),
            q_hash_u64(context_id),
            record.enrolled_epoch,
        );

        Ok(BioSealVerificationReceipt {
            controller_did: record.controller_did.clone(),
            relationship_peer_did: relationship_peer_did.to_string(),
            context_id: context_id.to_string(),
            relationship_tag_hex: hex_encode(&expected_tag),
            binder_suite_id: binder.suite_id().to_string(),
            posture: self.protective_blocklist.response_posture(relationship_peer_did),
            nquin_audit: audit,
        })
    }

    /// Permanently wipe `morph_salt` and helper material for all contexts belonging to `peer_did`
    /// and mark them revoked, with zero impact on any other relationship.
    pub fn revoke_relationship(&mut self, peer_did: &str, revoked_epoch: u64) -> usize {
        let mut wiped = 0usize;
        for ((rec_peer, _ctx), record) in self.records.iter_mut() {
            if rec_peer == peer_did {
                record.wipe_secret_material(
                    RevocationReason::ExplicitRelationshipRevocation,
                    revoked_epoch,
                );
                wiped += 1;
            }
        }
        wiped
    }

    /// Permanently wipe `morph_salt` and revoke a single `(peer_did, context_id)` projection.
    pub fn revoke_relationship_context(
        &mut self,
        peer_did: &str,
        context_id: &str,
        revoked_epoch: u64,
    ) -> Result<(), BioSealVaultError> {
        let record = self
            .records
            .get_mut(&(peer_did.to_string(), context_id.to_string()))
            .ok_or(BioSealVaultError::RecordNotFound)?;
        record.wipe_secret_material(
            RevocationReason::ExplicitRelationshipRevocation,
            revoked_epoch,
        );
        Ok(())
    }

    /// Add `peer_did` to [`ProtectiveBlockList`] (`acp:deny`, `GenericArtworkOnly` posture)
    /// and permanently wipe `morph_salt` for all contexts with `peer_did`, leaving all other
    /// relationships completely intact.
    pub fn apply_protective_blocklist(
        &mut self,
        peer_did: &str,
        reason: &str,
        epoch: u64,
    ) -> usize {
        self.protective_blocklist.block_peer(peer_did, reason, epoch);
        let mut wiped = 0usize;
        for ((rec_peer, _ctx), record) in self.records.iter_mut() {
            if rec_peer == peer_did {
                record.wipe_secret_material(RevocationReason::ProtectiveBlockListAdded, epoch);
                wiped += 1;
            }
        }
        wiped
    }
}

fn hash_used_salt(salt: &[u8; 32]) -> [u8; 32] {
    let mut buf = [0u8; 64];
    let dlen = DOMAIN_SALT_DIGEST.len();
    buf[..dlen].copy_from_slice(DOMAIN_SALT_DIGEST);
    buf[dlen..dlen + 32].copy_from_slice(salt);
    let out = compute_entry_digest32(&buf[..dlen + 32]);
    zeroize_bytes(&mut buf);
    out
}

fn validate_did_qi(did: &str) -> Result<(), BioSealVaultError> {
    let Some(rest) = did.strip_prefix("did:qi:z") else {
        return Err(BioSealVaultError::InvalidControllerDid(did.to_string()));
    };
    if rest.is_empty()
        || !rest
            .bytes()
            .all(|b| matches!(b, b'1'..=b'9' | b'A'..=b'H' | b'J'..=b'N' | b'P'..=b'Z' | b'a'..=b'k' | b'm'..=b'z'))
    {
        return Err(BioSealVaultError::InvalidControllerDid(did.to_string()));
    }
    Ok(())
}

fn is_forbidden_ontological_class(cls: &str) -> bool {
    matches!(
        cls.trim(),
        "owl:Thing"
            | "http://www.w3.org/2002/07/owl#Thing"
            | "poiesis:PhysicalArtifact"
            | "https://ns.webcivics.net/poiesis#PhysicalArtifact"
            | "poiesis:TransferableCommodity"
            | "https://ns.webcivics.net/poiesis#TransferableCommodity"
    )
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE_DID: &str = "did:qi:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";
    const BOB_PEER: &str = "did:qi:z6MkpTHR8VNsBxYAAWHut2Geadd9jSwuBV8xRoAnwWsdvktH";
    const CAROL_PEER: &str = "did:qi:z6MkvL3T8p9G4N7vY6Q5rW2xK1mJ8sP4tD9eF2hC3nB7aV9z";

    fn sample_helper_p(tag: u16) -> Vec<u16> {
        (0..BIOSEAL_LWE_N)
            .map(|i| ((i as u16).wrapping_mul(17).wrapping_add(tag)) % BIOSEAL_LWE_Q)
            .collect()
    }

    fn make_enrollment_request(
        peer_did: &str,
        context_id: &str,
        salt: [u8; 32],
        secret_r: [u8; 32],
    ) -> BioSealEnrollmentRequest {
        let controller_hash = q_hash_fnv1a(ALICE_DID);
        let r_commit = compute_r_commit(&salt, controller_hash, &secret_r);
        BioSealEnrollmentRequest {
            consent: BioSealConsentGate::grant_security_template(),
            controller_did: ALICE_DID.to_string(),
            relationship_peer_did: peer_did.to_string(),
            context_id: context_id.to_string(),
            morph_salt: salt,
            helper_data_p: sample_helper_p(salt[0] as u16),
            noise_bound_permille: 80,
            r_commit,
            vendor_issuer: None,
            commercial_owner: None,
            raw_template_export_permitted: false,
            declared_rdf_classes: vec![
                "wellfair:BiometricEndowment".to_string(),
                "wellfair:BioSealProjection".to_string(),
            ],
            epoch: 1_765_000_000,
        }
    }

    #[test]
    fn consent_denied_fails_closed_for_enrollment_and_verification() {
        let binder = TestBioSealKeyBinder::default();
        let mut vault = SanctuaryBioSealVault::new();
        let salt = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            BOB_PEER,
            "telehealth",
            &[0xAAu8; 32],
            1,
        );
        let secret_r = [0x44u8; 32];

        let mut bad_req = make_enrollment_request(BOB_PEER, "telehealth", salt, secret_r);
        bad_req.consent = BioSealConsentGate::denied();
        assert_eq!(
            vault.enroll_relationship(bad_req, &binder),
            Err(BioSealVaultError::ConsentDenied)
        );
        assert_eq!(vault.active_count(), 0);

        // Enroll legitimately, then verify with denied consent -> fail-closed & secret zeroized.
        let good_req = make_enrollment_request(BOB_PEER, "telehealth", salt, secret_r);
        vault.enroll_relationship(good_req, &binder).unwrap();

        let nonce = [0x99u8; 32];
        let mut r_buf = secret_r;
        let ctx_bob = BioSealBindingContext {
            controller_did: ALICE_DID,
            relationship_peer_did: BOB_PEER,
            context_id: "telehealth",
            morph_salt: &salt,
        };
        let mut proof = LiveBioSealProof::from_reproduced_secret(
            &ctx_bob,
            q_hash_fnv1a(ALICE_DID),
            &mut r_buf,
            nonce,
            &binder,
        )
        .unwrap();
        assert_eq!(r_buf, [0u8; 32]);

        let err = vault
            .verify_relationship(
                BOB_PEER,
                "telehealth",
                BioSealConsentGate::default(),
                &mut proof,
                &nonce,
                &binder,
            )
            .unwrap_err();
        assert_eq!(err, BioSealVaultError::ConsentDenied);
        assert_eq!(proof.reproduced_r, [0u8; 32]);
    }

    #[test]
    fn shacl_inalienable_biometric_shape_rejects_vendor_commodification_and_raw_export() {
        let binder = TestBioSealKeyBinder::default();
        let mut vault = SanctuaryBioSealVault::new();
        let salt = [0x51u8; 32];
        let secret_r = [0x12u8; 32];

        let mut req_vendor = make_enrollment_request(BOB_PEER, "ctx", salt, secret_r);
        req_vendor.vendor_issuer = Some("did:web:vendor.example".to_string());
        assert_eq!(
            vault.enroll_relationship(req_vendor, &binder),
            Err(BioSealVaultError::VendorIssuerForbidden)
        );

        let mut req_owner = make_enrollment_request(BOB_PEER, "ctx", salt, secret_r);
        req_owner.commercial_owner = Some("Corp Ltd".to_string());
        assert_eq!(
            vault.enroll_relationship(req_owner, &binder),
            Err(BioSealVaultError::CommercialOwnerForbidden)
        );

        let mut req_raw = make_enrollment_request(BOB_PEER, "ctx", salt, secret_r);
        req_raw.raw_template_export_permitted = true;
        assert_eq!(
            vault.enroll_relationship(req_raw, &binder),
            Err(BioSealVaultError::RawTemplateExportForbidden)
        );

        let mut req_owl = make_enrollment_request(BOB_PEER, "ctx", salt, secret_r);
        req_owl.declared_rdf_classes.push("owl:Thing".to_string());
        assert_eq!(
            vault.enroll_relationship(req_owl, &binder),
            Err(BioSealVaultError::ForbiddenOntologicalClass(
                "owl:Thing".to_string()
            ))
        );

        let mut req_bad_did = make_enrollment_request(BOB_PEER, "ctx", salt, secret_r);
        req_bad_did.controller_did = "did:q42:not-allowed".to_string();
        assert!(matches!(
            vault.enroll_relationship(req_bad_did, &binder),
            Err(BioSealVaultError::InvalidControllerDid(_))
        ));

        // Deserialization of RawTemplateExportForbidden must fail closed on `true`.
        assert!(serde_json::from_str::<RawTemplateExportForbidden>("true").is_err());
        assert!(serde_json::from_str::<RawTemplateExportForbidden>("false").is_ok());
    }

    #[test]
    fn cross_relationship_unlinkability_and_verified_roundtrip() {
        let binder = TestBioSealKeyBinder::default();
        let mut vault = SanctuaryBioSealVault::new();
        let master = [0x77u8; 32];

        let salt_bob = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            BOB_PEER,
            "family-call",
            &master,
            1,
        );
        let salt_carol = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            CAROL_PEER,
            "doctor-visit",
            &master,
            1,
        );
        assert_ne!(salt_bob, salt_carol);

        let secret_bob = [0x31u8; 32];
        let secret_carol = [0x32u8; 32];

        let rec_bob = vault
            .enroll_relationship(
                make_enrollment_request(BOB_PEER, "family-call", salt_bob, secret_bob),
                &binder,
            )
            .unwrap();
        let rec_carol = vault
            .enroll_relationship(
                make_enrollment_request(CAROL_PEER, "doctor-visit", salt_carol, secret_carol),
                &binder,
            )
            .unwrap();

        assert_ne!(rec_bob.r_commit_hex, rec_carol.r_commit_hex);
        assert!(rec_bob.nquin_audit.verify_parity());
        assert!(rec_carol.nquin_audit.verify_parity());

        // Attempting to reuse Bob's morph_salt for Carol must fail closed.
        let reused_err = vault
            .enroll_relationship(
                make_enrollment_request(CAROL_PEER, "other-ctx", salt_bob, secret_carol),
                &binder,
            )
            .unwrap_err();
        assert_eq!(reused_err, BioSealVaultError::ReusedMorphSalt);

        // Verify Bob's live proof succeeds and zeroizes ephemeral secret.
        let challenge = [0x5Cu8; 32];
        let mut r_probe = secret_bob;
        let ctx_bob = BioSealBindingContext {
            controller_did: ALICE_DID,
            relationship_peer_did: BOB_PEER,
            context_id: "family-call",
            morph_salt: &salt_bob,
        };
        let mut proof_bob = LiveBioSealProof::from_reproduced_secret(
            &ctx_bob,
            q_hash_fnv1a(ALICE_DID),
            &mut r_probe,
            challenge,
            &binder,
        )
        .unwrap();
        assert_eq!(r_probe, [0u8; 32]);

        let verified = vault
            .verify_relationship(
                BOB_PEER,
                "family-call",
                BioSealConsentGate::grant_security_template(),
                &mut proof_bob,
                &challenge,
                &binder,
            )
            .unwrap();
        assert_eq!(proof_bob.reproduced_r, [0u8; 32]);
        assert_eq!(verified.posture, BlockListAccessPosture::NormalDisclosure);
        assert!(verified.nquin_audit.verify_parity());

        // Replaying Bob's proof against Carol's relationship must fail closed.
        let mut replay = LiveBioSealProof::from_reproduced_secret(
            &ctx_bob,
            q_hash_fnv1a(ALICE_DID),
            &mut secret_bob.clone(),
            challenge,
            &binder,
        )
        .unwrap();
        assert!(vault
            .verify_relationship(
                CAROL_PEER,
                "doctor-visit",
                BioSealConsentGate::grant_security_template(),
                &mut replay,
                &challenge,
                &binder,
            )
            .is_err());
    }

    #[test]
    fn instant_revocation_via_protective_blocklist_preserves_other_relationships() {
        let binder = TestBioSealKeyBinder::default();
        let mut vault = SanctuaryBioSealVault::new();
        let master = [0x88u8; 32];

        let salt_bob_call = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            BOB_PEER,
            "call",
            &master,
            1,
        );
        let salt_bob_docs = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            BOB_PEER,
            "docs",
            &master,
            1,
        );
        let salt_carol = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID,
            CAROL_PEER,
            "call",
            &master,
            1,
        );

        let r_bob1 = [0x61u8; 32];
        let r_bob2 = [0x62u8; 32];
        let r_carol = [0x63u8; 32];

        vault
            .enroll_relationship(
                make_enrollment_request(BOB_PEER, "call", salt_bob_call, r_bob1),
                &binder,
            )
            .unwrap();
        vault
            .enroll_relationship(
                make_enrollment_request(BOB_PEER, "docs", salt_bob_docs, r_bob2),
                &binder,
            )
            .unwrap();
        vault
            .enroll_relationship(
                make_enrollment_request(CAROL_PEER, "call", salt_carol, r_carol),
                &binder,
            )
            .unwrap();
        assert_eq!(vault.active_count(), 3);

        // Apply ProtectiveBlockList to Bob -> wipes all Bob morph_salts & blocks acp:deny.
        let wiped = vault.apply_protective_blocklist(BOB_PEER, "safety-block", 1_765_001_000);
        assert_eq!(wiped, 2);
        assert_eq!(vault.active_count(), 1);
        assert_eq!(
            vault.protective_blocklist.acp_rule_precedence(BOB_PEER),
            "acp:deny"
        );
        assert!(!vault.protective_blocklist.public_agent_fallback_enabled());
        assert_eq!(
            vault.protective_blocklist.response_posture(BOB_PEER),
            BlockListAccessPosture::GenericArtworkOnly
        );

        let rec_bob = vault.get_record(BOB_PEER, "call").unwrap();
        assert!(rec_bob.active_morph_salt().is_none());
        assert!(rec_bob.helper_data_p.is_empty());
        assert_eq!(rec_bob.r_commit, [0u8; 32]);
        assert!(matches!(
            rec_bob.status,
            RelationshipSealStatus::Revoked {
                reason: RevocationReason::ProtectiveBlockListAdded,
                ..
            }
        ));

        // Verification and re-enrollment for blocked Bob fail closed.
        let challenge = [0xCCu8; 32];
        let mut r_probe_bob = r_bob1;
        let ctx_bob_call = BioSealBindingContext {
            controller_did: ALICE_DID,
            relationship_peer_did: BOB_PEER,
            context_id: "call",
            morph_salt: &salt_bob_call,
        };
        let mut proof_bob = LiveBioSealProof::from_reproduced_secret(
            &ctx_bob_call,
            q_hash_fnv1a(ALICE_DID),
            &mut r_probe_bob,
            challenge,
            &binder,
        )
        .unwrap();
        assert!(matches!(
            vault.verify_relationship(
                BOB_PEER,
                "call",
                BioSealConsentGate::grant_security_template(),
                &mut proof_bob,
                &challenge,
                &binder,
            ),
            Err(BioSealVaultError::BlockedByProtectiveBlockList(_))
        ));

        let fresh_salt = [0xEFu8; 32];
        assert!(matches!(
            vault.enroll_relationship(
                make_enrollment_request(BOB_PEER, "new", fresh_salt, [0x64u8; 32]),
                &binder,
            ),
            Err(BioSealVaultError::BlockedByProtectiveBlockList(_))
        ));

        // Carol's relationship remains completely unaffected and verifies normally.
        let mut r_probe_carol = r_carol;
        let ctx_carol_call = BioSealBindingContext {
            controller_did: ALICE_DID,
            relationship_peer_did: CAROL_PEER,
            context_id: "call",
            morph_salt: &salt_carol,
        };
        let mut proof_carol = LiveBioSealProof::from_reproduced_secret(
            &ctx_carol_call,
            q_hash_fnv1a(ALICE_DID),
            &mut r_probe_carol,
            challenge,
            &binder,
        )
        .unwrap();
        let carol_receipt = vault
            .verify_relationship(
                CAROL_PEER,
                "call",
                BioSealConsentGate::grant_security_template(),
                &mut proof_carol,
                &challenge,
                &binder,
            )
            .expect("unrelated relationship Carol must verify normally after Bob revocation");
        assert_eq!(
            carol_receipt.posture,
            BlockListAccessPosture::NormalDisclosure
        );
    }

    #[test]
    fn explicit_revoke_context_and_serde_tamper_checks() {
        let binder = TestBioSealKeyBinder::default();
        let mut vault = SanctuaryBioSealVault::new();
        let master = [0x91u8; 32];
        let s1 = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID, BOB_PEER, "ctx-1", &master, 1,
        );
        let s2 = SanctuaryBioSealVault::derive_relationship_morph_salt(
            ALICE_DID, BOB_PEER, "ctx-2", &master, 1,
        );
        let r1 = [0xA1u8; 32];
        let r2 = [0xA2u8; 32];

        vault
            .enroll_relationship(make_enrollment_request(BOB_PEER, "ctx-1", s1, r1), &binder)
            .unwrap();
        vault
            .enroll_relationship(make_enrollment_request(BOB_PEER, "ctx-2", s2, r2), &binder)
            .unwrap();

        // Revoke only ctx-1; ctx-2 remains active and verifies normally.
        vault.revoke_relationship_context(BOB_PEER, "ctx-1", 42).unwrap();
        assert_eq!(vault.active_count(), 1);
        assert!(vault.get_record(BOB_PEER, "ctx-1").unwrap().active_morph_salt().is_none());

        let challenge = [0xEEu8; 32];
        let mut r2_buf = r2;
        let ctx2 = BioSealBindingContext {
            controller_did: ALICE_DID,
            relationship_peer_did: BOB_PEER,
            context_id: "ctx-2",
            morph_salt: &s2,
        };
        let mut proof2 = LiveBioSealProof::from_reproduced_secret(
            &ctx2,
            q_hash_fnv1a(ALICE_DID),
            &mut r2_buf,
            challenge,
            &binder,
        )
        .unwrap();
        assert!(vault
            .verify_relationship(
                BOB_PEER,
                "ctx-2",
                BioSealConsentGate::grant_security_template(),
                &mut proof2,
                &challenge,
                &binder,
            )
            .is_ok());

        // Revoke all remaining contexts for BOB_PEER.
        assert_eq!(vault.revoke_relationship(BOB_PEER, 43), 2);
        assert_eq!(vault.active_count(), 0);

        // JSON serialization enforces raw_template_export_permitted = false.
        let rec_json = serde_json::to_string(vault.get_record(BOB_PEER, "ctx-2").unwrap()).unwrap();
        assert!(rec_json.contains("\"raw_template_export_permitted\":false"));
        let tampered_json = rec_json.replace(
            "\"raw_template_export_permitted\":false",
            "\"raw_template_export_permitted\":true",
        );
        assert!(serde_json::from_str::<BioSealRecord>(&tampered_json).is_err());
    }
}
