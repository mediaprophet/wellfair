// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Additive `qctx:HumanBelongingContinuum` vault model and fail-closed validator.
//!
//! Models all five additive, non-exclusive facets of human belonging under
//! `webizen:InformaticsFiduciary` stewardship while rejecting blood-quantum fractions,
//! single-box racial exclusions, `owl:Thing` typing, `owl:sameAs` over natural persons,
//! and commercial platform ownership claims.

use serde::{Deserialize, Serialize};
use std::fmt;

pub const PRED_BLOOD_QUANTUM_FRACTION: &str = "qctx:bloodQuantumFraction";
pub const PRED_EXCLUSIVE_RACIAL_CHECKBOX: &str = "qctx:exclusiveRacialCheckbox";
pub const PRED_OWL_SAME_AS: &str = "owl:sameAs";
pub const TYPE_OWL_THING: &str = "owl:Thing";
pub const PRED_COMMERCIAL_PLATFORM_OWNER: &str = "qdb:commercialPlatformOwner";
pub const PRED_ASSERTS_OWNERSHIP_OVER_PERSON: &str = "qdb:assertsOwnershipOrEquivalenceOver";

const FULL_OWL_SAME_AS: &str = "http://www.w3.org/2002/07/owl#sameAs";
const FULL_OWL_THING: &str = "http://www.w3.org/2002/07/owl#Thing";

/// The five additive, non-exclusive facets of `qctx:HumanBelongingContinuum`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BelongingFacetKind {
    AncestralBioregionalLineage,
    CustodialKnowledgeStewardship,
    NatalAndLivedBelonging,
    KinshipOfLoveAndNurture,
    DevelopmentalNurtureWeave,
}

impl BelongingFacetKind {
    pub const ALL: [Self; 5] = [
        Self::AncestralBioregionalLineage,
        Self::CustodialKnowledgeStewardship,
        Self::NatalAndLivedBelonging,
        Self::KinshipOfLoveAndNurture,
        Self::DevelopmentalNurtureWeave,
    ];

    pub const fn ontology_iri(self) -> &'static str {
        match self {
            Self::AncestralBioregionalLineage => {
                "https://ns.civics.au/qualiadb/infosphere-layers#AncestralBioregionalLineage"
            }
            Self::CustodialKnowledgeStewardship => {
                "https://ns.civics.au/qualiadb/infosphere-layers#CustodialKnowledgeStewardship"
            }
            Self::NatalAndLivedBelonging => {
                "https://ns.civics.au/qualiadb/infosphere-layers#NatalAndLivedBelonging"
            }
            Self::KinshipOfLoveAndNurture => {
                "https://ns.civics.au/qualiadb/infosphere-layers#KinshipOfLoveAndNurture"
            }
            Self::DevelopmentalNurtureWeave => {
                "https://ns.civics.au/qualiadb/infosphere-layers#DevelopmentalNurtureWeave"
            }
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::AncestralBioregionalLineage => "Ancestral Bioregional Lineage",
            Self::CustodialKnowledgeStewardship => "Custodial Knowledge Stewardship",
            Self::NatalAndLivedBelonging => "Natal & Lived Belonging",
            Self::KinshipOfLoveAndNurture => "Kinship of Love & Nurture",
            Self::DevelopmentalNurtureWeave => "Developmental Nurture Weave",
        }
    }
}

/// Facet 1: `qctx:AncestralBioregionalLineage` — additive ancestral & ecological lineage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AncestralBioregionalLineage {
    pub lineage_uri: String,
    pub bioregion_label: String,
    pub cultural_heritage_label: String,
    pub characterized_place_uri: Option<String>,
}

/// Facet 2: `qctx:CustodialKnowledgeStewardship` — custodial language, lore, or praxis stewardship.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustodialKnowledgeStewardship {
    pub stewardship_uri: String,
    pub tradition_or_praxis: String,
    pub custodial_community_uri: String,
    pub provenance_q42_did: String,
}

/// Facet 3: `qctx:NatalAndLivedBelonging` — birth, home, and lived CharacterizedPlace ties.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NatalAndLivedBelonging {
    pub place_uri: String,
    pub characterized_place_label: String,
    pub lived_period_label: String,
    pub community_role: String,
}

/// Facet 4: `qctx:KinshipOfLoveAndNurture` — family, chosen kinship, and nurturing bonds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KinshipOfLoveAndNurture {
    pub kinship_uri: String,
    pub relation_label: String,
    pub uniting_parent_dids: Vec<String>,
    pub nurtured_child_dids: Vec<String>,
    pub undivided_cultural_heritages: Vec<String>,
}

/// Facet 5: `qctx:DevelopmentalNurtureWeave` — formative life-course Chronicles and Weaves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevelopmentalNurtureWeave {
    pub weave_uri: String,
    pub developmental_epoch: String,
    pub formative_mentors_or_elders: Vec<String>,
    pub chronicle_hmc_did: Option<String>,
}

