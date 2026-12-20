//! Fiduciary surfaces, additive `HumanBelongingContinuum`, supportive-instrument
//! guardrails, `ViewLens` / `AssistiveMicroLens` controls, and 9-stage `qprod:*`
//! workflow tracking under the canonical `https://ns.civics.au/*` lexicon (v1.9).

use serde::{Deserialize, Serialize};
use std::fmt;

use crate::rdf::generate_rdf_prefixes;
use crate::shapes::{validate_fiduciary_turtle, ValidationReport};

pub const NS_WEBIZEN: &str = "https://ns.civics.au/webizen/fiduciary#";
pub const NS_QCTX: &str = "https://ns.civics.au/qualiadb/infosphere-layers#";
pub const NS_QDB: &str = "https://ns.civics.au/qualiadb/core#";
pub const NS_QREL: &str = "https://ns.civics.au/qualiadb/relations#";
pub const NS_QQUALIA: &str = "https://ns.civics.au/qualiadb/relational-qualia#";
pub const NS_QTOOL: &str = "https://ns.civics.au/qualiadb/tool-modality#";
pub const NS_QPROD: &str = "https://ns.civics.au/qualiadb/production#";
pub const NS_ODRL: &str = "http://www.w3.org/ns/odrl/2/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiduciaryError {
    EmptyIdentifier(&'static str),
    InvalidIri(&'static str),
    BloodQuantumProhibited(String),
    ExclusiveRacialCheckboxProhibited(String),
    ProhibitedOwlAssertionOnPerson(String),
    HumanDiscretionRequired,
    UnappealableDecreeProhibited,
    BehavioralQualiaScoringProhibited,
    UndisclosedAgentInvolvement,
    AdversarialProvocationProhibited,
    PurposeLimitationViolated(&'static str),
}

impl fmt::Display for FiduciaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier(field) => write!(f, "required identifier is empty: {}", field),
            Self::InvalidIri(field) => write!(f, "invalid IRI characters in field: {}", field),
            Self::BloodQuantumProhibited(v) => write!(f, "blood-quantum fraction prohibited: {}", v),
            Self::ExclusiveRacialCheckboxProhibited(v) => write!(f, "single-box racial exclusion prohibited: {}", v),
            Self::ProhibitedOwlAssertionOnPerson(v) => write!(f, "prohibited OWL assertion on NaturalPerson: {}", v),
            Self::HumanDiscretionRequired => write!(f, "SupportiveInstrument must preserve human discretion"),
            Self::UnappealableDecreeProhibited => write!(f, "unappealable human decrees are prohibited"),
            Self::BehavioralQualiaScoringProhibited => write!(f, "behavioral scoring from relational qualia is prohibited"),
            Self::UndisclosedAgentInvolvement => write!(f, "agent involvement in service activity must be disclosed"),
            Self::AdversarialProvocationProhibited => write!(f, "adversarial provocation elicitation is prohibited"),
            Self::PurposeLimitationViolated(r) => write!(f, "PurposeLimitationCharter violated: {}", r),
        }
    }
}

impl std::error::Error for FiduciaryError {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SensorySafetyMode {
    #[default]
    #[serde(rename = "serene-hospitality-default")]
    SereneHospitalityDefault,
    #[serde(rename = "gentle-contemplative")]
    GentleContemplative,
    #[serde(rename = "intergenerational-high-clarity")]
    IntergenerationalHighClarity,
    #[serde(rename = "research-full-telemetry")]
    ResearchFullTelemetry,
}

impl SensorySafetyMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SereneHospitalityDefault => "serene-hospitality-default",
            Self::GentleContemplative => "gentle-contemplative",
            Self::IntergenerationalHighClarity => "intergenerational-high-clarity",
            Self::ResearchFullTelemetry => "research-full-telemetry",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ViewLens {
    #[default]
    PageLens,
    MapLens,
    SpatialLens,
}

impl ViewLens {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PageLens => "PageLens",
            Self::MapLens => "MapLens",
            Self::SpatialLens => "SpatialLens",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssistiveMicroLens {
    #[default]
    MacroConversational,
    MesoscopicCloseInspection,
    MicroscopicHistological,
}

impl AssistiveMicroLens {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MacroConversational => "macro-conversational",
            Self::MesoscopicCloseInspection => "mesoscopic-close-inspection",
            Self::MicroscopicHistological => "microscopic-histological",
        }
    }

