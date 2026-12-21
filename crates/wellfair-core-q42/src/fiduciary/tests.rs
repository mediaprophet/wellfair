// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use super::*;

#[test]
fn additive_belonging_continuum_supports_all_five_facets_and_rule2_heritage() {
    let parent_a = build_seeded_belonging_continuum();
    assert_eq!(parent_a.active_facet_count(), 5);
    assert!(parent_a.total_facet_entries() >= 6);
    assert!(parent_a.validate().is_ok());

    let n3 = parent_a.to_n3_triples().expect("exports valid N3");
    assert!(n3.contains("qctx:AncestralBioregionalLineage"));
    assert!(n3.contains("qctx:CustodialKnowledgeStewardship"));
    assert!(n3.contains("qctx:NatalAndLivedBelonging"));
    assert!(n3.contains("qctx:KinshipOfLoveAndNurture"));
    assert!(n3.contains("qctx:DevelopmentalNurtureWeave"));
    assert!(!n3.contains("owl:Thing"));
    assert!(!n3.contains("owl:sameAs"));

    let mut parent_b = build_seeded_belonging_continuum();
    parent_b.natural_person_did = "did:qi:z6MkParentChen".into();
    parent_b.ancestral_bioregional_lineages = vec![AncestralBioregionalLineage {
        lineage_uri: "urn:qctx:lineage:pearl-river-delta".into(),
        bioregion_label: "Pearl River Delta".into(),
        cultural_heritage_label: "Cantonese Herbal & Culinary Care".into(),
        characterized_place_uri: None,
    }];

    let mut child = HumanBelongingContinuum {
        natural_person_did: "did:qi:z6MkChildSamMercerChen".into(),
        display_name: "Sam Mercer-Chen".into(),
        stewarded_by_fiduciary_uri: "did:qi:z6MkWebizenFiduciaryLocalKeep".into(),
        ancestral_bioregional_lineages: Vec::new(),
        custodial_knowledge_stewardships: Vec::new(),
        natal_and_lived_belongings: Vec::new(),
        kinships_of_love_and_nurture: Vec::new(),
        developmental_nurture_weaves: Vec::new(),
        additional_assertions: Vec::new(),
    };

    let added = inherit_undivided_poly_ancestral_heritage(
        &parent_a,
        &parent_b,
        &parent_a.kinships_of_love_and_nurture[0],
        &mut child,
    )
    .expect("Rule 2 undivided heritage inheritance succeeds");
    assert_eq!(added, 4);
    assert_eq!(child.ancestral_bioregional_lineages.len(), 3);
    assert_eq!(child.kinships_of_love_and_nurture.len(), 1);
}

#[test]
fn belonging_continuum_fails_closed_on_prohibited_constructs() {
    let mut vault = build_seeded_belonging_continuum();

    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: PRED_BLOOD_QUANTUM_FRACTION.into(),
            object_value: "0.25".into(),
        }),
        Err(BelongingValidationError::ProhibitedBloodQuantumFraction {
            subject: vault.natural_person_did.clone(),
        })
    );

    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: PRED_EXCLUSIVE_RACIAL_CHECKBOX.into(),
            object_value: "single-box-only".into(),
        }),
        Err(BelongingValidationError::ProhibitedExclusiveRacialCheckbox {
            subject: vault.natural_person_did.clone(),
        })
    );

    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: PRED_OWL_SAME_AS.into(),
            object_value: "urn:platform:login:12345".into(),
        }),
        Err(BelongingValidationError::ProhibitedOwlSameAsOverNaturalPerson {
            subject: vault.natural_person_did.clone(),
            object: "urn:platform:login:12345".into(),
        })
    );

    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: "rdf:type".into(),
            object_value: TYPE_OWL_THING.into(),
        }),
        Err(BelongingValidationError::ProhibitedOwlThingTyping {
            subject: vault.natural_person_did.clone(),
        })
    );

    assert_eq!(
        vault.admit_assertion(BelongingAssertion {
            subject_uri: vault.natural_person_did.clone(),
            predicate_iri: PRED_COMMERCIAL_PLATFORM_OWNER.into(),
            object_value: "urn:corp:adtech-platform".into(),
        }),
        Err(BelongingValidationError::ProhibitedCommercialPlatformOwnership {
            subject: vault.natural_person_did.clone(),
            platform: "urn:corp:adtech-platform".into(),
        })
    );
}