/// External RDF/N3 assertion candidate checked before admission into a belonging vault.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BelongingAssertion {
    pub subject_uri: String,
    pub predicate_iri: String,
    pub object_value: String,
}

/// Fail-closed validation errors for `qctx:HumanBelongingContinuum`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BelongingValidationError {
    MissingFiduciarySteward,
    EmptyNaturalPersonDid,
    ProhibitedBloodQuantumFraction { subject: String },
    ProhibitedExclusiveRacialCheckbox { subject: String },
    ProhibitedOwlSameAsOverNaturalPerson { subject: String, object: String },
    ProhibitedOwlThingTyping { subject: String },
    ProhibitedCommercialPlatformOwnership { subject: String, platform: String },
}

impl fmt::Display for BelongingValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingFiduciarySteward => {
                write!(f, "HumanBelongingContinuum requires a webizen:InformaticsFiduciary steward")
            }
            Self::EmptyNaturalPersonDid => {
                write!(f, "natural_person_did must not be empty")
            }
            Self::ProhibitedBloodQuantumFraction { subject } => {
                write!(f, "fail-closed: bloodQuantumFraction prohibited on {subject}")
            }
            Self::ProhibitedExclusiveRacialCheckbox { subject } => {
                write!(f, "fail-closed: exclusiveRacialCheckbox prohibited on {subject}")
            }
            Self::ProhibitedOwlSameAsOverNaturalPerson { subject, object } => {
                write!(f, "fail-closed: owl:sameAs prohibited on NaturalPerson {subject} -> {object}")
            }
            Self::ProhibitedOwlThingTyping { subject } => {
                write!(f, "fail-closed: owl:Thing typing prohibited on NaturalPerson {subject}")
            }
            Self::ProhibitedCommercialPlatformOwnership { subject, platform } => {
                write!(
                    f,
                    "fail-closed: commercial platform ownership ({platform}) prohibited over {subject}"
                )
            }
        }
    }
}

impl std::error::Error for BelongingValidationError {}

/// Additive, non-exclusive `qctx:HumanBelongingContinuum` vault for a `qdb:NaturalPerson`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanBelongingContinuum {
    pub natural_person_did: String,
    pub display_name: String,
    pub stewarded_by_fiduciary_uri: String,
    pub ancestral_bioregional_lineages: Vec<AncestralBioregionalLineage>,
    pub custodial_knowledge_stewardships: Vec<CustodialKnowledgeStewardship>,
    pub natal_and_lived_belongings: Vec<NatalAndLivedBelonging>,
    pub kinships_of_love_and_nurture: Vec<KinshipOfLoveAndNurture>,
    pub developmental_nurture_weaves: Vec<DevelopmentalNurtureWeave>,
    pub additional_assertions: Vec<BelongingAssertion>,
}

impl HumanBelongingContinuum {
    /// Total count of additive belonging records across all five facets.
    pub fn total_facet_entries(&self) -> usize {
        self.ancestral_bioregional_lineages.len()
            + self.custodial_knowledge_stewardships.len()
            + self.natal_and_lived_belongings.len()
            + self.kinships_of_love_and_nurture.len()
            + self.developmental_nurture_weaves.len()
    }

    /// Count of populated distinct facets (0..=5).
    pub fn active_facet_count(&self) -> usize {
        let mut count = 0;
        if !self.ancestral_bioregional_lineages.is_empty() {
            count += 1;
        }
        if !self.custodial_knowledge_stewardships.is_empty() {
            count += 1;
        }
        if !self.natal_and_lived_belongings.is_empty() {
            count += 1;
        }
        if !self.kinships_of_love_and_nurture.is_empty() {
            count += 1;
        }
        if !self.developmental_nurture_weaves.is_empty() {
            count += 1;
        }
        count
    }

    /// Fail-closed validation against v1.9 belonging & anti-essentialism invariants.
    pub fn validate(&self) -> Result<(), BelongingValidationError> {
        if self.natural_person_did.trim().is_empty() {
            return Err(BelongingValidationError::EmptyNaturalPersonDid);
        }
        if self.stewarded_by_fiduciary_uri.trim().is_empty() {
            return Err(BelongingValidationError::MissingFiduciarySteward);
        }
        validate_belonging_assertions(&self.additional_assertions)
    }

    /// Admits an external assertion only after fail-closed validation.
    pub fn admit_assertion(
        &mut self,
        assertion: BelongingAssertion,
    ) -> Result<(), BelongingValidationError> {
        validate_single_assertion(&assertion)?;
        self.additional_assertions.push(assertion);
        Ok(())
    }