    pub const fn scale_range_m(self) -> (f64, f64) {
        match self {
            Self::MacroConversational => (1.0, 1_000.0),
            Self::MesoscopicCloseInspection => (1e-3, 1.0),
            Self::MicroscopicHistological => (1e-9, 1e-6),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProductionStage {
    #[default]
    Stage1Discover,
    Stage2Specify,
    Stage3Plan,
    Stage4Craft,
    Stage5Substantiate,
    Stage6Actuate,
    Stage7Accept,
    Stage8Derive,
    Stage9SealAndStream,
}

impl ProductionStage {
    pub const ALL: [Self; 9] = [
        Self::Stage1Discover,
        Self::Stage2Specify,
        Self::Stage3Plan,
        Self::Stage4Craft,
        Self::Stage5Substantiate,
        Self::Stage6Actuate,
        Self::Stage7Accept,
        Self::Stage8Derive,
        Self::Stage9SealAndStream,
    ];

    const fn meta(self) -> (u8, &'static str, &'static str, &'static str, &'static str) {
        match self {
            Self::Stage1Discover => (1, "STAGE-1:DISCOVER", "qprod:Stage1_Discover", "https://ns.civics.au/qualiadb/production#Stage1_Discover", "Discovery & Investigation"),
            Self::Stage2Specify => (2, "STAGE-2:SPECIFY", "qprod:Stage2_Specify", "https://ns.civics.au/qualiadb/production#Stage2_Specify", "Material Processing & Requirements Definition"),
            Self::Stage3Plan => (3, "STAGE-3:PLAN", "qprod:Stage3_Plan", "https://ns.civics.au/qualiadb/production#Stage3_Plan", "Production Planning & Synthesis Blueprint"),
            Self::Stage4Craft => (4, "STAGE-4:CRAFT", "qprod:Stage4_Craft", "https://ns.civics.au/qualiadb/production#Stage4_Craft", "Form-Crafting (Morphological Shaping)"),
            Self::Stage5Substantiate => (5, "STAGE-5:SUBSTANTIATE", "qprod:Stage5_Substantiate", "https://ns.civics.au/qualiadb/production#Stage5_Substantiate", "Substantiating (Matter & Wave Calibration)"),
            Self::Stage6Actuate => (6, "STAGE-6:ACTUATE", "qprod:Stage6_Actuate", "https://ns.civics.au/qualiadb/production#Stage6_Actuate", "Actuating, Rigging & Narrative Weaving"),
            Self::Stage7Accept => (7, "STAGE-7:ACCEPT", "qprod:Stage7_Accept", "https://ns.civics.au/qualiadb/production#Stage7_Accept", "Characterization & Quality Acceptance Audit"),
            Self::Stage8Derive => (8, "STAGE-8:DERIVE", "qprod:Stage8_Derive", "https://ns.civics.au/qualiadb/production#Stage8_Derive", "Multi-Tier Derivative & LOD Compilation"),
            Self::Stage9SealAndStream => (9, "STAGE-9:SEAL-STREAM", "qprod:Stage9_SealAndStream", "https://ns.civics.au/qualiadb/production#Stage9_SealAndStream", "Chronicle Sealing & Adaptive Streaming Packaging"),
        }
    }

    pub const fn stage_number(self) -> u8 { self.meta().0 }
    pub const fn stage_acronym(self) -> &'static str { self.meta().1 }
    pub const fn rdf_curie(self) -> &'static str { self.meta().2 }
    pub const fn rdf_iri(self) -> &'static str { self.meta().3 }
    pub const fn human_name(self) -> &'static str { self.meta().4 }
}

/// Personal `webizen:InformaticsFiduciary` vault boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InformaticsFiduciaryVault {
    pub fiduciary_did: String,
    pub steward_person_did: String,
    pub sensory_safety_mode: SensorySafetyMode,
    pub active_lens: ViewLens,
    pub assistive_micro_lens: AssistiveMicroLens,
    pub user_controlled_time_scrubbing: bool,
    pub epistemic_provenance_overlay_toggle: bool,
    pub active_production_stage: ProductionStage,
}

impl InformaticsFiduciaryVault {
    pub fn new(
        fiduciary_did: impl Into<String>,
        steward_person_did: impl Into<String>,
    ) -> Result<Self, FiduciaryError> {
        let vault = Self {
            fiduciary_did: fiduciary_did.into(),
            steward_person_did: steward_person_did.into(),
            sensory_safety_mode: SensorySafetyMode::SereneHospitalityDefault,
            active_lens: ViewLens::PageLens,
            assistive_micro_lens: AssistiveMicroLens::MacroConversational,
            user_controlled_time_scrubbing: true,
            epistemic_provenance_overlay_toggle: true,
            active_production_stage: ProductionStage::Stage1Discover,
        };
        vault.validate()?;
        Ok(vault)
    }

    pub fn switch_lens(&mut self, lens: ViewLens) { self.active_lens = lens; }
    pub fn switch_to_page_lens(&mut self) { self.active_lens = ViewLens::PageLens; }
    pub fn switch_to_map_lens(&mut self) { self.active_lens = ViewLens::MapLens; }
    pub fn switch_to_spatial_lens(&mut self) { self.active_lens = ViewLens::SpatialLens; }
    pub fn set_assistive_micro_lens(&mut self, band: AssistiveMicroLens) { self.assistive_micro_lens = band; }
    pub fn set_sensory_safety_mode(&mut self, mode: SensorySafetyMode) { self.sensory_safety_mode = mode; }
    pub fn set_production_stage(&mut self, stage: ProductionStage) { self.active_production_stage = stage; }

    pub fn validate(&self) -> Result<(), FiduciaryError> {
        validate_iri_token(&self.fiduciary_did, "fiduciary_did")?;
        validate_iri_token(&self.steward_person_did, "steward_person_did")
    }

    pub fn to_turtle(&self) -> Result<String, FiduciaryError> {
        self.validate()?;
        let (min_m, max_m) = self.assistive_micro_lens.scale_range_m();
        let mut out = generate_rdf_prefixes();
        out.push_str(&format!(
            "<{}> a webizen:InformaticsFiduciary ;\n\
             \tprov:actedOnBehalfOf <{}> ;\n\
             \tqprod:activeProductionStage {} ;\n\
             \tqprod:stageAcronym {:?} .\n\n\
             <{}> a qdb:NaturalPerson ;\n\
             \tqrel:attestsInalienableNature qdb:InalienableHumanNature ;\n\
             \tqdb:stewardedByFiduciary <{}> .\n\n\
             <urn:webizen:lens:{}> a qdb:SpatialLens ;\n\
             \tqdb:governedByFiduciary <{}> ;\n\
             \tqdb:sensorySafetyMode {:?} ;\n\
             \tqdb:activeViewLens {:?} ;\n\
             \tqdb:providesFallbackLens \"PageLens_and_MapLens\" ;\n\
             \tqdb:assistiveMicroLensBand {:?} ;\n\
             \tqdb:assistiveScaleMinMeters {} ;\n\
             \tqdb:assistiveScaleMaxMeters {} ;\n\
             \tqdb:requireUserControlledTimeScrubbing {} ;\n\
             \tqdb:requireEpistemicProvenanceOverlayToggle {} .\n",
            self.fiduciary_did,
            self.steward_person_did,
            self.active_production_stage.rdf_curie(),
            self.active_production_stage.stage_acronym(),
            self.steward_person_did,
            self.fiduciary_did,
            sanitize_urn_segment(&self.fiduciary_did),
            self.fiduciary_did,
            self.sensory_safety_mode.as_str(),
            self.active_lens.as_str(),
            self.assistive_micro_lens.as_str(),
            min_m,
            max_m,
            self.user_controlled_time_scrubbing,
            self.epistemic_provenance_overlay_toggle,
        ));
        Ok(out)
    }
}

/// Strictly additive, non-exclusive human belonging model (`qctx:HumanBelongingContinuum`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanBelongingContinuum {
    pub person_did: String,
    pub fiduciary_did: Option<String>,
    pub ancestral_bioregional_lineages: Vec<String>,
    pub custodial_knowledge_stewardships: Vec<String>,
    pub natal_and_lived_belongings: Vec<String>,
    pub kinship_of_love_and_nurture: Vec<String>,
    pub developmental_nurture_weaves: Vec<String>,
}

impl HumanBelongingContinuum {
    pub fn new(
        person_did: impl Into<String>,
        fiduciary_did: Option<String>,
    ) -> Result<Self, FiduciaryError> {
        let person_did = person_did.into();
        validate_iri_token(&person_did, "person_did")?;
        if let Some(ref fid) = fiduciary_did {
            validate_iri_token(fid, "fiduciary_did")?;
        }
        Ok(Self { person_did, fiduciary_did, ..Self::default() })
    }

