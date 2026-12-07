//! `AnchorAuraPolicyGate`, Hard `acp:deny` / `acp:noneOf` Precedence, and
//! Constant-Time Byte-Identical `GenericArtworkOnly` Anti-Stalker Fallback (`WP-ANCHOR-09`).
//!
//! Governance & Jurisprudence (`physical-anchor-custody.n3`, `physical-anchor-custody.shacl.n3`):
//! - Whenever ANY [`ProtectiveBlockList`] entry (or `acp:noneOf` restriction) is active,
//!   unauthenticated `acp:PublicAgent` social lenses are automatically disabled
//!   (`public_agent_fallback_enabled() == false`), closing logged-out "burner" scan bypasses.
//! - Hard `acp:deny` / `acp:noneOf` precedence always overrides allow-lists (`acp:anyOf`) and
//!   `acp:PublicAgent`.
//! - Denied, blocked, `noneOf`-excluded, and unauthenticated adversarial scans return a
//!   **fixed-size (512-byte), byte-identical, constant-time `GenericArtworkOnly` response**
//!   that never confirms target ownership or block-list membership.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use std::collections::BTreeSet;

use qap_format_core::{compute_entry_digest32, q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use crate::sanctuary_bioseal::{ct_eq_32, BlockListAccessPosture, ProtectiveBlockList};

use super::six_stage_fsm::{validate_did_qi, CustodyLifecycleError};

/// Fixed byte length for every external AR / Aura scan packet (`512` bytes).
pub const AURA_FIXED_RESPONSE_BYTES: usize = 512;

const AURA_WIRE_MAGIC: [u8; 8] = *b"AURA0512";
const DOMAIN_POLICY_DID: &[u8] = b"AURA-POLICY-DID-V1\0";
const DOMAIN_ANON_CALLER: &[u8] = b"AURA-ANON-CALLER-V1\0";
const DOMAIN_PACKET_DIGEST: &[u8] = b"AURA-PACKET-DIGEST-V1\0";

/// Fixed-size (512-byte) external AR / Aura response emitted to a scanner.
///
/// For all blocked, denied, `noneOf`-excluded, or unauthenticated-while-restricted scans,
/// every byte of `raw` is deterministically identical and derived solely from public artwork
/// metadata — never leaking target ownership, `custodian_did`, or block-list status.
#[derive(Clone, PartialEq, Eq)]
pub struct AuraExternalScanPacket {
    pub raw: [u8; AURA_FIXED_RESPONSE_BYTES],
}

impl std::fmt::Debug for AuraExternalScanPacket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuraExternalScanPacket")
            .field("len", &self.raw.len())
            .field("posture_byte", &self.raw[8])
            .finish()
    }
}

impl AuraExternalScanPacket {
    pub const fn as_bytes(&self) -> &[u8; AURA_FIXED_RESPONSE_BYTES] {
        &self.raw
    }

    pub const fn posture_tag(&self) -> u8 {
        self.raw[8]
    }

    pub fn artwork_title(&self) -> String {
        read_padded_utf8(&self.raw[9..73])
    }

    pub fn artwork_creator(&self) -> String {
        read_padded_utf8(&self.raw[73..137])
    }

    pub fn payload_summary(&self) -> String {
        read_padded_utf8(&self.raw[137..393])
    }
}

/// Complete policy evaluation output: `external_packet` goes to the scanner;
/// `internal_audit_nquin` remains private inside the Sanctuary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuraScanOutcome {
    pub posture: BlockListAccessPosture,
    pub external_packet: AuraExternalScanPacket,
    pub public_agent_enabled: bool,
    pub acp_rule_precedence: &'static str,
    pub internal_audit_nquin: NQuin48,
}

/// Solid-compatible ACP policy gate protecting a physical artifact's Aura / AR social lenses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnchorAuraPolicyGate {
    pub artifact_id: String,
    pub custodian_did: String,
    pub generic_artwork_title: String,
    pub generic_artwork_creator: String,
    pub generic_artwork_description: String,
    pub social_lens_summary: String,
    pub public_agent_social_lens_requested: bool,
    pub protective_blocklist: ProtectiveBlockList,
    pub none_of_dids: BTreeSet<String>,
    pub allowed_social_dids: BTreeSet<String>,
    pub duress_cover_active: bool,
}

