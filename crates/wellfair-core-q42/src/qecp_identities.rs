//! Real Hybrid Post-Quantum QECP (`Ed25519 + ML-DSA-87`) Signing & Verification Primitives
//! for WellFair Personal Sanctuary, Evidentiary Cold Archiving, Fiduciary Credentials,
//! Negotiated Social Connections, and Mobile AVF Pocket Co-Signing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

pub use qap_format_core::{
    compute_entry_digest32, hex_decode, hex_encode, QecpAlgorithm, QecpKeypair, QecpPublicKey,
    QecpSignatureEnvelope,
};

pub const DOMAIN_WELLFAIR_QAP: &str = "WELLFAIR-QAP-V1";
pub const DOMAIN_WELLFAIR_QAR: &str = "WELLFAIR-QAR-CUSTODY-V1";
pub const DOMAIN_EVIDENCE_INTAKE: &str = "WELLFAIR-EVIDENCE-INTAKE-V1";
pub const DOMAIN_QUALIFICATION_CREDENTIAL: &str = "WELLFAIR-QUALIFICATION-V1";
pub const DOMAIN_CONNECTION_QHS1: &str = "WELLFAIR-CONNECTION-QHS1-V1";
pub const DOMAIN_PHONE_ELEVATION: &str = "WELLFAIR-PHONE-ELEVATION-V1";
pub const DOMAIN_PRIMARY_OS_MIGRATION: &str = "WELLFAIR-OS-MIGRATION-V1";

/// Computes a FIPS 180-4 SHA-256 hex digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex_encode(&compute_entry_digest32(bytes))
}

/// Derives a deterministic mathematical `Ed25519 + ML-DSA-87` keypair for a seeded Sanctuary or
/// Fiduciary identity (`ED25519_PK=32`, `ML_DSA_87_PK=2592`, `ED25519_SIG=64`, `ML_DSA_87_SIG=4627`).
pub fn identity_qecp_keypair(signer_did: &str) -> QecpKeypair {
    QecpKeypair::derive_for_identity(
        "WELLFAIR-IDENTITY-KDF-V1",
        signer_did,
        b"WELLFAIR-HUMAN-RIGHTS-SANCTUARY-2026",
    )
    .expect("derives valid Ed25519 + ML-DSA-87 keypair")
}

/// Signs `payload` with `keypair` under `domain_label` and returns the hex-encoded `QecpSignatureEnvelope`.
pub fn sign_qecp_hex(
    keypair: &QecpKeypair,
    domain_label: &str,
    signer_did: &str,
    payload: &[u8],
) -> Result<String, String> {
    Ok(keypair
        .sign_deterministic(domain_label, signer_did, payload)?
        .to_hex())
}

/// Signs `payload` using the canonical `Ed25519 + ML-DSA-87` keypair of `signer_did`.
pub fn sign_qecp_hex_for_did(
    domain_label: &str,
    signer_did: &str,
    payload: &[u8],
) -> Result<String, String> {
    let kp = identity_qecp_keypair(signer_did);
    sign_qecp_hex(&kp, domain_label, signer_did, payload)
}

/// Fail-closed cryptographic verification of a hex-encoded `QecpSignatureEnvelope` requiring
/// BOTH Ed25519 strict verification and FIPS 204 ML-DSA-87 lattice verification.
pub fn verify_qecp_hex(
    sig_hex: &str,
    domain_label: &str,
    expected_signer_did: Option<&str>,
    payload: &[u8],
) -> Result<QecpPublicKey, String> {
    let env = QecpSignatureEnvelope::from_hex(sig_hex)?;
    if let Some(expected_did) = expected_signer_did {
        if env.signer_did != expected_did {
            return Err(format!(
                "QECP signer_did mismatch: expected '{expected_did}', got '{}'",
                env.signer_did
            ));
        }
    }
    env.verify(domain_label, payload)?;
    Ok(env.public_key())
}

pub fn phone_elevation_transcript(envelope_id: &str, encrypted_payload_digest_hex: &str) -> Vec<u8> {
    format!("PHONE_ELEVATE|{envelope_id}|{encrypted_payload_digest_hex}").into_bytes()
}

pub fn sign_phone_elevation_with_keypair(
    keypair: &QecpKeypair,
    phone_owner_did: &str,
    envelope_id: &str,
    encrypted_payload_digest_hex: &str,
) -> Result<String, String> {
    let msg = phone_elevation_transcript(envelope_id, encrypted_payload_digest_hex);
    sign_qecp_hex(keypair, DOMAIN_PHONE_ELEVATION, phone_owner_did, &msg)
}

pub fn os_migration_reanchor_transcript(
    principal_did: &str,
    preserved_q42_volumes_count: usize,
    preserved_qap_packages_count: usize,
    preserved_qar_evidentiary_archives_count: usize,
) -> Vec<u8> {
    format!(
        "OS_MIGRATE_REANCHOR|{principal_did}|q42={preserved_q42_volumes_count}|qap={preserved_qap_packages_count}|qar={preserved_qar_evidentiary_archives_count}"
    )
    .into_bytes()
}

pub fn sign_os_migration_reanchor_with_keypair(
    keypair: &QecpKeypair,
    principal_did: &str,
    preserved_q42_volumes_count: usize,
    preserved_qap_packages_count: usize,
    preserved_qar_evidentiary_archives_count: usize,
) -> Result<String, String> {
    let msg = os_migration_reanchor_transcript(
        principal_did,
        preserved_q42_volumes_count,
        preserved_qap_packages_count,
        preserved_qar_evidentiary_archives_count,
    );
    sign_qecp_hex(keypair, DOMAIN_PRIMARY_OS_MIGRATION, principal_did, &msg)
}
