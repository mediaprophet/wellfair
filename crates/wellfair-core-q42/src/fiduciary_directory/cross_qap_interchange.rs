//! Pillar 2: Universal Cross-Qap File Interchange (`qualia://library/<artifact-id>`).
//!
//! Enables files imported or authored in one Qap (`SanctuaryImports`, `HypermediaLibraryFileSystem`,
//! `QdpDomainMail`, `PoetHyperCanvas`, `WellFairSanctuary`, `CooperativeProjects`) to be
//! referenced, presented, or attached across any other Qap subject to permissions and
//! `spc:PersistenceClass` (`https://ns.webcivics.net/social-permissive-commons/`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::evidentiary_cold_archiver_qar::PreservedEvidentiaryTimestamps;
use crate::sanctuary_ingest::{FormalSanctuaryCategory, ImportSourceKind, StagingLifecycleState};
use serde::{Deserialize, Serialize};

use super::evidence_informatics::DigitalEvidenceInformaticsEnvelope;
use super::fiduciary_personas_jurisdiction::ProfessionalRoleSector;

/// Canonical QualiaDB Qap applications that can produce, reference, attach, or render an
/// `InterchangeableLibraryArtifact` via the `qualia://library/<artifact-id>` virtual file-system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum QapAppConsumer {
    /// Sanctuary Uncategorized Intake & Importers (`sanctuary://intake/uncategorized`).
    SanctuaryImports,
    /// Hypermedia-Library (the universal virtual file-system & aspect graph).
    HypermediaLibraryFileSystem,
    /// Domain-Based QDP Mail & Communications (`draft-webcivics-QDP`).
    QdpDomainMail,
    /// Webizen Poet (HyperCanvas, Forensic Workbench, 9-Tab Ontology Studio & Verifiable PDF Printer).
    PoetHyperCanvas,
    /// Webizen WellFair (Personal Sanctuary, Telehealth rPPG, 10D HRA Anatomy & Specialist Leases).
    WellFairSanctuary,
    /// Cooperative Projects (WBS/CPM, 6-Profile Double-Entry Ledger, 9-Stage Compensation & Chat-Graph).
    CooperativeProjects,
}

impl QapAppConsumer {
    pub const ALL: &'static [QapAppConsumer] = &[
        Self::SanctuaryImports,
        Self::HypermediaLibraryFileSystem,
        Self::QdpDomainMail,
        Self::PoetHyperCanvas,
        Self::WellFairSanctuary,
        Self::CooperativeProjects,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::SanctuaryImports => "Sanctuary Importers",
            Self::HypermediaLibraryFileSystem => "Hypermedia-Library (File-System)",
            Self::QdpDomainMail => "QDP Domain Mail & Comms",
            Self::PoetHyperCanvas => "Webizen Poet Workbench",
            Self::WellFairSanctuary => "Webizen WellFair Sanctuary",
            Self::CooperativeProjects => "Cooperative Projects & Ledger",
        }
    }
}

/// Differentiated persistence classification at relationship exit (`https://ns.webcivics.net/social-permissive-commons/`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpcPersistenceClass {
    /// `spc:RelationGatedCapability`: Revokes immediately when the relationship or lease ends.
    RelationGatedCapability,
    /// `spc:ThirdPartyAnchoredObligation`: Persists until an external authoritative act (e.g. child guardianship, statutory tax retention).
    ThirdPartyAnchoredObligation,
    /// `spc:CoOwnedRecord`: Persists non-erasably for each co-owning party (each retains their own testimony).
    CoOwnedRecord,
    /// `spc:ArtifactAttachedRule`: Sticky rule (`travelsWithArtifact = true`) that survives relationship exit and transfer (e.g. no-publish prohibition).
    ArtifactAttachedRule,
}