    fn push_facet(target: &mut Vec<String>, entry: impl Into<String>) -> Result<(), FiduciaryError> {
        let val = entry.into();
        validate_belonging_entry(&val)?;
        target.push(val);
        Ok(())
    }

    pub fn add_ancestral_bioregional_lineage(&mut self, e: impl Into<String>) -> Result<(), FiduciaryError> {
        Self::push_facet(&mut self.ancestral_bioregional_lineages, e)
    }
    pub fn add_custodial_knowledge_stewardship(&mut self, e: impl Into<String>) -> Result<(), FiduciaryError> {
        Self::push_facet(&mut self.custodial_knowledge_stewardships, e)
    }
    pub fn add_natal_and_lived_belonging(&mut self, e: impl Into<String>) -> Result<(), FiduciaryError> {
        Self::push_facet(&mut self.natal_and_lived_belongings, e)
    }
    pub fn add_kinship_of_love_and_nurture(&mut self, e: impl Into<String>) -> Result<(), FiduciaryError> {
        Self::push_facet(&mut self.kinship_of_love_and_nurture, e)
    }
    pub fn add_developmental_nurture_weave(&mut self, e: impl Into<String>) -> Result<(), FiduciaryError> {
        Self::push_facet(&mut self.developmental_nurture_weaves, e)
    }