    /// Exports validated belonging continuum as N3/Turtle triples (zero `owl:Thing` / `owl:sameAs`).
    pub fn to_n3_triples(&self) -> Result<String, BelongingValidationError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str("@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .\n");
        out.push_str("@prefix qctx:    <https://ns.civics.au/qualiadb/infosphere-layers#> .\n");
        out.push_str("@prefix qrel:    <https://ns.civics.au/qualiadb/relations#> .\n");
        out.push_str("@prefix webizen: <https://ns.civics.au/webizen/fiduciary#> .\n\n");
        out.push_str(&format!(
            "<{}> a qdb:NaturalPerson ;\n    qdb:stewardedByFiduciary <{}> ;\n    qrel:attestsInalienableNature qdb:SharedHumanDignity .\n",
            self.natural_person_did, self.stewarded_by_fiduciary_uri
        ));
        out.push_str(&format!(
            "<{}> a webizen:InformaticsFiduciary .\n",
            self.stewarded_by_fiduciary_uri
        ));
        for lineage in &self.ancestral_bioregional_lineages {
            out.push_str(&format!(
                "<{}> qctx:carriesBioregionalLineage <{}> .\n<{}> a qctx:AncestralBioregionalLineage .\n",
                self.natural_person_did, lineage.lineage_uri, lineage.lineage_uri
            ));
        }
        for steward in &self.custodial_knowledge_stewardships {
            out.push_str(&format!(
                "<{}> qctx:holdsCustodialStewardship <{}> .\n<{}> a qctx:CustodialKnowledgeStewardship .\n",
                self.natural_person_did, steward.stewardship_uri, steward.stewardship_uri
            ));
        }
        for place in &self.natal_and_lived_belongings {
            out.push_str(&format!(
                "<{}> qctx:hasNatalAndLivedBelonging <{}> .\n<{}> a qctx:NatalAndLivedBelonging .\n",
                self.natural_person_did, place.place_uri, place.place_uri
            ));
        }
        for kinship in &self.kinships_of_love_and_nurture {
            out.push_str(&format!(
                "<{}> qctx:nurturedWithin <{}> .\n<{}> a qctx:KinshipOfLoveAndNurture .\n",
                self.natural_person_did, kinship.kinship_uri, kinship.kinship_uri
            ));
        }
        for weave in &self.developmental_nurture_weaves {
            out.push_str(&format!(
                "<{}> qctx:hasDevelopmentalNurtureWeave <{}> .\n<{}> a qctx:DevelopmentalNurtureWeave .\n",
                self.natural_person_did, weave.weave_uri, weave.weave_uri
            ));
        }
        Ok(out)
    }
}

/// Validates a slice of assertions fail-closed against all prohibited v1.9 constructs.
pub fn validate_belonging_assertions(
    assertions: &[BelongingAssertion],
) -> Result<(), BelongingValidationError> {
    for assertion in assertions {
        validate_single_assertion(assertion)?;
    }
    Ok(())
}

fn validate_single_assertion(
    assertion: &BelongingAssertion,
) -> Result<(), BelongingValidationError> {
    let pred = assertion.predicate_iri.trim();
    let obj = assertion.object_value.trim();

    if pred == PRED_BLOOD_QUANTUM_FRACTION || pred.ends_with("#bloodQuantumFraction") {
        return Err(BelongingValidationError::ProhibitedBloodQuantumFraction {
            subject: assertion.subject_uri.clone(),
        });
    }
    if pred == PRED_EXCLUSIVE_RACIAL_CHECKBOX || pred.ends_with("#exclusiveRacialCheckbox") {
        return Err(BelongingValidationError::ProhibitedExclusiveRacialCheckbox {
            subject: assertion.subject_uri.clone(),
        });
    }
    if pred == PRED_OWL_SAME_AS || pred == FULL_OWL_SAME_AS {
        return Err(
            BelongingValidationError::ProhibitedOwlSameAsOverNaturalPerson {
                subject: assertion.subject_uri.clone(),
                object: assertion.object_value.clone(),
            },
        );
    }
    if (pred == "rdf:type" || pred == "a" || pred == "http://www.w3.org/1999/02/22-rdf-syntax-ns#type")
        && (obj == TYPE_OWL_THING || obj == FULL_OWL_THING)
    {
        return Err(BelongingValidationError::ProhibitedOwlThingTyping {
            subject: assertion.subject_uri.clone(),
        });
    }
    if pred == PRED_COMMERCIAL_PLATFORM_OWNER
        || pred == PRED_ASSERTS_OWNERSHIP_OVER_PERSON
        || pred.ends_with("#commercialPlatformOwner")
        || pred.ends_with("#assertsOwnershipOrEquivalenceOver")
    {
        return Err(
            BelongingValidationError::ProhibitedCommercialPlatformOwnership {
                subject: assertion.subject_uri.clone(),
                platform: assertion.object_value.clone(),
            },
        );
    }
    Ok(())
}

