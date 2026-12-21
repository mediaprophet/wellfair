// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! WellFair v1.9 Fiduciary Vault, Additive `qctx:HumanBelongingContinuum`,
//! Four-Way `EIS` (`EnumeratedIdentityState`) Firewall, Non-Extractive `qqualia:*`,
//! and Supportive `qtool:*` Guardrails (`WP-V19-01`).
//!
//! All types use human-rights, fiduciary, guardianship, and anti-dissociative
//! vocabulary exclusively (`CharacterizedForm`, `CharacterizedPlace`, `Chronicle`, `Weave`).
//! Zero `owl:Thing` and zero `owl:sameAs` assertions over natural persons.

pub mod belonging_continuum;
pub mod eis_firewall;
pub mod qualia_and_tool_guardrails;

#[cfg(test)]
mod tests;

pub use belonging_continuum::{
    build_seeded_belonging_continuum, inherit_undivided_poly_ancestral_heritage,
    AncestralBioregionalLineage, BelongingAssertion, BelongingFacetKind, BelongingValidationError,
    CustodialKnowledgeStewardship, DevelopmentalNurtureWeave, HumanBelongingContinuum,
    KinshipOfLoveAndNurture, NatalAndLivedBelonging, PRED_BLOOD_QUANTUM_FRACTION,
    PRED_COMMERCIAL_PLATFORM_OWNER, PRED_EXCLUSIVE_RACIAL_CHECKBOX, PRED_OWL_SAME_AS,
    TYPE_OWL_THING,
};
pub use eis_firewall::{
    build_seeded_enumerated_identity_state, CohortSamenessAttribute, EisFirewallError,
    EnumeratedIdentityState, IdentifierInstrument, InalienableHumanNature,
};
pub use qualia_and_tool_guardrails::{
    build_seeded_purpose_charter, build_seeded_relational_qualia_contexts,
    build_seeded_service_correspondence, build_seeded_supportive_instrument,
    validate_service_correspondence, validate_supportive_instrument, ForensicHarmRecord,
    GuardrailViolation, PurposeLimitationCharter, QualiaScopeKind, RelationalQualiaContext,
    ServiceCorrespondenceRecord, SupportiveInstrumentClaim, SupportiveInteractionPosture,
    PRED_EXTRACTS_BEHAVIORAL_SCORE, PRED_ISSUES_UNAPPEALABLE_DECREE,
};
