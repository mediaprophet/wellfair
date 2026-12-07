//! Australian Consumer Law (ACL) s 100(4) Private Receipts, UNTP DPP Local Join,
//! Price-Blinded Gift Warranty Vouchers, and Zero-Telemetry Pull-Based Recall Checker (`WP-ANCHOR-09`).
//!
//! Governance & Jurisprudence (`physical-anchor-custody.n3`, `physical-anchor-custody.shacl.n3`):
//! - Private ACL s 100(4) receipts (`supplier_name`, `supplier_abn_acn`, `supply_date_iso`,
//!   `item_description`, `price_paid_cents`, `currency`, `sale_commitment_c_i`, `untp_passport_uri`)
//!   are joined locally inside the buyer's WellFair Sanctuary without exposing raw `Anchor_i` to POS.
//! - [`derive_price_blinded_gift_voucher`] proves `supply_date_iso`, `supplier_abn_acn`, and batch
//!   authenticity (`batch_merkle_root`) while blinding `price_paid_cents`.
//! - [`check_local_safety_recalls`] pulls signed `SafetyRecallBulletin` notices and checks
//!   `batch_id` purely locally with zero outbound telemetry.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use qap_format_core::{compute_entry_digest32, hex_encode, q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use crate::sanctuary_bioseal::{ct_eq_32, zeroize_bytes};

use super::six_stage_fsm::{
    push_len_bytes, push_len_str, validate_did_qi, AnchorPqcProvider, CustodyLifecycleError,
    CustodyRecord, PhysicalAnchorSpec, Seed32ZeroizeGuard,
};

pub const QECP_DOMAIN_ACL_GIFT_VOUCHER: &str = "ACL-PRICE-BLINDED-GIFT-VOUCHER-V1";
pub const QECP_DOMAIN_RECALL_BULLETIN: &str = "ACL-SAFETY-RECALL-BULLETIN-V1";

const DOMAIN_PRICE_BLIND_COMMIT: &[u8] = b"ACL-PRICE-BLIND-COMMIT-V1\0";

/// Statutory Australian Consumer Law s 100(4) Proof-of-Transaction receipt bound to `sale_commitment_c_i`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AclSection100Receipt {
    pub receipt_id: String,
    pub supplier_name: String,
    pub supplier_abn_acn: String,
    pub supply_date_iso: String,
    pub item_description: String,
    pub price_paid_cents: u64,
    pub currency: String,
    pub sale_commitment_c_i: [u8; 32],
    pub untp_passport_uri: String,
    pub batch_id: String,
    pub pos_did: String,
}

impl AclSection100Receipt {
    /// Fail-closed validation mirroring `custody:AclSection100ReceiptShape`.
    pub fn validate(&self) -> Result<(), CustodyLifecycleError> {
        if self.receipt_id.trim().is_empty() {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "receipt_id cannot be empty".to_string(),
            ));
        }
        if self.supplier_name.trim().is_empty() {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "ACL s 100(4) requires supplier_name".to_string(),
            ));
        }
        validate_abn_or_acn(&self.supplier_abn_acn)?;
        validate_iso_date(&self.supply_date_iso)?;
        if self.item_description.trim().is_empty() {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "ACL s 100(4) requires item_description".to_string(),
            ));
        }
        if self.currency.trim().len() != 3 || !self.currency.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "currency must be a 3-letter ISO 4217 code (e.g. AUD)".to_string(),
            ));
        }
        if self.sale_commitment_c_i == [0u8; 32] {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "sale_commitment_c_i cannot be all-zero".to_string(),
            ));
        }
        validate_uri(&self.untp_passport_uri, "untp_passport_uri")?;
        if self.batch_id.trim().is_empty() {
            return Err(CustodyLifecycleError::ReceiptValidationFailed(
                "batch_id cannot be empty".to_string(),
            ));
        }
        validate_did_qi(&self.pos_did)?;
        Ok(())
    }
}

/// Locally joined warranty & product-passport dossier held privately in WellFair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocallyJoinedWarrantyDossier {
    pub item_id: String,
    pub anchor_digest_hex: String,
    pub receipt_id: String,
    pub supplier_name: String,
    pub supplier_abn_acn: String,
    pub supply_date_iso: String,
    pub batch_id: String,
    pub untp_passport_uri: String,
    pub sale_commitment_c_i: [u8; 32],
    pub nquin_audit: NQuin48,
}

