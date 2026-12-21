// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use crate::fiduciary_views::hospitality_state::{SensorySafetyMode, WellfairHospitalityState};
use aether::hospitality_lens::{
    PresentationLensKind, HARDING_FLASH_MAX_HZ, SERENE_HOSPITALITY_DEFAULT_ID,
};
use wellfair_core_q42::fiduciary::{
    build_seeded_belonging_continuum, BelongingAssertion, BelongingValidationError,
    PRED_BLOOD_QUANTUM_FRACTION, PRED_EXCLUSIVE_RACIAL_CHECKBOX,
};

#[test]
fn serene_hospitality_default_and_toggle_preserve_harding_and_anti_coercion_invariants() {
    let mut state = WellfairHospitalityState::serene_default();
    assert!(state.serene_hospitality_enabled);
    assert_eq!(state.sensory_safety_mode, SensorySafetyMode::SereneHospitalityDefault);
    assert_eq!(state.sensory_safety_mode.n3_id(), SERENE_HOSPITALITY_DEFAULT_ID);
    assert!(state.tokens.harding_flash_hz_max <= HARDING_FLASH_MAX_HZ);
    assert!(!state.tokens.dark_pattern_popups_allowed);
    assert!(!state.tokens.nagging_modals_allowed);
    assert!(state.validate().is_ok());

    state.toggle_serene_hospitality();
    assert!(!state.serene_hospitality_enabled);
    assert_eq!(state.sensory_safety_mode, SensorySafetyMode::ResearchFullTelemetry);
    assert!(state.validate().is_ok());
    assert_eq!(state.transition_count, 1);

    state.toggle_serene_hospitality();
    assert!(state.serene_hospitality_enabled);
    assert_eq!(state.sensory_safety_mode, SensorySafetyMode::SereneHospitalityDefault);
    assert!(state.validate().is_ok());
    assert_eq!(state.transition_count, 2);
}

#[test]
fn one_click_page_map_spatial_lens_transitions_and_escape_targets() {
    let mut state = WellfairHospitalityState::serene_default();
    assert_eq!(state.active_lens, PresentationLensKind::PageLens);

    state.switch_to_map_lens();
    assert_eq!(state.active_lens, PresentationLensKind::MapLens);
    assert_eq!(
        state.active_lens.ontology_iri(),
        "https://ns.civics.au/qualiadb/core#MapLens"
    );
    assert_eq!(state.transition_count, 1);

    state.switch_to_spatial_lens();
    assert_eq!(state.active_lens, PresentationLensKind::SpatialLens);
    assert_eq!(
        state.active_lens.ontology_iri(),
        "https://ns.civics.au/qualiadb/core#SpatialLens"
    );
    assert!(state.user_controlled_time_scrubbing);
    assert!(state.epistemic_provenance_overlay);
    assert_eq!(
        state.one_click_escape_targets(),
        [PresentationLensKind::PageLens, PresentationLensKind::MapLens]
    );
    assert_eq!(state.transition_count, 2);

    // 1-click escape back to Page Lens
    state.switch_to_page_lens();
    assert_eq!(state.active_lens, PresentationLensKind::PageLens);
    assert_eq!(state.transition_count, 3);
}

#[test]
fn belonging_vault_panel_model_has_all_five_facets_and_blocks_checkbox_or_blood_quantum() {
    let mut vault = build_seeded_belonging_continuum();
    assert_eq!(vault.active_facet_count(), 5);
    assert!(vault.validate().is_ok());

    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: PRED_EXCLUSIVE_RACIAL_CHECKBOX.into(),
            object_value: "box-a".into(),
        }),
        Err(BelongingValidationError::ProhibitedExclusiveRacialCheckbox {
            subject: vault.natural_person_did.clone(),
        })
    );
    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: PRED_BLOOD_QUANTUM_FRACTION.into(),
            object_value: "0.5".into(),
        }),
        Err(BelongingValidationError::ProhibitedBloodQuantumFraction {
            subject: vault.natural_person_did.clone(),
        })
    );
}
