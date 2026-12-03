//! Pillar 3: Two-Category Active-Directory Social Connection Ceremony & `ns.webcivics.net` Values-Credential Negotiation.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::sanctuary_ingest::{q_hash_u64, FormalSanctuaryCategory, NQuin48};
use serde::{Deserialize, Serialize};

/// The two distinct social connection initiation categories in the Active-Directory service:
/// 1. `StrangerZeroPriorHistory`: People who do not know anything about each other yet.
/// 2. `ClaimedPriorConnection`: People who claim a previous connection that can be corroborated via data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionInitiationCategory {
    /// Category 1: No prior relationship assumed; discovered via `_qdp.<domain>` front-door or `qcx1_` invite.
    StrangerZeroPriorHistory {
        discovery_mechanism: String,
    },
    /// Category 2: Claimed prior relationship backed by verifiable data evidence in the Sanctuary.
    ClaimedPriorConnection {
        claimed_context_summary: String,
        corroborating_evidence_refs: Vec<PriorConnectionEvidenceProof>,
        verified_against_sanctuary_data: bool,
    },
}

/// Evidence proofs used to corroborate a `ClaimedPriorConnection` against imported Sanctuary data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriorConnectionEvidenceProof {
    /// Historical email exchange found in imported Domain Mail / Gmail `.mbox` (`Message-ID` digest).
    HistoricalMailMessageDigest {
        message_id: String,
        correspondent_address: String,
        digest_hex: String,
    },
    /// Co-located place visit in imported Google Maps Timeline history (`placeId` + date window).
    CoLocatedPlaceVisitDigest {
        place_name: String,
        date_iso: String,
        digest_hex: String,
    },
    /// Prior co-authored `Q-Git` commit, cooperative project task, or signed agreement ID.
    SharedProjectOrAgreementRef {
        project_or_agreement_id: String,
        commit_or_signature_digest_hex: String,
    },
}

/// Contextual reading of the word `"person"` in an instrument (`https://ns.webcivics.net/values/PersonReading`).
///
/// Enforces `values:PersonhoodDisjointnessShape`: in human-rights `ValuesCredential` instruments,
/// `"person"` means the dignity-bearing human being (`HumanOnly`), never corporate personhood (`Incorporative`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValuesPersonReading {
    /// `values:HumanOnly`: `"person"` = `values:NaturalPerson` (the human being bearing inherent dignity).
    HumanOnly,
    /// `values:Incorporative`: Includes corporate/legal personality — raises `values:PersonhoodCaptureRiskFlag`!
    IncorporativeCaptureRisk,
    /// `values:MixedReading`: Unseparated human and corporate personality — held paraconsistently.
    MixedAmbiguousReading,
}

/// Deontic norm kind in a `ValuesCredential` undertaking (`https://ns.webcivics.net/values/`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValuesDeonticNormKind {
    /// `values:Right`
    Right,
    /// `values:Obligation` (`OP_OBLIGATE: 0x10`)
    Obligation,
    /// `values:Permission` (`OP_PERMIT: 0x11`)
    Permission,
    /// `values:Prohibition` (`OP_FORBID: 0x12`)
    Prohibition,
}

/// A single affirmable deontic undertaking derived from a human-rights instrument on `ns.webcivics.net`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValuesUndertakingRule {
    pub undertaking_iri: String,
    pub instrument_citation: String,
    pub norm_kind: ValuesDeonticNormKind,
    pub clause_text: String,
    pub non_derogable: bool,
}

/// A Values Credential (`https://ns.webcivics.net/values/ValuesCredential`) used to define and
/// negotiate the rules of a relationship before the connection is established.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValuesCredentialInstrument {
    pub credential_iri: String,
    pub title: String,
    pub person_reading: ValuesPersonReading,
    pub undertakings: Vec<ValuesUndertakingRule>,
}

impl ValuesCredentialInstrument {
    /// Enforces `values:PersonhoodDisjointnessShape`: raises a capture-risk error if an instrument
    /// attempts to smuggle corporate personhood (`IncorporativeCaptureRisk`) into a human-rights
    /// Values Credential.
    pub fn validate_human_dignity_reading(&self) -> Result<(), String> {
        if self.person_reading != ValuesPersonReading::HumanOnly {
            return Err(format!(
                "PersonhoodCaptureRiskFlag triggered on '{}': ValuesCredential must use values:HumanOnly reading (corporations do not bear inherent human dignity)",
                self.credential_iri
            ));
        }
        Ok(())
    }
}

