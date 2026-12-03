//! Child school guardianship quorum, lifelong portfolio custody, and progressive machine onboarding seat assignments.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::sanctuary_ingest::{q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use super::topology_and_seats::{FamilyVillagePersonalVps, FamilyVpsAccessOutcome};

/// A guardian-authorized educational bridge connecting a child's seat on the Family VPS
/// (`school.<child>.<family-domain>`) with an external school (`<school-domain>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildSchoolFederationBridge {
    pub bridge_id: String,
    pub child_did: String,
    pub child_display_name: String,
    pub child_school_subdomain: String,
    pub school_institution_domain: String,
    pub school_institution_name: String,
    pub approving_guardian_dids: Vec<String>,
    pub required_guardian_quorum: usize,
    pub retain_learning_claims_in_family_vps: bool,
    pub block_unconsented_commercial_or_stranger_contact: bool,
    pub active: bool,
}

impl FamilyVillagePersonalVps {
    /// Evaluates an educational interaction between an external school (`caller_school_domain`)
    /// and a child's seat (`child_did`) on the Family VPS.
    pub fn evaluate_child_school_interaction(
        &self,
        child_did: &str,
        caller_school_domain: &str,
        is_commercial_tracker_or_unverified_stranger: bool,
        now_unix: u64,
    ) -> FamilyVpsAccessOutcome {
        let make_quin = |code: u64| {
            NQuin48::new(
                q_hash_u64(child_did),
                q_hash_u64("vps:childSchoolFederationGate"),
                code,
                q_hash_u64(caller_school_domain),
                now_unix,
            )
        };

        if is_commercial_tracker_or_unverified_stranger {
            return FamilyVpsAccessOutcome::BlockedFailClosed {
                reason: "Child Protection Gate: blocked unconsented commercial tracker or unverified stranger contact with minor seat".to_string(),
                receipt_quin: make_quin(0),
            };
        }

        let Some(bridge) = self.school_bridges.iter().find(|b| {
            b.child_did == child_did
                && b.school_institution_domain
                    .eq_ignore_ascii_case(caller_school_domain)
        }) else {
            return FamilyVpsAccessOutcome::BlockedFailClosed {
                reason: format!(
                    "Child Protection Gate: domain '{caller_school_domain}' has no guardian-approved school federation bridge for '{child_did}'"
                ),
                receipt_quin: make_quin(0),
            };
        };

        if !bridge.active
            || bridge.approving_guardian_dids.len() < bridge.required_guardian_quorum
        {
            return FamilyVpsAccessOutcome::BlockedFailClosed {
                reason: format!(
                    "Child Protection Gate: school bridge '{}' lacks required parental guardian quorum ({}/{})",
                    bridge.bridge_id,
                    bridge.approving_guardian_dids.len(),
                    bridge.required_guardian_quorum
                ),
                receipt_quin: make_quin(0),
            };
        }

        FamilyVpsAccessOutcome::PermittedGuardianApprovedSchoolExchange {
            bridge_id: bridge.bridge_id.clone(),
            child_school_subdomain: bridge.child_school_subdomain.clone(),
            receipt_quin: make_quin(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnboardingConfidenceTier {
    Tier0UnverifiedGuest,
    Tier1LocalApparatusBound,
    Tier2DesktopAndMobilePaired,
    Tier3HighAssuranceMultiFactorPrincipal,
    RejectedDefinitiveCollapse,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingIdentifierEvidence {
    pub identifier_uri: String,
    pub plane: String,
    pub modality_role: String,
    pub crypto_scheme: String,
    pub attested: bool,
    pub confidence_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SharedMachineAccountAssignmentKind {
    PrimaryPersonalSanctuaryAccount { household_role: String },
    ProfessionalFiduciaryPersonaAccount {
        sector: String,
        qualification_credential_id: String,
        jurisdiction_iso: String,
    },
    CoStewardOrHousematePeerAccount { relationship_label: String },
    ChildOrSupportedDependentAccount {
        agency_stage: String,
        guardian_dids: Vec<String>,
        school_bridge_subdomain: Option<String>,
    },
    DelegatedServiceAgentRunnerAccount {
        principal_natural_person_did: String,
        delegation_agreement_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineAccountSeatAssignment {
    pub seat_id: String,
    pub machine_hostname: String,
    pub os_account_username: String,
    pub webizen_profile_slug: String,
    pub principal_did: String,
    pub display_name: String,
    pub assignment_kind: SharedMachineAccountAssignmentKind,
    pub isolated_vault_rel_path: String,
    pub dedicated_loopback_port: u16,
    pub isolated_slg_arena_mib: u16,
    pub paired_mobile_pocket_cosigner_did: Option<String>,
    pub developed_identifiers: Vec<OnboardingIdentifierEvidence>,
    pub aggregate_confidence_permille: u16,
    pub confidence_tier: OnboardingConfidenceTier,
    pub receipt_quin: NQuin48,
}

pub fn evaluate_onboarding_identifiers_confidence(
    identifiers: &[OnboardingIdentifierEvidence],
) -> (u16, OnboardingConfidenceTier) {
    let mut attested_count = 0usize;
    let mut remainder_product_ppm: u128 = 1_000_000;

    for id in identifiers {
        if id.confidence_permille == 0 || id.confidence_permille >= 1000 {
            return (0, OnboardingConfidenceTier::RejectedDefinitiveCollapse);
        }
        if id.attested {
            attested_count += 1;
            let complement = 1000u128.saturating_sub(id.confidence_permille as u128);
            remainder_product_ppm = (remainder_product_ppm * complement) / 1000;
        }
    }

    if attested_count < 2 {
        return (350, OnboardingConfidenceTier::Tier0UnverifiedGuest);
    }

    let agg_permille = (1_000_000u128.saturating_sub(remainder_product_ppm) / 1000)
        .clamp(1, 999) as u16;

    let tier = if attested_count >= 4 && agg_permille >= 960 {
        OnboardingConfidenceTier::Tier3HighAssuranceMultiFactorPrincipal
    } else if attested_count >= 3 && agg_permille >= 880 {
        OnboardingConfidenceTier::Tier2DesktopAndMobilePaired
    } else if attested_count >= 2 && agg_permille >= 700 {
        OnboardingConfidenceTier::Tier1LocalApparatusBound
    } else {
        OnboardingConfidenceTier::Tier0UnverifiedGuest
    };

    (agg_permille, tier)
}

pub fn build_seeded_machine_onboarding_account_assignments() -> Vec<MachineAccountSeatAssignment> {
    let hostname = "mercer-homestead-workstation";
    let anvil_uri = "did:q42:anvil:10de-2684-99a1e4c2b7d01122";

    let make_seat = |seat_id: &str,
                     os_user: &str,
                     profile_slug: &str,
                     principal_did: &str,
                     display_name: &str,
                     assignment_kind: SharedMachineAccountAssignmentKind,
                     port: u16,
                     mobile_did: Option<&str>,
                     developed_identifiers: Vec<OnboardingIdentifierEvidence>|
     -> MachineAccountSeatAssignment {
        let (agg_permille, tier) =
            evaluate_onboarding_identifiers_confidence(&developed_identifiers);
        let receipt_quin = NQuin48::new(
            q_hash_u64(seat_id),
            q_hash_u64("onboarding:machineAccountSeatAssigned"),
            q_hash_u64(principal_did),
            q_hash_u64(profile_slug),
            agg_permille as u64,
        );
        MachineAccountSeatAssignment {
            seat_id: seat_id.to_string(),
            machine_hostname: hostname.to_string(),
            os_account_username: os_user.to_string(),
            webizen_profile_slug: profile_slug.to_string(),
            principal_did: principal_did.to_string(),
            display_name: display_name.to_string(),
            assignment_kind,
            isolated_vault_rel_path: format!(
                "/var/lib/webizen-host/sanctuary/seats/{profile_slug}/sanctuary_vault.cbor"
            ),
            dedicated_loopback_port: port,
            isolated_slg_arena_mib: 42,
            paired_mobile_pocket_cosigner_did: mobile_did.map(str::to_string),
            developed_identifiers,
            aggregate_confidence_permille: agg_permille,
            confidence_tier: tier,
            receipt_quin,
        }
    };

    vec![
        make_seat(
            "MACHINE-SEAT-01-ALEX-PERSONAL",
            "alex",
            "alex-personal-sanctuary",
            "did:webizen:person:alex-mercer",
            "Alex Mercer (Primary Personal Sanctuary & Homestead Steward)",
            SharedMachineAccountAssignmentKind::PrimaryPersonalSanctuaryAccount {
                household_role: "Father & Primary Workstation Steward".to_string(),
            },
            8080,
            Some("did:webizen:mobile-avf:alex-pixel9-pkvm"),
            vec![
                OnboardingIdentifierEvidence {
                    identifier_uri: anvil_uri.to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "desktop-anvil-np64-tpm-quote".to_string(),
                    crypto_scheme: "Ed25519".to_string(),
                    attested: true,
                    confidence_permille: 620,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "did:q42:locus:alex-sanctuary-argon2id".to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "argon2id-vault-lane-verifier".to_string(),
                    crypto_scheme: "BLAKE3-Commitment".to_string(),
                    attested: true,
                    confidence_permille: 720,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "did:webizen:mobile-avf:alex-pixel9-pkvm".to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "mobile-avf-pkvm-el2-pocket-cosigner".to_string(),
                    crypto_scheme: "ML-DSA-65".to_string(),
                    attested: true,
                    confidence_permille: 780,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "qdp://alex.mercer-homestead.au#prior-history-corroborated".to_string(),
                    plane: "claim".to_string(),
                    modality_role: "qdp-domain-and-corroborated-prior-history".to_string(),
                    crypto_scheme: "Ed25519".to_string(),
                    attested: true,
                    confidence_permille: 700,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "urn:webizen:shamir:alex-2of4-household-quorum".to_string(),
                    plane: "claim".to_string(),
                    modality_role: "shamir-guardian-social-co-attestation".to_string(),
                    crypto_scheme: "ML-DSA-65".to_string(),
                    attested: true,
                    confidence_permille: 650,
                },
            ],
        ),
        make_seat(
            "MACHINE-SEAT-02-ELENA-FIDUCIARY",
            "elena",
            "elena-clinical-fiduciary",
            "did:webizen:person:dr-elena-rostova",
            "Dr. Elena Rostova-Mercer (AHPRA Clinical Psychiatrist Fiduciary Account)",
            SharedMachineAccountAssignmentKind::ProfessionalFiduciaryPersonaAccount {
                sector: "HealthcareAndMedical".to_string(),
                qualification_credential_id: "AHPRA-MED0001849201".to_string(),
                jurisdiction_iso: "AU-VIC".to_string(),
            },
            8081,
            Some("did:webizen:mobile-avf:elena-pocket-cosigner"),
            vec![
                OnboardingIdentifierEvidence {
                    identifier_uri: anvil_uri.to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "desktop-anvil-np64-tpm-quote".to_string(),
                    crypto_scheme: "Ed25519".to_string(),
                    attested: true,
                    confidence_permille: 620,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "did:q42:locus:elena-clinical-fiduciary-argon2id".to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "argon2id-fiduciary-vault-lane".to_string(),
                    crypto_scheme: "BLAKE3-Commitment".to_string(),
                    attested: true,
                    confidence_permille: 740,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "did:webizen:mobile-avf:elena-pocket-cosigner".to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "mobile-avf-pkvm-el2-pocket-cosigner".to_string(),
                    crypto_scheme: "ML-DSA-65".to_string(),
                    attested: true,
                    confidence_permille: 800,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "urn:ahpra:credential:MED0001849201".to_string(),
                    plane: "claim".to_string(),
                    modality_role: "fiduciary-qualification-ahpra-specialist".to_string(),
                    crypto_scheme: "ML-DSA-65".to_string(),
                    attested: true,
                    confidence_permille: 760,
                },
            ],
        ),
        make_seat(
            "MACHINE-SEAT-03-LEO-STUDENT",
            "leo",
            "leo-student-commons",
            "did:webizen:person:leo-mercer",
            "Leo Mercer (Child · Year 6 Student Seat with Guardian Co-Signers)",
            SharedMachineAccountAssignmentKind::ChildOrSupportedDependentAccount {
                agency_stage: "AgencyStage::Child (UN CRC Evolving Capacity)".to_string(),
                guardian_dids: vec![
                    "did:webizen:person:alex-mercer".to_string(),
                    "did:webizen:person:dr-elena-rostova".to_string(),
                ],
                school_bridge_subdomain: Some("school.leo.mercer-homestead.au".to_string()),
            },
            8082,
            Some("did:webizen:mobile-avf:alex-pixel9-pkvm"),
            vec![
                OnboardingIdentifierEvidence {
                    identifier_uri: anvil_uri.to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "desktop-anvil-np64-tpm-quote".to_string(),
                    crypto_scheme: "Ed25519".to_string(),
                    attested: true,
                    confidence_permille: 600,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "did:q42:locus:leo-student-sanctuary-lane".to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "argon2id-child-vault-lane".to_string(),
                    crypto_scheme: "BLAKE3-Commitment".to_string(),
                    attested: true,
                    confidence_permille: 680,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "urn:webizen:guardianship:leo-parental-co-attestation".to_string(),
                    plane: "claim".to_string(),
                    modality_role: "parental-guardian-cosigner-quorum".to_string(),
                    crypto_scheme: "ML-DSA-65".to_string(),
                    attested: true,
                    confidence_permille: 750,
                },
            ],
        ),
        make_seat(
            "MACHINE-SEAT-04-DELEGATED-AGENT",
            "alex",
            "alex-delegated-forge-agent",
            "did:qualia:subagent:alex-mercer:forge-assistant",
            "Alex's Delegated CAD & Ledger Sub-Agent (Non-Voting Instrument Seat)",
            SharedMachineAccountAssignmentKind::DelegatedServiceAgentRunnerAccount {
                principal_natural_person_did: "did:webizen:person:alex-mercer".to_string(),
                delegation_agreement_id: "AGR-AGENT-DELEGATION-ALEX".to_string(),
            },
            8083,
            None,
            vec![
                OnboardingIdentifierEvidence {
                    identifier_uri: anvil_uri.to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "desktop-anvil-np64-tpm-quote".to_string(),
                    crypto_scheme: "Ed25519".to_string(),
                    attested: true,
                    confidence_permille: 550,
                },
                OnboardingIdentifierEvidence {
                    identifier_uri: "did:qualia:subagent:alex-mercer:forge-assistant".to_string(),
                    plane: "instrument".to_string(),
                    modality_role: "delegated-subagent-zcap-instrument".to_string(),
                    crypto_scheme: "Ed25519".to_string(),
                    attested: true,
                    confidence_permille: 650,
                },
            ],
        ),
    ]
}