/// Joins an [`AclSection100Receipt`] with the buyer's [`CustodyRecord`] and physical anchor
/// purely inside the local WellFair Sanctuary, never exposing `Anchor_i` or `item_salt` to POS.
pub fn join_acl_receipt_locally(
    receipt: &AclSection100Receipt,
    custody: &CustodyRecord,
    anchor: &PhysicalAnchorSpec,
    item_salt: &mut [u8; 32],
    joined_at_unix: u64,
    pqc: &dyn AnchorPqcProvider,
) -> Result<LocallyJoinedWarrantyDossier, CustodyLifecycleError> {
    let _salt_guard = Seed32ZeroizeGuard(item_salt);
    receipt.validate()?;
    let anchor_bytes = anchor.to_canonical_bytes()?;
    let anchor_digest_hex = anchor.canonical_digest_hex()?;
    if anchor_digest_hex != custody.anchor_digest_hex {
        return Err(CustodyLifecycleError::InvalidPhysicalAnchor(
            "physical anchor does not match custody record".to_string(),
        ));
    }

    let recomputed_c_i = pqc.commit_anchor(&anchor_bytes, _salt_guard.0)?;
    if !ct_eq_32(&recomputed_c_i, &receipt.sale_commitment_c_i)
        || !ct_eq_32(&recomputed_c_i, &custody.sale_commitment_c_i)
    {
        return Err(CustodyLifecycleError::CommitmentMismatch);
    }

    let nquin_audit = NQuin48::new(
        q_hash_u64(&custody.item_id),
        q_hash_u64("custody:linkedUntpPassport"),
        q_hash_u64(&receipt.untp_passport_uri),
        q_hash_u64(&receipt.receipt_id),
        joined_at_unix,
    );

    Ok(LocallyJoinedWarrantyDossier {
        item_id: custody.item_id.clone(),
        anchor_digest_hex,
        receipt_id: receipt.receipt_id.clone(),
        supplier_name: receipt.supplier_name.clone(),
        supplier_abn_acn: receipt.supplier_abn_acn.clone(),
        supply_date_iso: receipt.supply_date_iso.clone(),
        batch_id: receipt.batch_id.clone(),
        untp_passport_uri: receipt.untp_passport_uri.clone(),
        sale_commitment_c_i: recomputed_c_i,
        nquin_audit,
    })
}

// ---------------------------------------------------------------------------
// Price-Blinded Gift Warranty Voucher
// ---------------------------------------------------------------------------

/// Selective-disclosure gift warranty voucher proving valid `supply_date`, `supplier_abn_acn`,
/// and batch authenticity while blinding `price_paid_cents` and currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceBlindedGiftVoucher {
    pub voucher_id: String,
    pub supplier_name: String,
    pub supplier_abn_acn: String,
    pub supply_date_iso: String,
    pub item_description: String,
    pub sale_commitment_c_i: [u8; 32],
    pub untp_passport_uri: String,
    pub batch_id: String,
    pub batch_merkle_root: [u8; 32],
    pub price_commitment: [u8; 32],
    pub voucher_issuer_did: String,
    pub voucher_issuer_pk: Vec<u8>,
    pub voucher_signature: Vec<u8>,
    pub nquin_audit: NQuin48,
}

impl PriceBlindedGiftVoucher {
    /// Optional late-stage reveal helper (e.g. if statutory refund requires original price proof).
    pub fn verify_revealed_price(
        &self,
        price_paid_cents: u64,
        currency: &str,
        price_blinding_salt: &[u8; 32],
    ) -> bool {
        if *price_blinding_salt == [0u8; 32] {
            return false;
        }
        let expected = compute_price_commitment(price_paid_cents, currency, price_blinding_salt);
        ct_eq_32(&expected, &self.price_commitment)
    }
}