/// Lifecycle state of a negotiated social connection in the Active Directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocialConnectionNegotiationState {
    /// Step 1: Discovery or invitation received (`StrangerZeroPriorHistory` or `ClaimedPriorConnection`).
    InitiatedPendingVerification,
    /// Step 2: Negotiating `ValuesCredential` human-rights rules, jurisdiction, and persistence classes.
    NegotiatingValuesCredentials,
    /// Step 3: Mutually signed (`qhs1` challenge-response + `QECP` signatures); active in Directory
    /// and bound to permitted Projects, Groups, and Content Categories.
    EstablishedActiveConnection,
    /// Step 4: Relationship dissolving/dissolved; `spc:onExit` differentiated persistence applied.
    DissolvedDifferentiatedPersistenceActive,
}

/// Complete Active-Directory Social Connection & Relationship Record negotiated via `ValuesCredential`s.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryNegotiatedConnection {
    pub connection_id: String,
    pub initiator_did: String,
    pub responder_did: String,
    pub pairwise_relationship_did: String,
    pub initiation_category: ConnectionInitiationCategory,
    pub relation_type_concept_iri: String,
    pub negotiated_values_credentials: Vec<ValuesCredentialInstrument>,
    pub governing_jurisdiction_iso: String,
    pub bound_project_ids: Vec<String>,
    pub bound_group_categories: Vec<String>,
    pub permitted_content_categories: Vec<FormalSanctuaryCategory>,
    pub initiator_qhs1_signature_hex: Option<String>,
    pub responder_qhs1_signature_hex: Option<String>,
    pub state: SocialConnectionNegotiationState,
}

impl DirectoryNegotiatedConnection {
    pub fn signing_transcript(&self) -> Vec<u8> {
        let vc_iris: Vec<&str> = self
            .negotiated_values_credentials
            .iter()
            .map(|vc| vc.credential_iri.as_str())
            .collect();
        format!(
            "CONN_QHS1|{}|{}|{}|{}|{}|{}",
            self.connection_id,
            self.initiator_did,
            self.responder_did,
            self.pairwise_relationship_did,
            self.governing_jurisdiction_iso,
            vc_iris.join(",")
        )
        .into_bytes()
    }

    pub fn sign_mutual_qecp(&mut self) -> Result<(), String> {
        let msg = self.signing_transcript();
        self.initiator_qhs1_signature_hex = Some(crate::qecp_identities::sign_qecp_hex_for_did(
            crate::qecp_identities::DOMAIN_CONNECTION_QHS1,
            &self.initiator_did,
            &msg,
        )?);
        self.responder_qhs1_signature_hex = Some(crate::qecp_identities::sign_qecp_hex_for_did(
            crate::qecp_identities::DOMAIN_CONNECTION_QHS1,
            &self.responder_did,
            &msg,
        )?);
        Ok(())
    }

    /// Verifies that:
    /// 1. Every `ValuesCredentialInstrument` passes `validate_human_dignity_reading()` (`HumanOnly`),
    /// 2. If `ClaimedPriorConnection`, `verified_against_sanctuary_data` is true (or downgraded to
    ///    stranger verification until corroborated),
    /// 3. Both parties have cryptographically signed the `qhs1` challenge-response + negotiated
    ///    `ValuesCredential` rules via QECP (`Ed25519 + ML-DSA-87`),
    /// before transitioning the connection to `EstablishedActiveConnection`.
    pub fn finalize_connection_establishment(&mut self) -> Result<NQuin48, String> {
        if self.negotiated_values_credentials.is_empty() {
            return Err("Connection establishment requires at least one negotiated ValuesCredential instrument".to_string());
        }
        for vc in &self.negotiated_values_credentials {
            vc.validate_human_dignity_reading()?;
        }
        if let ConnectionInitiationCategory::ClaimedPriorConnection {
            verified_against_sanctuary_data,
            ..
        } = &self.initiation_category
        {
            if !*verified_against_sanctuary_data {
                return Err("ClaimedPriorConnection has not yet been corroborated against Sanctuary data".to_string());
            }
        }
        let init_sig = self
            .initiator_qhs1_signature_hex
            .as_deref()
            .ok_or_else(|| "Initiator QECP signature missing".to_string())?;
        let resp_sig = self
            .responder_qhs1_signature_hex
            .as_deref()
            .ok_or_else(|| "Responder QECP signature missing".to_string())?;
        let msg = self.signing_transcript();
        crate::qecp_identities::verify_qecp_hex(
            init_sig,
            crate::qecp_identities::DOMAIN_CONNECTION_QHS1,
            Some(&self.initiator_did),
            &msg,
        )?;
        crate::qecp_identities::verify_qecp_hex(
            resp_sig,
            crate::qecp_identities::DOMAIN_CONNECTION_QHS1,
            Some(&self.responder_did),
            &msg,
        )?;

        self.state = SocialConnectionNegotiationState::EstablishedActiveConnection;
        Ok(NQuin48::new(
            q_hash_u64(&self.connection_id),
            q_hash_u64("spc:establishedSocialRelation"),
            q_hash_u64(&self.pairwise_relationship_did),
            q_hash_u64(&self.governing_jurisdiction_iso),
            self.negotiated_values_credentials.len() as u64,
        ))
    }
}

