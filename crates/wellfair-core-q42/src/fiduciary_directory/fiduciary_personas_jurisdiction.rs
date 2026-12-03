//! Pillar 4: Fiduciary & Professional Persona Profiles, Qualifications & Jurisdiction-Aware Permission Engine.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::sanctuary_ingest::{q_hash_u64, NQuin48, StagingLifecycleState};
use serde::{Deserialize, Serialize};

use super::connection_ceremony_values::{
    DirectoryNegotiatedConnection, SocialConnectionNegotiationState,
};
use super::cross_qap_interchange::{InterchangeableLibraryArtifact, QapAppConsumer};

/// Separation of a natural person's personal vs. professional/fiduciary persona informatics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersonaContextKind {
    /// Personal life, family, friends, private health, and Sanctuary selfhood.
    PersonalSanctuaryPersona,
    /// Regulated or representative professional capacity carrying heightened fiduciary duties.
    ProfessionalFiduciaryPersona,
    /// Combined dual-context (explicitly authorized by the natural person for a specific relationship).
    DualPersonalAndProfessional,
}

/// Regulated professional, clinical, legal, or civic (government) role sectors.
///
/// Honors project vocabulary: **civic** for government/parliamentary activity and **civics**
/// for people-led community work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ProfessionalRoleSector {
    /// Medical Practitioner (Doctor, Psychiatrist, GP), Psychologist, Registered Nurse.
    HealthcareAndMedical,
    /// Qualified Social Worker, Housing/Disability Support Specialist, Trauma Counsellor.
    QualifiedSocialWorkAndCare,
    /// Legal Practitioner (Barrister, Solicitor, Human-Rights Counsel), Judicial Officer, Sworn Investigator.
    LawEnforcementAndJustice,
    /// Government / Civic Representative (Elected Local Member of Parliament / MP, Senator, Parliamentary Advisor, Ombudsman).
    GovernmentAndParliamentaryCivic,
    /// Chartered Engineer, Forensic Accountant, Scientific Specialist.
    EngineeringAndScientificSpecialist,
    /// People-led Civics & Cooperative Steward.
    PeopleLedCivicsSteward,
}

impl ProfessionalRoleSector {
    pub const fn label(self) -> &'static str {
        match self {
            Self::HealthcareAndMedical => "Healthcare & Medical Practitioner (Doctor / Psychologist / Nurse)",
            Self::QualifiedSocialWorkAndCare => "Qualified Social Worker & Care Specialist",
            Self::LawEnforcementAndJustice => "Law, Justice & Human-Rights Legal Counsel",
            Self::GovernmentAndParliamentaryCivic => "Government & Parliamentary Civic Role (Local MP / Advisor / Ombudsman)",
            Self::EngineeringAndScientificSpecialist => "Engineering, Scientific & Forensic Specialist",
            Self::PeopleLedCivicsSteward => "People-Led Civics & Cooperative Steward",
        }
    }
}

/// Recognition basis for a capability or qualification (`https://ns.webcivics.net/cml/recognitionBasis`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum QualificationRecognitionBasis {
    /// Statutory board registration, university degree, or practicing certificate (e.g. AHPRA, Legal Services Board).
    FormalStatutoryOrAcademic,
    /// Recognition of Prior Learning (`cap:LearningClaim` / `cml:PriorLearning`).
    PriorLearningRpl,
    /// Demonstrated experiential track record (`cml:Experiential`).
    Experiential,
    /// Attested by qualified peers in the cooperative directory (`cml:PeerAttested`).
    PeerAttested,
}

/// A verifiable qualification, registration, or office credential attached to a person's
/// `FiduciaryPersonaProfile` (`https://ns.webcivics.net/capability/LearningClaim`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiableQualificationCredential {
    pub credential_id: String,
    pub sector: ProfessionalRoleSector,
    pub title: String,
    pub issuing_authority_or_register: String,
    pub registration_or_certificate_number: String,
    pub recognition_basis: QualificationRecognitionBasis,
    /// ISO jurisdiction codes where this qualification/authority is legally recognized (e.g. `["AU", "AU-VIC"]`).
    pub recognized_jurisdictions_iso: Vec<String>,
    pub valid_from_unix: u64,
    pub valid_until_unix: u64,
    pub revocation_status_active: bool,
    pub issuer_signature_hex: String,
}

