// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Four-Way Identity Firewall & `EIS` (`qdb:EnumeratedIdentityState`) validator.
//!
//! Enforces the normative v1.9 four-way decomposition:
//! 1. `qdb:InalienableHumanNature` (non-capturable personhood; never `owl:Thing`, never `owl:sameAs`)
//! 2. `qdb:CohortSamenessAttribute` (time-bounded qualitative sameness/role during Delta-t)
//! 3. `qdb:EnumeratedIdentityState` (`EIS`: >= 2 crypto instruments, >= 1 entity-centric dataset,
//!    `webizen:InformaticsFiduciary` stewardship, zero commercial platform ownership)
//! 4. `qdb:IdentifierInstrument` (revocable technical handle bound via `qrel:identifiesViaInstrument`)

use crate::fiduciary::qualia_and_tool_guardrails::ForensicHarmRecord;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

/// Plane 1: `qdb:InalienableHumanNature` — non-capturable living personhood & dignity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InalienableHumanNature {
    pub natural_person_did: String,
    pub human_rights_grounding: Vec<String>,
}

/// Plane 2: `qdb:CohortSamenessAttribute` — time-bounded qualitative sameness/role.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CohortSamenessAttribute {
    pub attribute_uri: String,
    pub cohort_label: String,
    pub valid_from_unix: u64,
    pub valid_until_unix: Option<u64>,
}

/// Plane 4: `qdb:IdentifierInstrument` — revocable technical handle, keypair, or DID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentifierInstrument {
    pub instrument_uri: String,
    pub instrument_kind: String,
    pub relation_predicate: String,
    pub active: bool,
}

/// Fail-closed errors raised by the Four-Way `EIS` Firewall.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EisFirewallError {
    InsufficientCryptoIdentifiers { found: usize, required: usize },
    MissingEntityCentricDataset,
    MissingFiduciarySteward,
    CommercialPlatformOwnershipForbidden { platform: String },
    OwlThingForbidden,
    OwlSameAsForbidden,
    InvalidInstrumentRelation { instrument_uri: String, predicate: String },
}

impl fmt::Display for EisFirewallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientCryptoIdentifiers { found, required } => {
                write!(f, "EIS requires >= {required} active cryptographic IdentifierInstruments, found {found}")
            }
            Self::MissingEntityCentricDataset => {
                write!(f, "EIS requires >= 1 entity-centric dataset binding")
            }
            Self::MissingFiduciarySteward => {
                write!(f, "EIS requires a webizen:InformaticsFiduciary steward")
            }
            Self::CommercialPlatformOwnershipForbidden { platform } => {
                write!(f, "fail-closed: commercial platform ownership ({platform}) forbidden on EIS")
            }
            Self::OwlThingForbidden => {
                write!(f, "fail-closed: owl:Thing typing forbidden on NaturalPerson / EIS")
            }
            Self::OwlSameAsForbidden => {
                write!(f, "fail-closed: owl:sameAs equivalence forbidden on NaturalPerson / EIS")
            }
            Self::InvalidInstrumentRelation { instrument_uri, predicate } => {
                write!(
                    f,
                    "IdentifierInstrument {instrument_uri} must bind via qrel:identifiesViaInstrument, got {predicate}"
                )
            }
        }
    }
}

impl std::error::Error for EisFirewallError {}

/// Plane 3: `qdb:EnumeratedIdentityState` (`EIS`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumeratedIdentityState {
    pub eis_uri: String,
    pub inalienable_nature: InalienableHumanNature,
    pub cohort_attributes: Vec<CohortSamenessAttribute>,
    pub crypto_identifiers: Vec<IdentifierInstrument>,
    pub entity_centric_datasets: Vec<String>,
    pub stewarded_by_fiduciary_uri: String,
    pub commercial_platform_owner: Option<String>,
    pub asserted_rdf_classes: Vec<String>,
    pub asserted_predicates: Vec<String>,
}