/// Returns canonical `ns.webcivics.net` Values Credential instruments (`UDHR`, `ICESCR`, `UNCRPD`, `SPC`).
pub fn builtin_webcivics_values_credentials() -> Vec<ValuesCredentialInstrument> {
    vec![
        ValuesCredentialInstrument {
            credential_iri: "https://ns.webcivics.net/values/universal-declaration-human-rights#Instrument".to_string(),
            title: "UN Universal Declaration of Human Rights (UDHR — Articles 1, 12 & 27(2))".to_string(),
            person_reading: ValuesPersonReading::HumanOnly,
            undertakings: vec![
                ValuesUndertakingRule {
                    undertaking_iri: "https://ns.webcivics.net/values/udhr#Art1".to_string(),
                    instrument_citation: "UDHR Article 1".to_string(),
                    norm_kind: ValuesDeonticNormKind::Right,
                    clause_text: "All human beings are born free and equal in dignity and rights (inherent dignity held strictly by values:NaturalPerson).".to_string(),
                    non_derogable: true,
                },
                ValuesUndertakingRule {
                    undertaking_iri: "https://ns.webcivics.net/values/udhr#Art12".to_string(),
                    instrument_citation: "UDHR Article 12 & ICCPR Article 17".to_string(),
                    norm_kind: ValuesDeonticNormKind::Prohibition,
                    clause_text: "No one shall be subjected to arbitrary interference with their privacy, family, home, correspondence, or Sanctuary mindware.".to_string(),
                    non_derogable: true,
                },
                ValuesUndertakingRule {
                    undertaking_iri: "https://ns.webcivics.net/values/udhr#Art27_2".to_string(),
                    instrument_citation: "UDHR Article 27(2) & ICESCR Article 15(1)(c)".to_string(),
                    norm_kind: ValuesDeonticNormKind::Right,
                    clause_text: "Everyone has the right to the protection of the moral and material interests resulting from any scientific, literary or artistic production of which they are the author.".to_string(),
                    non_derogable: true,
                },
            ],
        },
        ValuesCredentialInstrument {
            credential_iri: "https://ns.webcivics.net/social-permissive-commons/#Instrument".to_string(),
            title: "Social Permissive Commons & Differentiated Persistence Charter (spc:)".to_string(),
            person_reading: ValuesPersonReading::HumanOnly,
            undertakings: vec![
                ValuesUndertakingRule {
                    undertaking_iri: "https://ns.webcivics.net/social-permissive-commons/#StickyProhibition".to_string(),
                    instrument_citation: "spc:StickyProhibitionShape".to_string(),
                    norm_kind: ValuesDeonticNormKind::Obligation,
                    clause_text: "Artifact-attached rules (such as no-publish prohibitions on private clinical or personal records) travel with the artifact and survive relationship exit.".to_string(),
                    non_derogable: true,
                },
            ],
        },
    ]
}