impl VerifiableQualificationCredential {
    pub fn signing_transcript(&self) -> Vec<u8> {
        format!(
            "QUAL|{}|{:?}|{}|{}|{}|{}",
            self.credential_id,
            self.sector,
            self.issuing_authority_or_register,
            self.registration_or_certificate_number,
            self.valid_from_unix,
            self.valid_until_unix
        )
        .into_bytes()
    }

    pub fn sign_with_issuer_did(&mut self, issuer_did: &str) -> Result<(), String> {
        let msg = self.signing_transcript();
        self.issuer_signature_hex = crate::qecp_identities::sign_qecp_hex_for_did(
            crate::qecp_identities::DOMAIN_QUALIFICATION_CREDENTIAL,
            issuer_did,
            &msg,
        )?;
        Ok(())
    }

    pub fn verify_issuer_signature(&self) -> Result<(), String> {
        let msg = self.signing_transcript();
        crate::qecp_identities::verify_qecp_hex(
            &self.issuer_signature_hex,
            crate::qecp_identities::DOMAIN_QUALIFICATION_CREDENTIAL,
            None,
            &msg,
        )
        .map(|_| ())
    }

    pub fn is_valid_in_jurisdiction_at(&self, jurisdiction_iso: &str, now_unix: u64) -> bool {
        if !self.revocation_status_active {
            return false;
        }
        if now_unix < self.valid_from_unix || (self.valid_until_unix > 0 && now_unix > self.valid_until_unix) {
            return false;
        }
        if self.verify_issuer_signature().is_err() {
            return false;
        }
        // Check exact sub-state match (e.g. "AU-VIC") or parent federal state match (e.g. "AU")
        let parent_state = jurisdiction_iso.split('-').next().unwrap_or(jurisdiction_iso);
        self.recognized_jurisdictions_iso
            .iter()
            .any(|j| j.eq_ignore_ascii_case(jurisdiction_iso) || j.eq_ignore_ascii_case(parent_state))
    }
}

/// A natural person's Fiduciary & Persona Profile combining personal and professional personas,
/// QDP context-domains, verifiable qualifications, and jurisdiction bindings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiduciaryPersonaProfile {
    pub natural_person_did: String,
    pub display_name: String,
    pub active_persona_context: PersonaContextKind,
    pub personal_qdp_domain: String,
    pub professional_qdp_domain: Option<String>,
    pub professional_organization_or_chambers: Option<String>,
    pub primary_jurisdiction_iso: String,
    pub qualifications: Vec<VerifiableQualificationCredential>,
    pub affirmed_values_credential_iris: Vec<String>,
}

/// Jurisdiction ratification & statutory regime descriptor (`https://ns.webcivics.net/jurisdiction/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JurisdictionRatificationFrame {
    pub jurisdiction_iso: String,
    pub parent_state_iso: Option<String>,
    pub label: String,
    pub ratified_instrument_iris: Vec<String>,
    pub mandatory_evidence_act_regime: String,
    pub requires_multi_sig_subject_instigation_for_justice_or_gov_access: bool,
}

/// Outcome of evaluating a cross-Qap file access or sharing request against the requester's
/// `FiduciaryPersonaProfile`, `DirectoryNegotiatedConnection`, and `JurisdictionRatificationFrame`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JurisdictionalAccessDecision {
    pub permitted: bool,
    pub target_qap: QapAppConsumer,
    pub matched_qualification_id: Option<String>,
    pub evaluated_jurisdiction_iso: String,
    pub requires_multi_sig_party_instigation: bool,
    pub reason: String,
    pub conduct_receipt_quin: NQuin48,
}