impl SpcPersistenceClass {
    pub const fn iri(self) -> &'static str {
        match self {
            Self::RelationGatedCapability => "https://ns.webcivics.net/social-permissive-commons/RelationGatedCapability",
            Self::ThirdPartyAnchoredObligation => "https://ns.webcivics.net/social-permissive-commons/ThirdPartyAnchoredObligation",
            Self::CoOwnedRecord => "https://ns.webcivics.net/social-permissive-commons/CoOwnedRecord",
            Self::ArtifactAttachedRule => "https://ns.webcivics.net/social-permissive-commons/ArtifactAttachedRule",
        }
    }
}

/// An interchangeable file/artifact registered in the Hypermedia-Library virtual file-system
/// (`qualia://library/<artifact-id>`) with full digital evidence informatics and cross-Qap permission rules.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterchangeableLibraryArtifact {
    pub artifact_id: String,
    pub canonical_library_uri: String,
    pub title: String,
    pub staging_state: StagingLifecycleState,
    pub formal_category: Option<FormalSanctuaryCategory>,
    pub spc_persistence_class: SpcPersistenceClass,
    pub travels_with_artifact_no_publish_prohibition: bool,
    pub evidence_informatics: DigitalEvidenceInformaticsEnvelope,
    pub permitted_qap_consumers: Vec<QapAppConsumer>,
    pub permitted_group_or_project_ids: Vec<String>,
    pub required_professional_sectors: Vec<ProfessionalRoleSector>,
    pub permitted_jurisdictions_iso: Vec<String>,
}

/// Returns a seeded `InterchangeableLibraryArtifact` (`qualia://library/exhibit-autonomic-dossier-2026`)
/// demonstrating enhanced digital evidence informatics and cross-Qap interchange across Imports,
/// Hypermedia-Library, Mail, Poet, WellFair, and Cooperative Projects.
pub fn build_seeded_interchangeable_library_artifact() -> InterchangeableLibraryArtifact {
    let raw_pdf = b"%PDF-1.7\n(Co-Attested Autonomic rPPG, Pharmacokinetic & Human-Rights Dossier - 2026-11-24) Tj\n%%EOF";
    let timestamps = PreservedEvidentiaryTimestamps {
        original_created_at_unix: 1_763_900_000,
        original_modified_at_unix: 1_763_950_000,
        sanctuary_ingested_at_unix: 1_763_955_000,
        archived_superseded_at_unix: 1_763_960_000,
    };
    let informatics = DigitalEvidenceInformaticsEnvelope::build_for_import(
        "EVID-ENV-2026-0001",
        ImportSourceKind::PdfDocument,
        "Autonomic_rPPG_and_Human_Rights_Dossier_2026.pdf",
        "application/pdf",
        raw_pdf,
        "Webizen Poet & WellFair Verifiable PDF-1.7 + QECP Signer",
        timestamps,
        None,
        "did:webizen:person:alex-mercer",
    )
    .expect("valid digital evidence informatics envelope");

    InterchangeableLibraryArtifact {
        artifact_id: "exhibit-autonomic-dossier-2026".to_string(),
        canonical_library_uri: "qualia://library/exhibit-autonomic-dossier-2026".to_string(),
        title: "Co-Attested Autonomic rPPG, Pharmacokinetic & Human-Rights Evidentiary Dossier".to_string(),
        staging_state: StagingLifecycleState::FormallyCategorizedAndPromoted,
        formal_category: Some(FormalSanctuaryCategory::ForensicLegalAndHumanRightsDossier),
        spc_persistence_class: SpcPersistenceClass::ArtifactAttachedRule,
        travels_with_artifact_no_publish_prohibition: true,
        evidence_informatics: informatics,
        permitted_qap_consumers: QapAppConsumer::ALL.to_vec(),
        permitted_group_or_project_ids: vec!["proj-aether-commons-2026".to_string()],
        required_professional_sectors: vec![
            ProfessionalRoleSector::HealthcareAndMedical,
            ProfessionalRoleSector::QualifiedSocialWorkAndCare,
            ProfessionalRoleSector::LawEnforcementAndJustice,
            ProfessionalRoleSector::GovernmentAndParliamentaryCivic,
        ],
        permitted_jurisdictions_iso: vec!["AU".to_string(), "AU-VIC".to_string(), "AU-ACT".to_string()],
    }
}