/// Derive a price-blinded gift voucher from an [`AclSection100Receipt`], volatile-zeroizing
/// `price_blinding_salt` before returning.
pub fn derive_price_blinded_gift_voucher(
    receipt: &AclSection100Receipt,
    voucher_id: &str,
    batch_merkle_root: &[u8; 32],
    price_blinding_salt: &mut [u8; 32],
    voucher_issuer_did: &str,
    issued_epoch_unix: u64,
    pqc: &dyn AnchorPqcProvider,
) -> Result<PriceBlindedGiftVoucher, CustodyLifecycleError> {
    let _salt_guard = Seed32ZeroizeGuard(price_blinding_salt);
    receipt.validate()?;
    validate_did_qi(voucher_issuer_did)?;
    if voucher_id.trim().is_empty() {
        return Err(CustodyLifecycleError::ReceiptValidationFailed(
            "voucher_id cannot be empty".to_string(),
        ));
    }
    if *_salt_guard.0 == [0u8; 32] {
        return Err(CustodyLifecycleError::InvalidSalt);
    }
    if *batch_merkle_root == [0u8; 32] {
        return Err(CustodyLifecycleError::MerkleVerificationFailed(
            "batch_merkle_root cannot be all-zero".to_string(),
        ));
    }

    let price_commitment =
        compute_price_commitment(receipt.price_paid_cents, &receipt.currency, _salt_guard.0);
    let issuer_pk = pqc.derive_did_public_key(voucher_issuer_did)?;
    let transcript = encode_gift_voucher_transcript(
        voucher_id,
        &receipt.supplier_name,
        &receipt.supplier_abn_acn,
        &receipt.supply_date_iso,
        &receipt.item_description,
        &receipt.sale_commitment_c_i,
        &receipt.untp_passport_uri,
        &receipt.batch_id,
        batch_merkle_root,
        &price_commitment,
        voucher_issuer_did,
    );
    let voucher_signature =
        pqc.sign_did_proof(voucher_issuer_did, QECP_DOMAIN_ACL_GIFT_VOUCHER, &transcript)?;

    let nquin_audit = NQuin48::new(
        q_hash_u64(voucher_id),
        q_hash_u64("custody:priceBlindedGiftVoucher"),
        q_hash_u64(&receipt.batch_id),
        q_hash_u64(&hex_encode(&price_commitment)),
        issued_epoch_unix,
    );

    Ok(PriceBlindedGiftVoucher {
        voucher_id: voucher_id.to_string(),
        supplier_name: receipt.supplier_name.clone(),
        supplier_abn_acn: receipt.supplier_abn_acn.clone(),
        supply_date_iso: receipt.supply_date_iso.clone(),
        item_description: receipt.item_description.clone(),
        sale_commitment_c_i: receipt.sale_commitment_c_i,
        untp_passport_uri: receipt.untp_passport_uri.clone(),
        batch_id: receipt.batch_id.clone(),
        batch_merkle_root: *batch_merkle_root,
        price_commitment,
        voucher_issuer_did: voucher_issuer_did.to_string(),
        voucher_issuer_pk: issuer_pk,
        voucher_signature,
        nquin_audit,
    })
}

/// Fail-closed verification of a [`PriceBlindedGiftVoucher`] against an expected batch Merkle root.
pub fn verify_price_blinded_gift_voucher(
    voucher: &PriceBlindedGiftVoucher,
    expected_batch_merkle_root: &[u8; 32],
    pqc: &dyn AnchorPqcProvider,
) -> Result<(), CustodyLifecycleError> {
    if voucher.voucher_id.trim().is_empty()
        || voucher.supplier_name.trim().is_empty()
        || voucher.item_description.trim().is_empty()
        || voucher.batch_id.trim().is_empty()
    {
        return Err(CustodyLifecycleError::PriceDisclosureVerificationFailed);
    }
    validate_abn_or_acn(&voucher.supplier_abn_acn)?;
    validate_iso_date(&voucher.supply_date_iso)?;
    validate_uri(&voucher.untp_passport_uri, "untp_passport_uri")?;
    if !ct_eq_32(&voucher.batch_merkle_root, expected_batch_merkle_root) {
        return Err(CustodyLifecycleError::PriceDisclosureVerificationFailed);
    }

    let transcript = encode_gift_voucher_transcript(
        &voucher.voucher_id,
        &voucher.supplier_name,
        &voucher.supplier_abn_acn,
        &voucher.supply_date_iso,
        &voucher.item_description,
        &voucher.sale_commitment_c_i,
        &voucher.untp_passport_uri,
        &voucher.batch_id,
        &voucher.batch_merkle_root,
        &voucher.price_commitment,
        &voucher.voucher_issuer_did,
    );
    pqc.verify_did_proof(
        &voucher.voucher_issuer_did,
        Some(&voucher.voucher_issuer_pk),
        QECP_DOMAIN_ACL_GIFT_VOUCHER,
        &transcript,
        &voucher.voucher_signature,
    )
    .map(|_| ())
    .map_err(|_| CustodyLifecycleError::PriceDisclosureVerificationFailed)
}

// ---------------------------------------------------------------------------
// Pull-Based Local `batch_id` Safety Recall Checker (Zero Outbound Telemetry)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecallSeverity {
    Advisory,
    UrgentStopUse,
    CriticalSafetyHazard,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchSafetyRecallNotice {
    pub notice_id: String,
    pub batch_id: String,
    pub severity: RecallSeverity,
    pub hazard_summary: String,
    pub remedy_instruction: String,
    pub issued_date_iso: String,
    pub recall_authority_uri: String,
}