/// Evaluates whether `requester_profile` (connected via `connection`) is permitted to access or
/// present `artifact` inside `target_qap` under `jurisdiction_frame` at `now_unix`.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_cross_qap_fiduciary_and_jurisdictional_access(
    artifact: &InterchangeableLibraryArtifact,
    target_qap: QapAppConsumer,
    requester_profile: &FiduciaryPersonaProfile,
    connection: &DirectoryNegotiatedConnection,
    jurisdiction_frame: &JurisdictionRatificationFrame,
    subject_or_participating_party_instigated: bool,
    now_unix: u64,
) -> JurisdictionalAccessDecision {
    let make_quin = |code: u64| {
        NQuin48::new(
            q_hash_u64(&artifact.artifact_id),
            q_hash_u64("fiduciary:jurisdictionalAccessDecision"),
            code,
            q_hash_u64(&requester_profile.natural_person_did),
            now_unix,
        )
    };

    // 1. Block uncategorized staging artifacts
    if artifact.staging_state != StagingLifecycleState::FormallyCategorizedAndPromoted {
        return JurisdictionalAccessDecision {
            permitted: false,
            target_qap,
            matched_qualification_id: None,
            evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
            requires_multi_sig_party_instigation: false,
            reason: "Blocked: artifact is still in Sanctuary Uncategorized Intake Staging (sanctuary://intake/uncategorized)".to_string(),
            conduct_receipt_quin: make_quin(0),
        };
    }

    // 2. Check target Qap application interchange permission
    if !artifact.permitted_qap_consumers.contains(&target_qap) {
        return JurisdictionalAccessDecision {
            permitted: false,
            target_qap,
            matched_qualification_id: None,
            evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
            requires_multi_sig_party_instigation: false,
            reason: format!(
                "Blocked: artifact '{}' does not permit presentation in Qap '{:?}'",
                artifact.canonical_library_uri, target_qap
            ),
            conduct_receipt_quin: make_quin(0),
        };
    }

    // 3. Check negotiated connection & ValuesCredential standing
    if connection.state != SocialConnectionNegotiationState::EstablishedActiveConnection {
        return JurisdictionalAccessDecision {
            permitted: false,
            target_qap,
            matched_qualification_id: None,
            evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
            requires_multi_sig_party_instigation: false,
            reason: format!(
                "Blocked: social connection '{}' is in state {:?} (ValuesCredential negotiation not yet completed)",
                connection.connection_id, connection.state
            ),
            conduct_receipt_quin: make_quin(0),
        };
    }

    // 4. Check jurisdiction allowlist on the artifact
    let parent_state = jurisdiction_frame
        .parent_state_iso
        .as_deref()
        .unwrap_or(&jurisdiction_frame.jurisdiction_iso);
    let jur_allowed = artifact.permitted_jurisdictions_iso.is_empty()
        || artifact.permitted_jurisdictions_iso.iter().any(|j| {
            j.eq_ignore_ascii_case(&jurisdiction_frame.jurisdiction_iso)
                || j.eq_ignore_ascii_case(parent_state)
        });
    if !jur_allowed {
        return JurisdictionalAccessDecision {
            permitted: false,
            target_qap,
            matched_qualification_id: None,
            evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
            requires_multi_sig_party_instigation: false,
            reason: format!(
                "Blocked: jurisdiction '{}' is outside artifact permitted jurisdictions {:?}",
                jurisdiction_frame.jurisdiction_iso, artifact.permitted_jurisdictions_iso
            ),
            conduct_receipt_quin: make_quin(0),
        };
    }

    // 5. Check professional persona & qualification requirements in the governing jurisdiction
    let mut matched_qual: Option<VerifiableQualificationCredential> = None;
    if !artifact.required_professional_sectors.is_empty() {
        if requester_profile.active_persona_context == PersonaContextKind::PersonalSanctuaryPersona
        {
            return JurisdictionalAccessDecision {
                permitted: false,
                target_qap,
                matched_qualification_id: None,
                evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
                requires_multi_sig_party_instigation: false,
                reason: "Blocked: artifact requires a ProfessionalFiduciaryPersona, but requester is acting under PersonalSanctuaryPersona".to_string(),
                conduct_receipt_quin: make_quin(0),
            };
        }

        matched_qual = requester_profile
            .qualifications
            .iter()
            .find(|q| {
                artifact.required_professional_sectors.contains(&q.sector)
                    && q.is_valid_in_jurisdiction_at(&jurisdiction_frame.jurisdiction_iso, now_unix)
            })
            .cloned();

        if matched_qual.is_none() {
            return JurisdictionalAccessDecision {
                permitted: false,
                target_qap,
                matched_qualification_id: None,
                evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
                requires_multi_sig_party_instigation: false,
                reason: format!(
                    "Blocked: requester '{}' lacks a valid qualification for sectors {:?} recognized in jurisdiction '{}'",
                    requester_profile.display_name,
                    artifact.required_professional_sectors,
                    jurisdiction_frame.jurisdiction_iso
                ),
                conduct_receipt_quin: make_quin(0),
            };
        }
    }

    // 6. Enforce Multi-Sig Participating-Party Instigation Check for Justice / Law-Enforcement / Gov roles
    let requires_instigation = matched_qual
        .as_ref()
        .map(|q| {
            matches!(
                q.sector,
                ProfessionalRoleSector::LawEnforcementAndJustice
                    | ProfessionalRoleSector::GovernmentAndParliamentaryCivic
            ) && jurisdiction_frame.requires_multi_sig_subject_instigation_for_justice_or_gov_access
        })
        .unwrap_or(false);

    if requires_instigation && !subject_or_participating_party_instigated {
        return JurisdictionalAccessDecision {
            permitted: false,
            target_qap,
            matched_qualification_id: matched_qual.map(|q| q.credential_id),
            evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
            requires_multi_sig_party_instigation: true,
            reason: "Held: Justice/Government authority credential requires multi-sig instigation by a participating party (no unilateral extraction)".to_string(),
            conduct_receipt_quin: make_quin(2),
        };
    }

    JurisdictionalAccessDecision {
        permitted: true,
        target_qap,
        matched_qualification_id: matched_qual.as_ref().map(|q| q.credential_id.clone()),
        evaluated_jurisdiction_iso: jurisdiction_frame.jurisdiction_iso.clone(),
        requires_multi_sig_party_instigation: requires_instigation,
        reason: format!(
            "Permitted in '{}' under jurisdiction '{}' (Qualification: {:?}, Persistence: {})",
            target_qap.label(),
            jurisdiction_frame.jurisdiction_iso,
            matched_qual.map(|q| q.title),
            artifact.spc_persistence_class.iri()
        ),
        conduct_receipt_quin: make_quin(1),
    }
}