impl AnchorAuraPolicyGate {
    pub fn new(
        artifact_id: &str,
        custodian_did: &str,
        generic_artwork_title: &str,
        generic_artwork_creator: &str,
        generic_artwork_description: &str,
        social_lens_summary: &str,
    ) -> Result<Self, CustodyLifecycleError> {
        validate_did_qi(custodian_did)?;
        if artifact_id.trim().is_empty() || generic_artwork_title.trim().is_empty() {
            return Err(CustodyLifecycleError::InvalidPhysicalAnchor(
                "artifact_id and generic_artwork_title must be non-empty".to_string(),
            ));
        }
        Ok(Self {
            artifact_id: artifact_id.to_string(),
            custodian_did: custodian_did.to_string(),
            generic_artwork_title: generic_artwork_title.to_string(),
            generic_artwork_creator: generic_artwork_creator.to_string(),
            generic_artwork_description: generic_artwork_description.to_string(),
            social_lens_summary: social_lens_summary.to_string(),
            public_agent_social_lens_requested: true,
            protective_blocklist: ProtectiveBlockList::default(),
            none_of_dids: BTreeSet::new(),
            allowed_social_dids: BTreeSet::new(),
            duress_cover_active: false,
        })
    }

    /// Add an adversary/peer to [`ProtectiveBlockList`] (`acp:deny` precedence).
    /// Immediately auto-disables `acp:PublicAgent` social fallback.
    pub fn add_protective_block(&mut self, peer_did: &str, reason: &str, epoch_unix: u64) {
        self.protective_blocklist
            .block_peer(peer_did, reason, epoch_unix);
    }

    /// Add a peer to the `acp:noneOf` exclusion set (also disables `acp:PublicAgent`).
    pub fn add_none_of_exclusion(&mut self, peer_did: &str) {
        self.none_of_dids.insert(peer_did.to_string());
    }

    /// Grant explicit `acp:anyOf` social-lens permission to a trusted authenticated peer.
    /// Hard `acp:deny` / `acp:noneOf` still overrides this list if the peer is ever blocked.
    pub fn allow_trusted_social_peer(&mut self, peer_did: &str) -> Result<(), CustodyLifecycleError> {
        validate_did_qi(peer_did)?;
        self.allowed_social_dids.insert(peer_did.to_string());
        Ok(())
    }

    /// Returns `true` ONLY when `public_agent_social_lens_requested == true`,
    /// `ProtectiveBlockList` is empty, `none_of_dids` is empty, and duress cover is inactive.
    pub fn public_agent_fallback_enabled(&self) -> bool {
        self.public_agent_social_lens_requested
            && self.protective_blocklist.public_agent_fallback_enabled()
            && self.none_of_dids.is_empty()
            && !self.duress_cover_active
    }