/// Signed pull-feed safety recall bulletin evaluated purely locally inside WellFair.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyRecallBulletin {
    pub bulletin_id: String,
    pub published_at_unix: u64,
    pub authority_did: String,
    pub authority_pk: Vec<u8>,
    pub notices: Vec<BatchSafetyRecallNotice>,
    pub bulletin_signature: Vec<u8>,
}

impl SafetyRecallBulletin {
    pub fn build_signed(
        bulletin_id: &str,
        published_at_unix: u64,
        authority_did: &str,
        notices: Vec<BatchSafetyRecallNotice>,
        pqc: &dyn AnchorPqcProvider,
    ) -> Result<Self, CustodyLifecycleError> {
        validate_did_qi(authority_did)?;
        if bulletin_id.trim().is_empty() {
            return Err(CustodyLifecycleError::RecallBulletinInvalid(
                "bulletin_id cannot be empty".to_string(),
            ));
        }
        let authority_pk = pqc.derive_did_public_key(authority_did)?;
        let payload =
            encode_recall_bulletin_payload(bulletin_id, published_at_unix, authority_did, &notices);
        let bulletin_signature =
            pqc.sign_did_proof(authority_did, QECP_DOMAIN_RECALL_BULLETIN, &payload)?;
        Ok(Self {
            bulletin_id: bulletin_id.to_string(),
            published_at_unix,
            authority_did: authority_did.to_string(),
            authority_pk,
            notices,
            bulletin_signature,
        })
    }