/// Returns seeded Fiduciary & Professional Persona Profiles across Healthcare, Social Work,
/// Justice/Legal, and Government/Parliamentary Civic sectors.
pub fn builtin_fiduciary_persona_profiles() -> Vec<FiduciaryPersonaProfile> {
    let mut profiles = vec![
        // 1. Doctor / Psychiatrist (HealthcareAndMedical)
        FiduciaryPersonaProfile {
            natural_person_did: "did:webizen:person:dr-elena-rostova".to_string(),
            display_name: "Dr. Elena Rostova, MBBS FRANZCP".to_string(),
            active_persona_context: PersonaContextKind::ProfessionalFiduciaryPersona,
            personal_qdp_domain: "elenarostova.me".to_string(),
            professional_qdp_domain: Some("dr-rostova.wellfair-clinic.org.au".to_string()),
            professional_organization_or_chambers: Some("Royal Melbourne Clinical Sanctuary Centre".to_string()),
            primary_jurisdiction_iso: "AU-VIC".to_string(),
            qualifications: vec![VerifiableQualificationCredential {
                credential_id: "QUAL-AHPRA-MED0001849201".to_string(),
                sector: ProfessionalRoleSector::HealthcareAndMedical,
                title: "Specialist Medical Practitioner & Fellow of RANZCP (Psychiatry & Autonomic Medicine)".to_string(),
                issuing_authority_or_register: "Australian Health Practitioner Regulation Agency (AHPRA)".to_string(),
                registration_or_certificate_number: "MED0001849201".to_string(),
                recognition_basis: QualificationRecognitionBasis::FormalStatutoryOrAcademic,
                recognized_jurisdictions_iso: vec!["AU".to_string(), "AU-VIC".to_string(), "AU-NSW".to_string()],
                valid_from_unix: 1_700_000_000,
                valid_until_unix: 1_900_000_000,
                revocation_status_active: true,
                issuer_signature_hex: String::new(),
            }],
            affirmed_values_credential_iris: vec![
                "https://ns.webcivics.net/values/universal-declaration-human-rights#Instrument".to_string(),
                "https://ns.webcivics.net/social-permissive-commons/#Instrument".to_string(),
            ],
        },
        // 2. Qualified Social Worker & Housing Specialist (QualifiedSocialWorkAndCare)
        FiduciaryPersonaProfile {
            natural_person_did: "did:webizen:person:sarah-chen-msw".to_string(),
            display_name: "Sarah Chen, MSW (Accredited Mental Health & Housing Social Worker)".to_string(),
            active_persona_context: PersonaContextKind::ProfessionalFiduciaryPersona,
            personal_qdp_domain: "sarahchen.me".to_string(),
            professional_qdp_domain: Some("sarah.chen.housing-sanctuary.org.au".to_string()),
            professional_organization_or_chambers: Some("Victorian Cooperative Housing & Advocacy Service".to_string()),
            primary_jurisdiction_iso: "AU-VIC".to_string(),
            qualifications: vec![VerifiableQualificationCredential {
                credential_id: "QUAL-AASW-449821".to_string(),
                sector: ProfessionalRoleSector::QualifiedSocialWorkAndCare,
                title: "AASW Accredited Social Worker & NDIS Specialist Support Coordinator".to_string(),
                issuing_authority_or_register: "Australian Association of Social Workers (AASW)".to_string(),
                registration_or_certificate_number: "AASW-449821".to_string(),
                recognition_basis: QualificationRecognitionBasis::FormalStatutoryOrAcademic,
                recognized_jurisdictions_iso: vec!["AU".to_string(), "AU-VIC".to_string()],
                valid_from_unix: 1_700_000_000,
                valid_until_unix: 1_900_000_000,
                revocation_status_active: true,
                issuer_signature_hex: String::new(),
            }],
            affirmed_values_credential_iris: vec![
                "https://ns.webcivics.net/values/universal-declaration-human-rights#Instrument".to_string(),
            ],
        },
        // 3. Human-Rights Barrister & Justice Counsel (LawEnforcementAndJustice)
        FiduciaryPersonaProfile {
            natural_person_did: "did:webizen:person:marcus-vance".to_string(),
            display_name: "Marcus Vance, LLB LLM (Human-Rights Counsel)".to_string(),
            active_persona_context: PersonaContextKind::ProfessionalFiduciaryPersona,
            personal_qdp_domain: "marcusvance.me".to_string(),
            professional_qdp_domain: Some("mvance.humanrights-chambers.vic.edu.au".to_string()),
            professional_organization_or_chambers: Some("Civic & Human-Rights Law Chambers Victoria".to_string()),
            primary_jurisdiction_iso: "AU-VIC".to_string(),
            qualifications: vec![VerifiableQualificationCredential {
                credential_id: "QUAL-VLSB-PC-883920".to_string(),
                sector: ProfessionalRoleSector::LawEnforcementAndJustice,
                title: "Australian Legal Practitioner — Principal Practising Certificate (Human Rights & Evidence Act)".to_string(),
                issuing_authority_or_register: "Victorian Legal Services Board + Commissioner (VLSB+C)".to_string(),
                registration_or_certificate_number: "VLSB-PC-883920".to_string(),
                recognition_basis: QualificationRecognitionBasis::FormalStatutoryOrAcademic,
                recognized_jurisdictions_iso: vec!["AU".to_string(), "AU-VIC".to_string()],
                valid_from_unix: 1_700_000_000,
                valid_until_unix: 1_900_000_000,
                revocation_status_active: true,
                issuer_signature_hex: String::new(),
            }],
            affirmed_values_credential_iris: vec![
                "https://ns.webcivics.net/values/universal-declaration-human-rights#Instrument".to_string(),
                "https://ns.webcivics.net/social-permissive-commons/#Instrument".to_string(),
            ],
        },
        // 4. Local Member of Parliament / Parliamentary Advisor (GovernmentAndParliamentaryCivic)
        FiduciaryPersonaProfile {
            natural_person_did: "did:webizen:person:hon-claire-thorne-mp".to_string(),
            display_name: "Hon. Claire Thorne MP (Local Member & Parliamentary Human-Rights Committee)".to_string(),
            active_persona_context: PersonaContextKind::ProfessionalFiduciaryPersona,
            personal_qdp_domain: "clairethorne.me".to_string(),
            professional_qdp_domain: Some("claire.thorne.aph.gov.au".to_string()),
            professional_organization_or_chambers: Some("Parliament of Australia — Constituent & Parliamentary Advocacy Office".to_string()),
            primary_jurisdiction_iso: "AU-ACT".to_string(),
            qualifications: vec![VerifiableQualificationCredential {
                credential_id: "QUAL-PARLIAMENT-AU-MP-2026".to_string(),
                sector: ProfessionalRoleSector::GovernmentAndParliamentaryCivic,
                title: "Elected Member of Parliament & Joint Committee on Human Rights".to_string(),
                issuing_authority_or_register: "Australian Electoral Commission & Parliament of Australia Roll".to_string(),
                registration_or_certificate_number: "APH-MP-2026-VIC-MEL".to_string(),
                recognition_basis: QualificationRecognitionBasis::FormalStatutoryOrAcademic,
                recognized_jurisdictions_iso: vec!["AU".to_string(), "AU-ACT".to_string(), "AU-VIC".to_string()],
                valid_from_unix: 1_700_000_000,
                valid_until_unix: 1_900_000_000,
                revocation_status_active: true,
                issuer_signature_hex: String::new(),
            }],
            affirmed_values_credential_iris: vec![
                "https://ns.webcivics.net/values/universal-declaration-human-rights#Instrument".to_string(),
            ],
        },
    ];
    let issuer_dids = [
        "did:webizen:register:ahpra",
        "did:webizen:register:aasw",
        "did:webizen:register:vlsb",
        "did:webizen:register:aph-parliament-roll",
    ];
    for (p, issuer_did) in profiles.iter_mut().zip(issuer_dids.iter()) {
        for q in &mut p.qualifications {
            q.sign_with_issuer_did(issuer_did)
                .expect("signs qualification credential with QECP");
        }
    }
    profiles
}

pub fn builtin_australian_jurisdiction_frame() -> JurisdictionRatificationFrame {
    JurisdictionRatificationFrame {
        jurisdiction_iso: "AU-VIC".to_string(),
        parent_state_iso: Some("AU".to_string()),
        label: "State of Victoria, Commonwealth of Australia (Evidence Act 2008 (Vic) & Charter of Human Rights and Responsibilities)".to_string(),
        ratified_instrument_iris: vec![
            "https://ns.webcivics.net/values/universal-declaration-human-rights#Instrument".to_string(),
            "https://ns.webcivics.net/values/international-covenant-civil-and-political-rights#Instrument".to_string(),
            "https://ns.webcivics.net/values/convention-rights-persons-with-disabilities#Instrument".to_string(),
        ],
        mandatory_evidence_act_regime: "Evidence Act 2008 (Vic) / Evidence Act 1995 (Cth) ss 48, 69, 146, 147, 161".to_string(),
        requires_multi_sig_subject_instigation_for_justice_or_gov_access: true,
    }
}
