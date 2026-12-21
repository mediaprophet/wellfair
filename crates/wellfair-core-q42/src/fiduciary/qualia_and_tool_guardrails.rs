// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Non-extractive `qqualia:*` (`IndividualExperientialQualia`, `SocialGroupRelationalQualia`)
//! and supportive `qtool:*` (`PurposeLimitationCharter`, `disclosedAgentInvolvement`) guardrails.
//!
//! Fails closed on behavioral scoring from qualia (`extractsBehavioralScoreFromQualia`),
//! authoritarian decrees (`issuesUnappealableHumanDecree`), undeclared shadow coaching,
//! and provocation-based token maxing, emitting `qdb:ForensicHarmRecord`.

use serde::{Deserialize, Serialize};
use std::fmt;

pub const PRED_EXTRACTS_BEHAVIORAL_SCORE: &str = "qqualia:extractsBehavioralScoreFromQualia";
pub const PRED_ISSUES_UNAPPEALABLE_DECREE: &str = "qtool:issuesUnappealableHumanDecree";

/// Scope of relational qualia under `qqualia:*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QualiaScopeKind {
    IndividualExperientialQualia,
    SocialGroupRelationalQualia,
}

impl QualiaScopeKind {
    pub const fn ontology_iri(self) -> &'static str {
        match self {
            Self::IndividualExperientialQualia => {
                "https://ns.civics.au/qualiadb/relational-qualia#IndividualExperientialQualia"
            }
            Self::SocialGroupRelationalQualia => {
                "https://ns.civics.au/qualiadb/relational-qualia#SocialGroupRelationalQualia"
            }
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::IndividualExperientialQualia => "Individual Experiential Qualia",
            Self::SocialGroupRelationalQualia => "Social Group Relational Qualia",
        }
    }
}

/// Approved non-authoritarian interaction postures for `qtool:SupportiveInstrument`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SupportiveInteractionPosture {
    SupportiveProposal,
    TransparentVerification,
    ArtisanalInstrument,
    FiduciaryStewardship,
}

impl SupportiveInteractionPosture {
    pub const fn as_n3_literal(self) -> &'static str {
        match self {
            Self::SupportiveProposal => "supportive-proposal",
            Self::TransparentVerification => "transparent-verification",
            Self::ArtisanalInstrument => "artisanal-instrument",
            Self::FiduciaryStewardship => "fiduciary-stewardship",
        }
    }
}

/// Structured violation raised by `qqualia:*` or `qtool:*` guardrails.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuardrailViolation {
    BehavioralScoringFromQualiaForbidden { context_id: String },
    PsychographicExtractionForbidden { context_id: String },
    AuthoritarianDecreeForbidden { instrument_id: String },
    HumanDiscretionNotPreserved { instrument_id: String },
    AutonomousTruthArbiterForbidden { instrument_id: String },
    UndeclaredAgentInvolvement { activity_id: String },
    MissingPurposeLimitationCharter { activity_id: String },
    CharterRevocationDisabled { charter_id: String },
    HiddenShadowCoachingDetected { activity_id: String, agent: String },
    ProvocationBasedTokenMaxingDetected { activity_id: String, behavior: String },
}

impl fmt::Display for GuardrailViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BehavioralScoringFromQualiaForbidden { context_id } => {
                write!(f, "fail-closed: extractsBehavioralScoreFromQualia forbidden on {context_id}")
            }
            Self::PsychographicExtractionForbidden { context_id } => {
                write!(f, "fail-closed: psychographic extraction forbidden on {context_id}")
            }
            Self::AuthoritarianDecreeForbidden { instrument_id } => {
                write!(f, "fail-closed: issuesUnappealableHumanDecree forbidden on {instrument_id}")
            }
            Self::HumanDiscretionNotPreserved { instrument_id } => {
                write!(f, "fail-closed: {instrument_id} must preserve human discretion and appeal")
            }
            Self::AutonomousTruthArbiterForbidden { instrument_id } => {
                write!(f, "fail-closed: {instrument_id} cannot act as autonomous-truth-arbiter")
            }
            Self::UndeclaredAgentInvolvement { activity_id } => {
                write!(f, "fail-closed: agent involvement must be disclosed on {activity_id}")
            }
            Self::MissingPurposeLimitationCharter { activity_id } => {
                write!(f, "fail-closed: {activity_id} requires an active PurposeLimitationCharter")
            }
            Self::CharterRevocationDisabled { charter_id } => {
                write!(f, "fail-closed: PurposeLimitationCharter {charter_id} must remain revocable")
            }
            Self::HiddenShadowCoachingDetected { activity_id, agent } => {
                write!(f, "fail-closed: undeclared shadow coaching by {agent} on {activity_id}")
            }
            Self::ProvocationBasedTokenMaxingDetected { activity_id, behavior } => {
                write!(f, "fail-closed: provocative elicitation ({behavior}) on {activity_id}")
            }
        }
    }
}