#[test]
fn eis_four_way_firewall_accepts_valid_and_rejects_capture_or_under_evidenced_state() {
    let valid_eis = build_seeded_enumerated_identity_state();
    assert!(valid_eis.validate_four_way_firewall().is_ok());
    assert!(valid_eis.audit_platform_capture().is_none());

    let mut one_key = valid_eis.clone();
    one_key.crypto_identifiers.pop();
    assert_eq!(
        one_key.validate_four_way_firewall(),
        Err(EisFirewallError::InsufficientCryptoIdentifiers {
            found: 1,
            required: 2,
        })
    );

    let mut no_dataset = valid_eis.clone();
    no_dataset.entity_centric_datasets.clear();
    assert_eq!(
        no_dataset.validate_four_way_firewall(),
        Err(EisFirewallError::MissingEntityCentricDataset)
    );

    let mut no_fiduciary = valid_eis.clone();
    no_fiduciary.stewarded_by_fiduciary_uri.clear();
    assert_eq!(
        no_fiduciary.validate_four_way_firewall(),
        Err(EisFirewallError::MissingFiduciarySteward)
    );

    let mut platform_owned = valid_eis.clone();
    platform_owned.commercial_platform_owner = Some("urn:corp:mega-platform".into());
    assert!(matches!(
        platform_owned.validate_four_way_firewall(),
        Err(EisFirewallError::CommercialPlatformOwnershipForbidden { .. })
    ));
    let harm = platform_owned
        .audit_platform_capture()
        .expect("emits ForensicHarmRecord on platform capture");
    assert!(harm.safeguard_halt_triggered);
    assert!(harm
        .harm_classifications
        .iter()
        .any(|c| c == "coercive-identity-capture"));

    let mut owl_same = valid_eis.clone();
    owl_same.asserted_predicates.push("owl:sameAs".into());
    assert_eq!(
        owl_same.validate_four_way_firewall(),
        Err(EisFirewallError::OwlSameAsForbidden)
    );

    let mut owl_thing = valid_eis;
    owl_thing.asserted_rdf_classes.push("owl:Thing".into());
    assert_eq!(
        owl_thing.validate_four_way_firewall(),
        Err(EisFirewallError::OwlThingForbidden)
    );
}

#[test]
fn non_extractive_qualia_and_supportive_tool_guardrails_emit_forensic_harm_records() {
    let contexts = build_seeded_relational_qualia_contexts();
    assert_eq!(contexts.len(), 2);
    for ctx in &contexts {
        assert!(ctx.validate_non_extractive().is_ok());
    }

    let mut extractive = contexts[0].clone();
    extractive.extracts_behavioral_score_from_qualia = true;
    let (err, harm) = extractive
        .validate_non_extractive()
        .expect_err("must reject behavioral scoring from qualia");
    assert!(matches!(
        err,
        GuardrailViolation::BehavioralScoringFromQualiaForbidden { .. }
    ));
    assert!(harm.safeguard_halt_triggered);

    let valid_tool = build_seeded_supportive_instrument();
    assert!(validate_supportive_instrument(&valid_tool).is_ok());

    let mut decree_tool = valid_tool.clone();
    decree_tool.issues_unappealable_human_decree = true;
    let (decree_err, decree_harm) = validate_supportive_instrument(&decree_tool)
        .expect_err("must reject unappealable human decree");
    assert!(matches!(
        decree_err,
        GuardrailViolation::AuthoritarianDecreeForbidden { .. }
    ));
    assert!(decree_harm
        .harm_classifications
        .iter()
        .any(|c| c == "authoritarian-tool-misapplication"));

    let mut arbiter_tool = valid_tool;
    arbiter_tool.attempted_role = Some("autonomous-truth-arbiter".into());
    assert!(matches!(
        validate_supportive_instrument(&arbiter_tool),
        Err((GuardrailViolation::AutonomousTruthArbiterForbidden { .. }, _))
    ));

    let valid_corr = build_seeded_service_correspondence();
    assert!(validate_service_correspondence(&valid_corr).is_ok());

    let mut shadow_corr = valid_corr.clone();
    shadow_corr.hidden_coaching_agent = Some("urn:ai:undeclared-shadow-coach".into());
    let (shadow_err, shadow_harm) = validate_service_correspondence(&shadow_corr)
        .expect_err("must emit ForensicHarmRecord on undeclared shadow coaching");
    assert!(matches!(
        shadow_err,
        GuardrailViolation::HiddenShadowCoachingDetected { .. }
    ));
    assert!(shadow_harm
        .harm_classifications
        .iter()
        .any(|c| c == "undeclared-agent-proxy-elicitation"));

    let mut token_max_corr = valid_corr.clone();
    token_max_corr.actual_extraction_behavior = Some("provocative-or-derogatory-elicitation".into());
    let (tm_err, tm_harm) = validate_service_correspondence(&token_max_corr)
        .expect_err("must emit ForensicHarmRecord on provocation-based token maxing");
    assert!(matches!(
        tm_err,
        GuardrailViolation::ProvocationBasedTokenMaxingDetected { .. }
    ));
    assert!(tm_harm
        .harm_classifications
        .iter()
        .any(|c| c == "provocation-based-token-maxing"));

    let mut undisclosed = valid_corr;
    undisclosed.disclosed_agent_involvement = false;
    assert!(matches!(
        validate_service_correspondence(&undisclosed),
        Err((GuardrailViolation::UndeclaredAgentInvolvement { .. }, _))
    ));
}