    pub fn validate(&self) -> Result<(), FiduciaryError> {
        validate_iri_token(&self.person_did, "person_did")?;
        if let Some(ref fid) = self.fiduciary_did {
            validate_iri_token(fid, "fiduciary_did")?;
        }
        for entry in self
            .ancestral_bioregional_lineages
            .iter()
            .chain(&self.custodial_knowledge_stewardships)
            .chain(&self.natal_and_lived_belongings)
            .chain(&self.kinship_of_love_and_nurture)
            .chain(&self.developmental_nurture_weaves)
        {
            validate_belonging_entry(entry)?;
        }
        Ok(())
    }

    pub fn to_turtle(&self) -> Result<String, FiduciaryError> {
        self.validate()?;
        let mut out = generate_rdf_prefixes();
        out.push_str(&format!(
            "<{}> a qdb:NaturalPerson ;\n\tqrel:attestsInalienableNature qdb:InalienableHumanNature",
            self.person_did
        ));
        if let Some(ref fid) = self.fiduciary_did {
            out.push_str(&format!(" ;\n\tqdb:stewardedByFiduciary <{}>", fid));
        }
        for (pred, items) in [
            ("qctx:ancestralBioregionalLineage", &self.ancestral_bioregional_lineages),
            ("qctx:custodialKnowledgeStewardship", &self.custodial_knowledge_stewardships),
            ("qctx:natalAndLivedBelonging", &self.natal_and_lived_belongings),
            ("qctx:kinshipOfLoveAndNurture", &self.kinship_of_love_and_nurture),
            ("qctx:developmentalNurtureWeave", &self.developmental_nurture_weaves),
        ] {
            for item in items {
                out.push_str(&format!(" ;\n\t{} {:?}", pred, item));
            }
        }
        out.push_str(" .\n");
        if let Some(ref fid) = self.fiduciary_did {
            out.push_str(&format!("<{}> a webizen:InformaticsFiduciary .\n", fid));
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InteractionPosture {
    #[serde(rename = "supportive-proposal")]
    SupportiveProposal,
    #[serde(rename = "transparent-verification")]
    TransparentVerification,
    #[serde(rename = "artisanal-instrument")]
    ArtisanalInstrument,
    #[serde(rename = "fiduciary-stewardship")]
    FiduciaryStewardship,
}

impl InteractionPosture {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SupportiveProposal => "supportive-proposal",
            Self::TransparentVerification => "transparent-verification",
            Self::ArtisanalInstrument => "artisanal-instrument",
            Self::FiduciaryStewardship => "fiduciary-stewardship",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurposeLimitationCharter {
    pub charter_id: String,
    pub mandated_purpose_scope: String,
    pub prohibits_secondary_intelligence_harvesting: bool,
    pub prohibits_unauthorized_model_training: bool,
    pub respects_author_copyright_and_moral_rights: bool,
}

impl PurposeLimitationCharter {
    pub fn validate(&self) -> Result<(), FiduciaryError> {
        validate_iri_token(&self.charter_id, "charter_id")?;
        if self.mandated_purpose_scope.trim().is_empty() { return Err(FiduciaryError::EmptyIdentifier("mandated_purpose_scope")); }
        if !self.prohibits_secondary_intelligence_harvesting { return Err(FiduciaryError::PurposeLimitationViolated("secondary intelligence harvesting must be prohibited")); }
        if !self.prohibits_unauthorized_model_training { return Err(FiduciaryError::PurposeLimitationViolated("unauthorized model training must be prohibited")); }
        if !self.respects_author_copyright_and_moral_rights { return Err(FiduciaryError::PurposeLimitationViolated("author copyright and moral rights must be respected")); }
        Ok(())
    }
}

/// Enforces `qtool:SupportiveToolSuitabilityShape` (2A) and `qtool:ServiceCorrespondenceIntegrityShape` (2B).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupportiveInstrumentGuardrail {
    pub instrument_id: String,
    pub associated_actor_id: String,
    pub interaction_posture: InteractionPosture,
    pub preserves_human_discretion: bool,
    pub issues_unappealable_human_decree: bool,
    pub extracts_behavioral_score_from_qualia: bool,
    pub disclosed_agent_involvement: bool,
    pub employs_adversarial_provocation_elicitation: bool,
    pub purpose_charter: PurposeLimitationCharter,
}

impl SupportiveInstrumentGuardrail {
    pub fn validate(&self) -> Result<(), FiduciaryError> {
        validate_iri_token(&self.instrument_id, "instrument_id")?;
        validate_iri_token(&self.associated_actor_id, "associated_actor_id")?;
        if !self.preserves_human_discretion { return Err(FiduciaryError::HumanDiscretionRequired); }
        if self.issues_unappealable_human_decree { return Err(FiduciaryError::UnappealableDecreeProhibited); }
        if self.extracts_behavioral_score_from_qualia { return Err(FiduciaryError::BehavioralQualiaScoringProhibited); }
        if !self.disclosed_agent_involvement { return Err(FiduciaryError::UndisclosedAgentInvolvement); }
        if self.employs_adversarial_provocation_elicitation { return Err(FiduciaryError::AdversarialProvocationProhibited); }
        self.purpose_charter.validate()
    }

    pub fn to_turtle(&self) -> Result<String, FiduciaryError> {
        self.validate()?;
        let mut out = generate_rdf_prefixes();
        out.push_str(&format!(
            "<{c}> a qtool:PurposeLimitationCharter , odrl:Policy ;\n\
             \tqtool:mandatedPurposeScope {s:?} ;\n\
             \tqtool:prohibitsSecondaryIntelligenceHarvesting true ;\n\
             \tqtool:prohibitsUnauthorizedModelTraining true ;\n\
             \tqtool:respectsAuthorCopyrightAndMoralRights true .\n\n\
             <{i}> a qtool:SupportiveInstrument , qtool:PurposeBoundedServiceActivity ;\n\
             \tprov:wasAssociatedWith <{a}> ;\n\
             \tqtool:interactionPosture {p:?} ;\n\
             \tqtool:preservesHumanDiscretion true ;\n\
             \tqtool:disclosedAgentInvolvement true ;\n\
             \todrl:hasPolicy <{c}> .\n",
            c = self.purpose_charter.charter_id,
            s = self.purpose_charter.mandated_purpose_scope,
            i = self.instrument_id,
            a = self.associated_actor_id,
            p = self.interaction_posture.as_str(),
        ));
        Ok(out)
    }
}

pub fn verify_fiduciary_conformance(turtle: &str) -> ValidationReport { validate_fiduciary_turtle(turtle) }

fn validate_iri_token(value: &str, field: &'static str) -> Result<(), FiduciaryError> {
    let trimmed = value.trim();
    if trimmed.is_empty() { return Err(FiduciaryError::EmptyIdentifier(field)); }
    if trimmed.chars().any(|c| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '{' | '}' | '|' | '^' | '\\')) {
        return Err(FiduciaryError::InvalidIri(field));
    }
    Ok(())
}

fn sanitize_urn_segment(input: &str) -> String {
    input.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, ':' | '-' | '_' | '.') { c } else { '-' }).collect()
}

/// Fail-closed check rejecting blood-quantum fractions, single-box racial exclusions,
/// and prohibited OWL assertions (`owl:Thing`, `owl:sameAs`, `owl:Class`) on natural persons.
pub fn validate_belonging_entry(raw: &str) -> Result<(), FiduciaryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() { return Err(FiduciaryError::EmptyIdentifier("belonging_facet")); }
    let lower = trimmed.to_ascii_lowercase();
    if ["owl:thing", "owl#thing", "owl:sameas", "owl#sameas", "owl:class", "owl#class"].iter().any(|p| lower.contains(p)) {
        return Err(FiduciaryError::ProhibitedOwlAssertionOnPerson(trimmed.to_string()));
    }
    if ["blood-quantum", "blood_quantum", "blood quantum", "bloodquantum", "quarter-blood", "half-blood", "full-blood", "half-caste", "octaroon", "quadroon"]
        .iter().any(|p| lower.contains(p)) || contains_blood_fraction_pattern(&lower)
    {
        return Err(FiduciaryError::BloodQuantumProhibited(trimmed.to_string()));
    }
    if ["exclusiveracialcheckbox", "exclusive-racial-checkbox", "mutually-exclusive-racial-checkbox", "racial-checkbox", "racial checkbox", "single-box-race", "single-box racial", "one-race-only", "tribal-caste-exclusion"]
        .iter().any(|p| lower.contains(p))
    {
        return Err(FiduciaryError::ExclusiveRacialCheckboxProhibited(trimmed.to_string()));
    }
    Ok(())
}

fn contains_blood_fraction_pattern(lower: &str) -> bool {
    lower.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')')).any(|tok| {
        tok.split_once('/').is_some_and(|(n, d)| {
            matches!((n.parse::<u32>(), d.parse::<u32>()), (Ok(num), Ok(den)) if num > 0 && (2..=64).contains(&den) && num < den && den.is_power_of_two())
        })
    })
}

#[cfg(test)]
#[path = "fiduciary_tests.rs"]
mod tests;