/// Implements N3Logic Rule 2: propagates undivided poly-ancestral lineages and cultural
/// heritages from both parents into a child's additive `HumanBelongingContinuum`.
pub fn inherit_undivided_poly_ancestral_heritage(
    parent_a: &HumanBelongingContinuum,
    parent_b: &HumanBelongingContinuum,
    kinship: &KinshipOfLoveAndNurture,
    child: &mut HumanBelongingContinuum,
) -> Result<usize, BelongingValidationError> {
    parent_a.validate()?;
    parent_b.validate()?;
    child.validate()?;

    let mut added = 0usize;
    for lineage in parent_a
        .ancestral_bioregional_lineages
        .iter()
        .chain(parent_b.ancestral_bioregional_lineages.iter())
    {
        if !child
            .ancestral_bioregional_lineages
            .iter()
            .any(|existing| existing.lineage_uri == lineage.lineage_uri)
        {
            child.ancestral_bioregional_lineages.push(lineage.clone());
            added += 1;
        }
    }

    if !child
        .kinships_of_love_and_nurture
        .iter()
        .any(|k| k.kinship_uri == kinship.kinship_uri)
    {
        child.kinships_of_love_and_nurture.push(kinship.clone());
        added += 1;
    }
    Ok(added)
}

/// Builds a seeded, validated `HumanBelongingContinuum` covering all 5 additive facets.
pub fn build_seeded_belonging_continuum() -> HumanBelongingContinuum {
    HumanBelongingContinuum {
        natural_person_did: "did:qi:z6MkNaturalPersonAlexMercer".into(),
        display_name: "Alex Mercer".into(),
        stewarded_by_fiduciary_uri: "did:qi:z6MkWebizenFiduciaryLocalKeep".into(),
        ancestral_bioregional_lineages: vec![
            AncestralBioregionalLineage {
                lineage_uri: "urn:qctx:lineage:murray-darling-riverina".into(),
                bioregion_label: "Murray-Darling Riverina Bioregion".into(),
                cultural_heritage_label: "Riverina Rural & Botanical Stewardship".into(),
                characterized_place_uri: Some("did:q42:step:murray-riverina".into()),
            },
            AncestralBioregionalLineage {
                lineage_uri: "urn:qctx:lineage:celtic-atlantic-maritime".into(),
                bioregion_label: "North Atlantic Coastal Uplands".into(),
                cultural_heritage_label: "Maritime Carpentry & Oral Songcraft".into(),
                characterized_place_uri: None,
            },
        ],
        custodial_knowledge_stewardships: vec![CustodialKnowledgeStewardship {
            stewardship_uri: "urn:qctx:stewardship:temperate-eucalypt-botany".into(),
            tradition_or_praxis: "Temperate Eucalypt & Saponin Field Ethnobotany".into(),
            custodial_community_uri: "urn:webizen:commons:gippsland-naturalists".into(),
            provenance_q42_did: "did:q42:stewardship:eucalypt-praxis-v1".into(),
        }],
        natal_and_lived_belongings: vec![NatalAndLivedBelonging {
            place_uri: "urn:qctx:place:melbourne-yarra-watershed".into(),
            characterized_place_label: "Yarra Watershed CharacterizedPlace".into(),
            lived_period_label: "1992–Present".into(),
            community_role: "Neighborhood Mutual-Aid & Health Advocate".into(),
        }],
        kinships_of_love_and_nurture: vec![KinshipOfLoveAndNurture {
            kinship_uri: "urn:qctx:kinship:mercer-chen-household".into(),
            relation_label: "Multi-Generational Household of Care & Nurture".into(),
            uniting_parent_dids: vec![
                "did:qi:z6MkParentMercer".into(),
                "did:qi:z6MkParentChen".into(),
            ],
            nurtured_child_dids: vec!["did:qi:z6MkChildSamMercerChen".into()],
            undivided_cultural_heritages: vec![
                "Riverina Botanical Stewardship".into(),
                "Cantonese Culinary & Herbal Care".into(),
            ],
        }],
        developmental_nurture_weaves: vec![DevelopmentalNurtureWeave {
            weave_uri: "urn:qctx:weave:community-apprenticeship-2010-2026".into(),
            developmental_epoch: "Adolescence to Adult Caregiving (2010–2026)".into(),
            formative_mentors_or_elders: vec![
                "Dr. Elena Rostova (Clinical Mentor)".into(),
                "Uncle Arthur Bell (Watershed Elder)".into(),
            ],
            chronicle_hmc_did: Some("did:q42:hmc:yarra-watershed-chronicle".into()),
        }],
        additional_assertions: Vec::new(),
    }
}