    pub fn verify_signature(&self, pqc: &dyn AnchorPqcProvider) -> Result<(), CustodyLifecycleError> {
        let payload = encode_recall_bulletin_payload(
            &self.bulletin_id,
            self.published_at_unix,
            &self.authority_did,
            &self.notices,
        );
        pqc.verify_did_proof(
            &self.authority_did,
            Some(&self.authority_pk),
            QECP_DOMAIN_RECALL_BULLETIN,
            &payload,
            &self.bulletin_signature,
        )
        .map(|_| ())
        .map_err(|e| CustodyLifecycleError::RecallBulletinInvalid(e.to_string()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecallCheckOutcome {
    Clear {
        checked_batch_id: String,
        bulletin_id: String,
        nquin_audit: NQuin48,
    },
    RecallMatched {
        notice: BatchSafetyRecallNotice,
        bulletin_id: String,
        nquin_audit: NQuin48,
    },
}

/// Evaluates `batch_id` locally against a QECP-signed [`SafetyRecallBulletin`] with zero telemetry.
pub fn check_local_safety_recalls(
    batch_id: &str,
    sale_commitment_c_i: &[u8; 32],
    bulletin: &SafetyRecallBulletin,
    checked_at_unix: u64,
    pqc: &dyn AnchorPqcProvider,
) -> Result<RecallCheckOutcome, CustodyLifecycleError> {
    if batch_id.trim().is_empty() {
        return Err(CustodyLifecycleError::RecallBulletinInvalid(
            "batch_id cannot be empty".to_string(),
        ));
    }
    bulletin.verify_signature(pqc)?;

    if let Some(matched) = bulletin.notices.iter().find(|n| n.batch_id == batch_id) {
        let nquin_audit = NQuin48::new(
            q_hash_u64(&hex_encode(sale_commitment_c_i)),
            q_hash_u64("custody:recallAlertMatched"),
            q_hash_u64(&matched.notice_id),
            q_hash_u64(batch_id),
            checked_at_unix,
        );
        Ok(RecallCheckOutcome::RecallMatched {
            notice: matched.clone(),
            bulletin_id: bulletin.bulletin_id.clone(),
            nquin_audit,
        })
    } else {
        let nquin_audit = NQuin48::new(
            q_hash_u64(&hex_encode(sale_commitment_c_i)),
            q_hash_u64("custody:recallCheckClear"),
            q_hash_u64(&bulletin.bulletin_id),
            q_hash_u64(batch_id),
            checked_at_unix,
        );
        Ok(RecallCheckOutcome::Clear {
            checked_batch_id: batch_id.to_string(),
            bulletin_id: bulletin.bulletin_id.clone(),
            nquin_audit,
        })
    }
}

// ---------------------------------------------------------------------------
// Internal Validation & Canonical Encoders
// ---------------------------------------------------------------------------

fn validate_abn_or_acn(raw: &str) -> Result<(), CustodyLifecycleError> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix("ABN")
        .or_else(|| trimmed.strip_prefix("abn"))
        .or_else(|| trimmed.strip_prefix("ACN"))
        .or_else(|| trimmed.strip_prefix("acn"))
        .unwrap_or(trimmed);
    let digits: Vec<u8> = stripped
        .bytes()
        .filter(|b| !matches!(b, b' ' | b'-'))
        .collect();
    if !digits.iter().all(|b| b.is_ascii_digit()) || !matches!(digits.len(), 9 | 11) {
        return Err(CustodyLifecycleError::ReceiptValidationFailed(format!(
            "invalid Australian ABN/ACN identifier '{raw}' (expected 9 or 11 digits)"
        )));
    }
    Ok(())
}

fn validate_iso_date(raw: &str) -> Result<(), CustodyLifecycleError> {
    let b = raw.trim().as_bytes();
    if b.len() < 10
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || b[4] != b'-'
        || !b[5..7].iter().all(u8::is_ascii_digit)
        || b[7] != b'-'
        || !b[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(CustodyLifecycleError::ReceiptValidationFailed(format!(
            "invalid ISO-8601 supply_date_iso '{raw}'"
        )));
    }
    Ok(())
}

fn validate_uri(raw: &str, field: &str) -> Result<(), CustodyLifecycleError> {
    let t = raw.trim();
    if !(t.starts_with("https://")
        || t.starts_with("http://")
        || t.starts_with("untp://")
        || t.starts_with("qualia://"))
    {
        return Err(CustodyLifecycleError::ReceiptValidationFailed(format!(
            "{field} must be a valid URI scheme, got '{raw}'"
        )));
    }
    Ok(())
}

fn compute_price_commitment(
    price_paid_cents: u64,
    currency: &str,
    price_blinding_salt: &[u8; 32],
) -> [u8; 32] {
    let mut buf = Vec::with_capacity(DOMAIN_PRICE_BLIND_COMMIT.len() + 8 + 4 + currency.len() + 32);
    buf.extend_from_slice(DOMAIN_PRICE_BLIND_COMMIT);
    buf.extend_from_slice(&price_paid_cents.to_le_bytes());
    push_len_str(&mut buf, currency);
    buf.extend_from_slice(price_blinding_salt);
    let out = compute_entry_digest32(&buf);
    zeroize_bytes(&mut buf);
    out
}

#[allow(clippy::too_many_arguments)]
fn encode_gift_voucher_transcript(
    voucher_id: &str,
    supplier_name: &str,
    supplier_abn_acn: &str,
    supply_date_iso: &str,
    item_description: &str,
    sale_commitment_c_i: &[u8; 32],
    untp_passport_uri: &str,
    batch_id: &str,
    batch_merkle_root: &[u8; 32],
    price_commitment: &[u8; 32],
    voucher_issuer_did: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(512);
    out.extend_from_slice(b"ACL-GIFT-VOUCHER-V1\0");
    push_len_str(&mut out, voucher_id);
    push_len_str(&mut out, supplier_name);
    push_len_str(&mut out, supplier_abn_acn);
    push_len_str(&mut out, supply_date_iso);
    push_len_str(&mut out, item_description);
    out.extend_from_slice(sale_commitment_c_i);
    push_len_str(&mut out, untp_passport_uri);
    push_len_str(&mut out, batch_id);
    out.extend_from_slice(batch_merkle_root);
    out.extend_from_slice(price_commitment);
    push_len_str(&mut out, voucher_issuer_did);
    out
}

fn encode_recall_bulletin_payload(
    bulletin_id: &str,
    published_at_unix: u64,
    authority_did: &str,
    notices: &[BatchSafetyRecallNotice],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 + notices.len() * 192);
    out.extend_from_slice(b"RECALL-BULLETIN-V1\0");
    push_len_str(&mut out, bulletin_id);
    out.extend_from_slice(&published_at_unix.to_le_bytes());
    push_len_str(&mut out, authority_did);
    out.extend_from_slice(&(notices.len() as u32).to_le_bytes());
    for n in notices {
        push_len_str(&mut out, &n.notice_id);
        push_len_str(&mut out, &n.batch_id);
        let sev_byte = match n.severity {
            RecallSeverity::Advisory => 1u8,
            RecallSeverity::UrgentStopUse => 2u8,
            RecallSeverity::CriticalSafetyHazard => 3u8,
        };
        out.push(sev_byte);
        push_len_str(&mut out, &n.hazard_summary);
        push_len_str(&mut out, &n.remedy_instruction);
        push_len_str(&mut out, &n.issued_date_iso);
        push_len_str(&mut out, &n.recall_authority_uri);
        push_len_bytes(&mut out, &[]);
    }
    out
}