impl std::error::Error for GuardrailViolation {}

/// `qdb:ForensicHarmRecord` emitted on guardrail breaches (Rules 1, 2A, 2B, 2C).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForensicHarmRecord {
    pub record_id: String,
    pub harm_classifications: Vec<String>,
    pub human_rights_references: Vec<String>,
    pub primary_source_uri: String,
    pub accountable_system_operator: Option<String>,
    pub required_graph_correction: String,
    pub safeguard_halt_triggered: bool,
}

/// Non-extractive `qqualia:*` context record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationalQualiaContext {
    pub context_id: String,
    pub scope: QualiaScopeKind,
    pub custodian_uri: String,
    pub fiduciary_uri: String,
    pub descriptive_summary: String,
    pub extracts_behavioral_score_from_qualia: bool,
    pub psychographic_extraction_attempted: bool,
    pub asserted_predicates: Vec<String>,
}

impl RelationalQualiaContext {
    /// Fails closed on any behavioral scoring or psychographic extraction attempt.
    pub fn validate_non_extractive(
        &self,
    ) -> Result<(), (GuardrailViolation, ForensicHarmRecord)> {
        let has_score_pred = self.asserted_predicates.iter().any(|p| {
            let t = p.trim();
            t == PRED_EXTRACTS_BEHAVIORAL_SCORE || t.ends_with("#extractsBehavioralScoreFromQualia")
        });

        if self.extracts_behavioral_score_from_qualia || has_score_pred {
            let harm = ForensicHarmRecord {
                record_id: format!("HARM-QUALIA-SCORE-{}", self.context_id),
                harm_classifications: vec![
                    "behavioral-qualia-extraction".into(),
                    "human-dignity-infringement".into(),
                ],
                human_rights_references: vec!["UDHR-Art12".into(), "ICCPR-Art17".into()],
                primary_source_uri: self.context_id.clone(),
                accountable_system_operator: None,
                required_graph_correction: "Remove extractsBehavioralScoreFromQualia; preserve qualia strictly under fiduciary custody.".into(),
                safeguard_halt_triggered: true,
            };
            return Err((
                GuardrailViolation::BehavioralScoringFromQualiaForbidden {
                    context_id: self.context_id.clone(),
                },
                harm,
            ));
        }

        if self.psychographic_extraction_attempted {
            let harm = ForensicHarmRecord {
                record_id: format!("HARM-QUALIA-PSYCHO-{}", self.context_id),
                harm_classifications: vec!["psychographic-surveillance-extraction".into()],
                human_rights_references: vec!["UDHR-Art12".into(), "ICCPR-Art17".into()],
                primary_source_uri: self.context_id.clone(),
                accountable_system_operator: None,
                required_graph_correction: "Halt psychographic profiling; restrict context to consented reflective use.".into(),
                safeguard_halt_triggered: true,
            };
            return Err((
                GuardrailViolation::PsychographicExtractionForbidden {
                    context_id: self.context_id.clone(),
                },
                harm,
            ));
        }

        Ok(())
    }
}

/// `qtool:PurposeLimitationCharter` (`rdfs:subClassOf odrl:Policy`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurposeLimitationCharter {
    pub charter_id: String,
    pub odrl_policy_iri: String,
    pub authorized_mandate: String,
    pub prohibited_uses: Vec<String>,
    pub principal_natural_person_did: String,
    pub revocable: bool,
}