impl EnumeratedIdentityState {
    /// Enforces all four SHACL clauses of `qdb:EnumeratedIdentityStateShape` fail-closed.
    pub fn validate_four_way_firewall(&self) -> Result<(), EisFirewallError> {
        for cls in &self.asserted_rdf_classes {
            let trimmed = cls.trim();
            if trimmed == "owl:Thing" || trimmed == "http://www.w3.org/2002/07/owl#Thing" {
                return Err(EisFirewallError::OwlThingForbidden);
            }
        }

        for pred in &self.asserted_predicates {
            let trimmed = pred.trim();
            if trimmed == "owl:sameAs" || trimmed == "http://www.w3.org/2002/07/owl#sameAs" {
                return Err(EisFirewallError::OwlSameAsForbidden);
            }
            if trimmed == "qdb:assertsOwnershipOrEquivalenceOver"
                || trimmed.ends_with("#assertsOwnershipOrEquivalenceOver")
            {
                return Err(EisFirewallError::CommercialPlatformOwnershipForbidden {
                    platform: "asserted_platform_equivalence".into(),
                });
            }
        }

        if let Some(platform) = &self.commercial_platform_owner {
            if !platform.trim().is_empty() {
                return Err(EisFirewallError::CommercialPlatformOwnershipForbidden {
                    platform: platform.clone(),
                });
            }
        }

        if self.stewarded_by_fiduciary_uri.trim().is_empty() {
            return Err(EisFirewallError::MissingFiduciarySteward);
        }

        let mut distinct_active = HashSet::new();
        for inst in &self.crypto_identifiers {
            if inst.relation_predicate != "qrel:identifiesViaInstrument"
                && inst.relation_predicate
                    != "https://ns.civics.au/qualiadb/relations#identifiesViaInstrument"
            {
                return Err(EisFirewallError::InvalidInstrumentRelation {
                    instrument_uri: inst.instrument_uri.clone(),
                    predicate: inst.relation_predicate.clone(),
                });
            }
            if inst.active && !inst.instrument_uri.trim().is_empty() {
                distinct_active.insert(inst.instrument_uri.as_str());
            }
        }
        if distinct_active.len() < 2 {
            return Err(EisFirewallError::InsufficientCryptoIdentifiers {
                found: distinct_active.len(),
                required: 2,
            });
        }

        let valid_datasets = self
            .entity_centric_datasets
            .iter()
            .filter(|d| !d.trim().is_empty())
            .count();
        if valid_datasets < 1 {
            return Err(EisFirewallError::MissingEntityCentricDataset);
        }

        Ok(())
    }

    /// Emits a v1.9 Rule 1 `qdb:ForensicHarmRecord` if commercial platform capture is detected.
    pub fn audit_platform_capture(&self) -> Option<ForensicHarmRecord> {
        match self.validate_four_way_firewall() {
            Err(EisFirewallError::CommercialPlatformOwnershipForbidden { platform }) => {
                Some(ForensicHarmRecord {
                    record_id: format!("HARM-EIS-CAPTURE-{}", self.eis_uri),
                    harm_classifications: vec![
                        "coercive-identity-capture".into(),
                        "capability-suppression".into(),
                    ],
                    human_rights_references: vec![
                        "UDHR-Art6".into(),
                        "ICCPR-Art16".into(),
                        "ICCPR-Art17".into(),
                    ],
                    primary_source_uri: self.eis_uri.clone(),
                    accountable_system_operator: Some(platform),
                    required_graph_correction: "Sever symmetric equivalence; rebind login handle strictly via qrel:identifiesViaInstrument.".into(),
                    safeguard_halt_triggered: true,
                })
            }
            Err(EisFirewallError::OwlSameAsForbidden) => Some(ForensicHarmRecord {
                record_id: format!("HARM-OWL-SAMEAS-{}", self.eis_uri),
                harm_classifications: vec!["coercive-identity-capture".into()],
                human_rights_references: vec!["UDHR-Art6".into(), "ICCPR-Art16".into()],
                primary_source_uri: self.eis_uri.clone(),
                accountable_system_operator: None,
                required_graph_correction: "Remove owl:sameAs over NaturalPerson; use directional qrel:identifiesViaInstrument.".into(),
                safeguard_halt_triggered: true,
            }),
            _ => None,
        }
    }
}

/// Builds a seeded, valid Four-Way `EnumeratedIdentityState`.
pub fn build_seeded_enumerated_identity_state() -> EnumeratedIdentityState {
    EnumeratedIdentityState {
        eis_uri: "urn:qdb:eis:alex-mercer-2026".into(),
        inalienable_nature: InalienableHumanNature {
            natural_person_did: "did:qi:z6MkNaturalPersonAlexMercer".into(),
            human_rights_grounding: vec![
                "UDHR-Art1".into(),
                "UDHR-Art6".into(),
                "ICCPR-Art16".into(),
                "ICCPR-Art17".into(),
            ],
        },
        cohort_attributes: vec![CohortSamenessAttribute {
            attribute_uri: "urn:qdb:cohort:patient-sanctuary-2026".into(),
            cohort_label: "WellFair Personal Sanctuary Steward".into(),
            valid_from_unix: 1_760_000_000,
            valid_until_unix: None,
        }],
        crypto_identifiers: vec![
            IdentifierInstrument {
                instrument_uri: "did:qi:z6MkPairwiseHealthKey2026".into(),
                instrument_kind: "QECP-Ed25519-MLDSA87".into(),
                relation_predicate: "qrel:identifiesViaInstrument".into(),
                active: true,
            },
            IdentifierInstrument {
                instrument_uri: "did:qi:z6MkPocketAvfCosigner2026".into(),
                instrument_kind: "AVF-pKVM-HardwareCoSigner".into(),
                relation_predicate: "qrel:identifiesViaInstrument".into(),
                active: true,
            },
        ],
        entity_centric_datasets: vec!["did:q42:sanctuary:alex-mercer-clinical-vault".into()],
        stewarded_by_fiduciary_uri: "did:qi:z6MkWebizenFiduciaryLocalKeep".into(),
        commercial_platform_owner: None,
        asserted_rdf_classes: vec!["qdb:EnumeratedIdentityState".into()],
        asserted_predicates: vec!["qrel:identifiesViaInstrument".into()],
    }
}