    /// Constant-time evaluation of an incoming Aura/AR scan.
    ///
    /// - Traverses all `ProtectiveBlockList`, `acp:noneOf`, and `acp:anyOf` entries without
    ///   short-circuiting.
    /// - Automatically disables unauthenticated `acp:PublicAgent` when any `ProtectiveBlockList`
    ///   (or `acp:noneOf`) entry is active.
    /// - Selects between `GenericArtworkOnly` and `SocialLens` via branchless 512-byte masking.
    #[inline(never)]
    pub fn evaluate_scan(&self, caller_did: Option<&str>, epoch_unix: u64) -> AuraScanOutcome {
        let (is_auth, caller_digest) = match caller_did {
            Some(did) => (1u8, hash_policy_did(did)),
            None => (0u8, compute_entry_digest32(DOMAIN_ANON_CALLER)),
        };

        let mut deny_hit = 0u8;
        for blocked_did in self.protective_blocklist.entries.keys() {
            let entry_digest = hash_policy_did(blocked_did);
            deny_hit |= u8::from(ct_eq_32(&caller_digest, &entry_digest));
        }
        for excluded_did in &self.none_of_dids {
            let entry_digest = hash_policy_did(excluded_did);
            deny_hit |= u8::from(ct_eq_32(&caller_digest, &entry_digest));
        }

        let mut allow_hit = 0u8;
        for allowed_did in &self.allowed_social_dids {
            let entry_digest = hash_policy_did(allowed_did);
            allow_hit |= u8::from(ct_eq_32(&caller_digest, &entry_digest));
        }

        let blocklist_active = u8::from(self.protective_blocklist.block_list_active());
        let none_of_active = u8::from(!self.none_of_dids.is_empty());
        let duress_active = u8::from(self.duress_cover_active);
        let any_restriction = blocklist_active | none_of_active | duress_active;

        let public_agent_enabled_u8 =
            u8::from(self.public_agent_social_lens_requested) & (1 ^ any_restriction);

        let social_for_auth = is_auth & (allow_hit | public_agent_enabled_u8);
        let social_for_public = (1 ^ is_auth) & public_agent_enabled_u8;
        let grant_social_lens =
            (1 ^ deny_hit) & (1 ^ duress_active) & (social_for_auth | social_for_public);

        let generic_buf = encode_aura_fixed_packet(
            0x01,
            &self.generic_artwork_title,
            &self.generic_artwork_creator,
            &self.generic_artwork_description,
        );
        let social_buf = encode_aura_fixed_packet(
            0x02,
            &self.generic_artwork_title,
            &self.generic_artwork_creator,
            &self.social_lens_summary,
        );
        let selected_raw = ct_select_512(grant_social_lens, &social_buf, &generic_buf);

        let posture = if grant_social_lens == 1 {
            BlockListAccessPosture::NormalDisclosure
        } else {
            BlockListAccessPosture::GenericArtworkOnly
        };

        let acp_rule_precedence = if deny_hit == 1 || any_restriction == 1 {
            "acp:deny"
        } else if grant_social_lens == 1 {
            "acp:allow"
        } else {
            "acp:deny"
        };

        let internal_audit_nquin = NQuin48::new(
            q_hash_u64(&self.artifact_id),
            q_hash_u64("custody:responsePosture"),
            q_hash_u64(if grant_social_lens == 1 {
                "custody:NormalDisclosure"
            } else {
                "custody:GenericArtworkOnly"
            }),
            q_hash_u64(caller_did.unwrap_or("acp:PublicAgent")),
            epoch_unix,
        );

        AuraScanOutcome {
            posture,
            external_packet: AuraExternalScanPacket { raw: selected_raw },
            public_agent_enabled: public_agent_enabled_u8 == 1,
            acp_rule_precedence,
            internal_audit_nquin,
        }
    }
}

fn hash_policy_did(did: &str) -> [u8; 32] {
    let mut buf = Vec::with_capacity(DOMAIN_POLICY_DID.len() + did.len());
    buf.extend_from_slice(DOMAIN_POLICY_DID);
    buf.extend_from_slice(did.as_bytes());
    compute_entry_digest32(&buf)
}

fn encode_aura_fixed_packet(
    posture_tag: u8,
    title: &str,
    creator: &str,
    summary: &str,
) -> [u8; AURA_FIXED_RESPONSE_BYTES] {
    let mut raw = [0u8; AURA_FIXED_RESPONSE_BYTES];
    raw[0..8].copy_from_slice(&AURA_WIRE_MAGIC);
    raw[8] = posture_tag;
    write_padded_utf8(&mut raw[9..73], title);
    write_padded_utf8(&mut raw[73..137], creator);
    write_padded_utf8(&mut raw[137..393], summary);

    let mut d_in = Vec::with_capacity(DOMAIN_PACKET_DIGEST.len() + 393);
    d_in.extend_from_slice(DOMAIN_PACKET_DIGEST);
    d_in.extend_from_slice(&raw[0..393]);
    let digest = compute_entry_digest32(&d_in);
    raw[393..425].copy_from_slice(&digest);
    raw
}

fn write_padded_utf8(dst: &mut [u8], text: &str) {
    let bytes = text.as_bytes();
    let mut len = bytes.len().min(dst.len());
    while len > 0 && !text.is_char_boundary(len) {
        len -= 1;
    }
    dst[..len].copy_from_slice(&bytes[..len]);
}

fn read_padded_utf8(src: &[u8]) -> String {
    let end = src.iter().position(|&b| b == 0).unwrap_or(src.len());
    String::from_utf8_lossy(&src[..end]).into_owned()
}

#[inline(never)]
fn ct_select_512(
    choose_a: u8,
    a: &[u8; AURA_FIXED_RESPONSE_BYTES],
    b: &[u8; AURA_FIXED_RESPONSE_BYTES],
) -> [u8; AURA_FIXED_RESPONSE_BYTES] {
    let mask = 0u8.wrapping_sub(choose_a & 1);
    let mut out = [0u8; AURA_FIXED_RESPONSE_BYTES];
    for i in 0..AURA_FIXED_RESPONSE_BYTES {
        out[i] = (a[i] & mask) | (b[i] & !mask);
    }
    out
}