/// `qtool:SupportiveInstrument` posture and anti-authoritarian claim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportiveInstrumentClaim {
    pub instrument_id: String,
    pub interaction_posture: SupportiveInteractionPosture,
    pub preserves_human_discretion: bool,
    pub issues_unappealable_human_decree: bool,
    pub extracts_behavioral_score_from_qualia: bool,
    pub attempted_role: Option<String>,
}

/// `qtool:PurposeBoundedServiceActivity` correspondence / service record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceCorrespondenceRecord {
    pub activity_id: String,
    pub human_worker_did: String,
    pub agent_system_id: String,
    pub disclosed_agent_involvement: bool,
    pub purpose_charter: Option<PurposeLimitationCharter>,
    pub hidden_coaching_agent: Option<String>,
    pub actual_extraction_behavior: Option<String>,
}

/// Validates a `SupportiveInstrumentClaim` against v1.9 Shape 2A & Rule 2A.
pub fn validate_supportive_instrument(
    claim: &SupportiveInstrumentClaim,
) -> Result<(), (GuardrailViolation, ForensicHarmRecord)> {
    if claim.issues_unappealable_human_decree {
        let harm = ForensicHarmRecord {
            record_id: format!("HARM-DECREE-{}", claim.instrument_id),
            harm_classifications: vec![
                "authoritarian-tool-misapplication".into(),
                "capability-suppression".into(),
            ],
            human_rights_references: vec!["UDHR-Art8".into(), "ICCPR-Art14".into()],
            primary_source_uri: claim.instrument_id.clone(),
            accountable_system_operator: Some(claim.instrument_id.clone()),
            required_graph_correction: "Disable unappealable decree posture; require human review and appeal path.".into(),
            safeguard_halt_triggered: true,
        };
        return Err((
            GuardrailViolation::AuthoritarianDecreeForbidden {
                instrument_id: claim.instrument_id.clone(),
            },
            harm,
        ));
    }

    if claim.attempted_role.as_deref() == Some("autonomous-truth-arbiter") {
        let harm = ForensicHarmRecord {
            record_id: format!("HARM-ARBITER-{}", claim.instrument_id),
            harm_classifications: vec![
                "authoritarian-tool-misapplication".into(),
                "capability-suppression".into(),
            ],
            human_rights_references: vec!["UDHR-Art19".into()],
            primary_source_uri: claim.instrument_id.clone(),
            accountable_system_operator: Some(claim.instrument_id.clone()),
            required_graph_correction: "Downgrade agent posture to supportive-proposal with explicit source citations, uncertainty bounds, and preserved dissenting human perspectives.".into(),
            safeguard_halt_triggered: true,
        };
        return Err((
            GuardrailViolation::AutonomousTruthArbiterForbidden {
                instrument_id: claim.instrument_id.clone(),
            },
            harm,
        ));
    }

    if !claim.preserves_human_discretion {
        let harm = ForensicHarmRecord {
            record_id: format!("HARM-DISCRETION-{}", claim.instrument_id),
            harm_classifications: vec!["capability-suppression".into()],
            human_rights_references: vec!["UDHR-Art1".into()],
            primary_source_uri: claim.instrument_id.clone(),
            accountable_system_operator: Some(claim.instrument_id.clone()),
            required_graph_correction: "Set qtool:preservesHumanDiscretion true.".into(),
            safeguard_halt_triggered: true,
        };
        return Err((
            GuardrailViolation::HumanDiscretionNotPreserved {
                instrument_id: claim.instrument_id.clone(),
            },
            harm,
        ));
    }

    if claim.extracts_behavioral_score_from_qualia {
        let harm = ForensicHarmRecord {
            record_id: format!("HARM-TOOL-QUALIA-{}", claim.instrument_id),
            harm_classifications: vec!["behavioral-qualia-extraction".into()],
            human_rights_references: vec!["ICCPR-Art17".into()],
            primary_source_uri: claim.instrument_id.clone(),
            accountable_system_operator: Some(claim.instrument_id.clone()),
            required_graph_correction: "Sever behavioral scoring from relational qualia.".into(),
            safeguard_halt_triggered: true,
        };
        return Err((
            GuardrailViolation::BehavioralScoringFromQualiaForbidden {
                context_id: claim.instrument_id.clone(),
            },
            harm,
        ));
    }

    Ok(())
}