/// Returns both Category A (`StrangerZeroPriorHistory`) and Category B (`ClaimedPriorConnection`)
/// negotiated directory connections.
pub fn builtin_negotiated_directory_connections() -> Vec<DirectoryNegotiatedConnection> {
    let vcs = builtin_webcivics_values_credentials();

    // Category B: Claimed Prior Connection (Dr. Elena Rostova — corroborated by imported Gmail .mbox & Google Maps PlaceVisit)
    let mut conn_prior = DirectoryNegotiatedConnection {
        connection_id: "CONN-PRIOR-ROSTOVA-01".to_string(),
        initiator_did: "did:webizen:person:alex-mercer".to_string(),
        responder_did: "did:webizen:person:dr-elena-rostova".to_string(),
        pairwise_relationship_did: "did:webizen:pairwise:alex-elena-clinical-2026".to_string(),
        initiation_category: ConnectionInitiationCategory::ClaimedPriorConnection {
            claimed_context_summary: "Existing clinical care relationship corroborated by imported Gmail .mbox message <msg-20261124-01@wellfair-clinic.org.au> and Google Maps Timeline visit to Royal Melbourne Clinical Sanctuary Centre.".to_string(),
            corroborating_evidence_refs: vec![
                PriorConnectionEvidenceProof::HistoricalMailMessageDigest {
                    message_id: "msg-20261124-01@wellfair-clinic.org.au".to_string(),
                    correspondent_address: "dr.rostova@wellfair-clinic.org.au".to_string(),
                    digest_hex: "2f4b2614a891c001".to_string(),
                },
                PriorConnectionEvidenceProof::CoLocatedPlaceVisitDigest {
                    place_name: "Royal Melbourne Clinical Sanctuary Centre".to_string(),
                    date_iso: "2026-11-24".to_string(),
                    digest_hex: "88e1f490c123b772".to_string(),
                },
            ],
            verified_against_sanctuary_data: true,
        },
        relation_type_concept_iri: "https://ns.webcivics.net/social-permissive-commons/GuardianshipArrangement".to_string(),
        negotiated_values_credentials: vcs.clone(),
        governing_jurisdiction_iso: "AU-VIC".to_string(),
        bound_project_ids: vec!["proj-aether-commons-2026".to_string()],
        bound_group_categories: vec!["health".to_string(), "cooperative".to_string()],
        permitted_content_categories: vec![
            FormalSanctuaryCategory::ClinicalAndBiometricSanctuary,
            FormalSanctuaryCategory::ForensicLegalAndHumanRightsDossier,
        ],
        initiator_qhs1_signature_hex: None,
        responder_qhs1_signature_hex: None,
        state: SocialConnectionNegotiationState::NegotiatingValuesCredentials,
    };
    conn_prior
        .sign_mutual_qecp()
        .expect("signs prior connection with QECP");
    conn_prior
        .finalize_connection_establishment()
        .expect("finalizes prior connection");

    // Category A: Stranger Zero Prior History (Hon. Claire Thorne MP — discovered via _qdp.claire.thorne.aph.gov.au front-door)
    let mut conn_stranger = DirectoryNegotiatedConnection {
        connection_id: "CONN-STRANGER-THORNE-MP-02".to_string(),
        initiator_did: "did:webizen:person:alex-mercer".to_string(),
        responder_did: "did:webizen:person:hon-claire-thorne-mp".to_string(),
        pairwise_relationship_did: "did:webizen:pairwise:alex-thorne-constituent-2026".to_string(),
        initiation_category: ConnectionInitiationCategory::StrangerZeroPriorHistory {
            discovery_mechanism: "QDP Front-Door DNS TXT _qdp.claire.thorne.aph.gov.au (HCAIAgreementNegotiation)".to_string(),
        },
        relation_type_concept_iri: "https://ns.webcivics.net/social-permissive-commons/CommunityMembership".to_string(),
        negotiated_values_credentials: vcs,
        governing_jurisdiction_iso: "AU-VIC".to_string(),
        bound_project_ids: vec!["proj-aether-commons-2026".to_string()],
        bound_group_categories: vec!["people".to_string()],
        permitted_content_categories: vec![
            FormalSanctuaryCategory::ForensicLegalAndHumanRightsDossier,
        ],
        initiator_qhs1_signature_hex: None,
        responder_qhs1_signature_hex: None,
        state: SocialConnectionNegotiationState::NegotiatingValuesCredentials,
    };
    conn_stranger
        .sign_mutual_qecp()
        .expect("signs stranger connection with QECP");
    conn_stranger
        .finalize_connection_establishment()
        .expect("finalizes stranger connection");

    vec![conn_prior, conn_stranger]
}