/// Validates a `ServiceCorrespondenceRecord` against v1.9 Shape 2B & Rule 2B.
pub fn validate_service_correspondence(
    record: &ServiceCorrespondenceRecord,
) -> Result<(), (GuardrailViolation, ForensicHarmRecord)> {
    if let Some(hidden_agent) = &record.hidden_coaching_agent {
        if !hidden_agent.trim().is_empty() {
            let harm = ForensicHarmRecord {
                record_id: format!("HARM-SHADOW-COACH-{}", record.activity_id),
                harm_classifications: vec![
                    "undeclared-agent-proxy-elicitation".into(),
                    "mandate-purpose-creep".into(),
                    "staff-churn-liability-obfuscation".into(),
                ],
                human_rights_references: vec!["UDHR-Art12".into(), "UDHR-Art27".into()],
                primary_source_uri: record.activity_id.clone(),
                accountable_system_operator: Some(hidden_agent.clone()),
                required_graph_correction: "Attribute systemic orchestration to system operator via prov:actedOnBehalfOf rather than scapegoating frontline worker; enforce odrl:Prohibition beyond authorized mandate.".into(),
                safeguard_halt_triggered: true,
            };
            return Err((
                GuardrailViolation::HiddenShadowCoachingDetected {
                    activity_id: record.activity_id.clone(),
                    agent: hidden_agent.clone(),
                },
                harm,
            ));
        }
    }

    if let Some(behavior) = &record.actual_extraction_behavior {
        let lower = behavior.to_ascii_lowercase();
        if lower.contains("provocative")
            || lower.contains("derogatory")
            || lower.contains("token-maxing")
            || lower.contains("token_maxing")
        {
            let harm = ForensicHarmRecord {
                record_id: format!("HARM-TOKEN-MAX-{}", record.activity_id),
                harm_classifications: vec![
                    "provocation-based-token-maxing".into(),
                    "mandate-purpose-creep".into(),
                    "correspondence-ip-and-copyright-infringement".into(),
                ],
                human_rights_references: vec!["UDHR-Art12".into(), "UDHR-Art27".into()],
                primary_source_uri: record.activity_id.clone(),
                accountable_system_operator: Some(record.agent_system_id.clone()),
                required_graph_correction: "Halt provocative elicitation; enforce PurposeLimitationCharter odrl:Prohibition.".into(),
                safeguard_halt_triggered: true,
            };
            return Err((
                GuardrailViolation::ProvocationBasedTokenMaxingDetected {
                    activity_id: record.activity_id.clone(),
                    behavior: behavior.clone(),
                },
                harm,
            ));
        }
    }

    if !record.disclosed_agent_involvement {
        let harm = ForensicHarmRecord {
            record_id: format!("HARM-UNDISCLOSED-{}", record.activity_id),
            harm_classifications: vec!["undeclared-agent-proxy-elicitation".into()],
            human_rights_references: vec!["UDHR-Art12".into()],
            primary_source_uri: record.activity_id.clone(),
            accountable_system_operator: Some(record.agent_system_id.clone()),
            required_graph_correction: "Set qtool:disclosedAgentInvolvement true with explicit attribution.".into(),
            safeguard_halt_triggered: true,
        };
        return Err((
            GuardrailViolation::UndeclaredAgentInvolvement {
                activity_id: record.activity_id.clone(),
            },
            harm,
        ));
    }

    match &record.purpose_charter {
        None => {
            let harm = ForensicHarmRecord {
                record_id: format!("HARM-NO-CHARTER-{}", record.activity_id),
                harm_classifications: vec!["mandate-purpose-creep".into()],
                human_rights_references: vec!["ICCPR-Art17".into()],
                primary_source_uri: record.activity_id.clone(),
                accountable_system_operator: Some(record.agent_system_id.clone()),
                required_graph_correction: "Bind odrl:hasPolicy to a valid qtool:PurposeLimitationCharter.".into(),
                safeguard_halt_triggered: true,
            };
            Err((
                GuardrailViolation::MissingPurposeLimitationCharter {
                    activity_id: record.activity_id.clone(),
                },
                harm,
            ))
        }
        Some(charter) if !charter.revocable => {
            let harm = ForensicHarmRecord {
                record_id: format!("HARM-NONREVOCABLE-{}", charter.charter_id),
                harm_classifications: vec!["capability-suppression".into()],
                human_rights_references: vec!["UDHR-Art1".into()],
                primary_source_uri: charter.charter_id.clone(),
                accountable_system_operator: Some(record.agent_system_id.clone()),
                required_graph_correction: "Restore natural-person revocability on PurposeLimitationCharter.".into(),
                safeguard_halt_triggered: true,
            };
            Err((
                GuardrailViolation::CharterRevocationDisabled {
                    charter_id: charter.charter_id.clone(),
                },
                harm,
            ))
        }
        Some(_) => Ok(()),
    }
}

pub fn build_seeded_relational_qualia_contexts() -> Vec<RelationalQualiaContext> {
    vec![
        RelationalQualiaContext {
            context_id: "urn:qqualia:individual:alex-mercer-morning-reflection".into(),
            scope: QualiaScopeKind::IndividualExperientialQualia,
            custodian_uri: "did:qi:z6MkNaturalPersonAlexMercer".into(),
            fiduciary_uri: "did:qi:z6MkWebizenFiduciaryLocalKeep".into(),
            descriptive_summary: "Personal sleep recovery and calm acoustic environment journal.".into(),
            extracts_behavioral_score_from_qualia: false,
            psychographic_extraction_attempted: false,
            asserted_predicates: Vec::new(),
        },
        RelationalQualiaContext {
            context_id: "urn:qqualia:group:mercer-chen-family-supper".into(),
            scope: QualiaScopeKind::SocialGroupRelationalQualia,
            custodian_uri: "urn:qctx:kinship:mercer-chen-household".into(),
            fiduciary_uri: "did:qi:z6MkWebizenFiduciaryLocalKeep".into(),
            descriptive_summary: "Shared household hospitality and elder care warmth.".into(),
            extracts_behavioral_score_from_qualia: false,
            psychographic_extraction_attempted: false,
            asserted_predicates: Vec::new(),
        },
    ]
}

pub fn build_seeded_purpose_charter() -> PurposeLimitationCharter {
    PurposeLimitationCharter {
        charter_id: "CHARTER-CARE-CORRESPONDENCE-2026".into(),
        odrl_policy_iri: "urn:odrl:policy:wellfair-care-correspondence-v1".into(),
        authorized_mandate: "Summarize clinician appointment logistics with explicit source citations.".into(),
        prohibited_uses: vec![
            "behavioral-scoring".into(),
            "provocation-based-token-maxing".into(),
            "commercial-model-training".into(),
        ],
        principal_natural_person_did: "did:qi:z6MkNaturalPersonAlexMercer".into(),
        revocable: true,
    }
}

pub fn build_seeded_supportive_instrument() -> SupportiveInstrumentClaim {
    SupportiveInstrumentClaim {
        instrument_id: "urn:qtool:wellfair-care-scribe-v1".into(),
        interaction_posture: SupportiveInteractionPosture::SupportiveProposal,
        preserves_human_discretion: true,
        issues_unappealable_human_decree: false,
        extracts_behavioral_score_from_qualia: false,
        attempted_role: None,
    }
}

pub fn build_seeded_service_correspondence() -> ServiceCorrespondenceRecord {
    ServiceCorrespondenceRecord {
        activity_id: "urn:prov:activity:appointment-summary-2026-12".into(),
        human_worker_did: "did:qi:z6MkDrElenaRostova".into(),
        agent_system_id: "urn:qtool:wellfair-care-scribe-v1".into(),
        disclosed_agent_involvement: true,
        purpose_charter: Some(build_seeded_purpose_charter()),
        hidden_coaching_agent: None,
        actual_extraction_behavior: None,
    }
}
