use super::*;
use crate::store::HealthStore;

#[test]
fn test_fiduciary_vault_defaults_and_one_click_lens_switching() {
    let mut vault = InformaticsFiduciaryVault::new(
        "did:qi:z6MkFiduciaryVault001",
        "did:qi:z6MkStewardPerson001",
    )
    .expect("valid fiduciary vault");

    assert_eq!(
        vault.sensory_safety_mode,
        SensorySafetyMode::SereneHospitalityDefault
    );
    assert_eq!(
        vault.sensory_safety_mode.as_str(),
        "serene-hospitality-default"
    );
    assert_eq!(vault.active_lens, ViewLens::PageLens);
    assert_eq!(
        vault.assistive_micro_lens,
        AssistiveMicroLens::MacroConversational
    );
    assert_eq!(vault.assistive_micro_lens.scale_range_m(), (1.0, 1_000.0));
    assert!(vault.user_controlled_time_scrubbing);
    assert!(vault.epistemic_provenance_overlay_toggle);

    // One-click switching: PageLens -> MapLens -> SpatialLens -> PageLens
    vault.switch_to_map_lens();
    assert_eq!(vault.active_lens, ViewLens::MapLens);
    vault.switch_to_spatial_lens();
    assert_eq!(vault.active_lens, ViewLens::SpatialLens);
    vault.set_assistive_micro_lens(AssistiveMicroLens::MesoscopicCloseInspection);
    assert_eq!(vault.assistive_micro_lens.scale_range_m(), (1e-3, 1.0));
    vault.set_assistive_micro_lens(AssistiveMicroLens::MicroscopicHistological);
    assert_eq!(vault.assistive_micro_lens.scale_range_m(), (1e-9, 1e-6));
    vault.switch_to_page_lens();
    assert_eq!(vault.active_lens, ViewLens::PageLens);

    let ttl = vault.to_turtle().expect("vault turtle serialization");
    assert!(ttl.contains("https://ns.civics.au/webizen/fiduciary#"));
    assert!(ttl.contains("serene-hospitality-default"));
    assert!(ttl.contains("PageLens_and_MapLens"));

    let report = verify_fiduciary_conformance(&ttl);
    assert!(
        report.is_valid(),
        "expected valid vault turtle, got violations: {}",
        report.to_json()
    );

    // Round-trip into Oxigraph HealthStore
    let mut store = HealthStore::new().expect("oxigraph init");
    store.load_turtle(&ttl).expect("load vault turtle");
    let query_res = store
        .query(
            "SELECT ?mode WHERE { \
               ?lens a <https://ns.civics.au/qualiadb/core#SpatialLens> ; \
                     <https://ns.civics.au/qualiadb/core#sensorySafetyMode> ?mode . \
             }",
        )
        .expect("sparql select");
    assert!(query_res.contains("serene-hospitality-default"));

    // Negative SHACL check: SpatialLens without fiduciary or valid sensorySafetyMode fails closed
    let bad_lens_ttl = r#"
        <urn:webizen:lens:bad> a qdb:SpatialLens ;
            qdb:sensorySafetyMode "flashy-takeover" .
    "#;
    let bad_report = verify_fiduciary_conformance(bad_lens_ttl);
    assert!(!bad_report.is_valid());
    assert!(bad_report
        .violations
        .iter()
        .any(|v| v.shape_id == "qdb:spatial-lens-hospitality"));
}

#[test]
fn test_human_belonging_continuum_additive_poly_ancestral() {
    let mut belonging = HumanBelongingContinuum::new(
        "did:qi:z6MkNaturalPersonChild01",
        Some("did:qi:z6MkFiduciaryVault001".to_string()),
    )
    .expect("valid continuum");

    belonging
        .add_ancestral_bioregional_lineage("Northern European coastal-temperate bioregion")
        .unwrap();
    belonging
        .add_ancestral_bioregional_lineage("Southeast Asian maritime-archipelagic bioregion")
        .unwrap();
    belonging
        .add_custodial_knowledge_stewardship("Intergenerational coastal watershed care praxis")
        .unwrap();
    belonging
        .add_natal_and_lived_belonging("Born and raised in Cotter River watershed, Australia")
        .unwrap();
    belonging
        .add_kinship_of_love_and_nurture("Devoted family household uniting two ancestral origins")
        .unwrap();
    belonging
        .add_developmental_nurture_weave("Bilingual family storytelling and ecological learning")
        .unwrap();

    assert_eq!(belonging.ancestral_bioregional_lineages.len(), 2);
    assert!(belonging.validate().is_ok());

    let ttl = belonging.to_turtle().expect("belonging turtle");
    let report = verify_fiduciary_conformance(&ttl);
    assert!(
        report.is_valid(),
        "expected valid belonging turtle, got: {}",
        report.to_json()
    );

    let mut store = HealthStore::new().unwrap();
    store.load_turtle(&ttl).unwrap();
    let res = store
        .query(
            "SELECT ?l WHERE { \
               <did:qi:z6MkNaturalPersonChild01> \
                 <https://ns.civics.au/qualiadb/infosphere-layers#ancestralBioregionalLineage> ?l . \
             }",
        )
        .unwrap();
    assert!(res.contains("Northern European"));
    assert!(res.contains("Southeast Asian"));
}

#[test]
fn test_human_belonging_continuum_rejects_blood_quantum_racial_box_and_owl() {
    let mut belonging =
        HumanBelongingContinuum::new("did:qi:z6MkPerson02", None).expect("init");

    assert!(matches!(
        belonging.add_ancestral_bioregional_lineage("1/4 ancestry fraction"),
        Err(FiduciaryError::BloodQuantumProhibited(_))
    ));
    assert!(matches!(
        belonging.add_ancestral_bioregional_lineage("blood-quantum certified"),
        Err(FiduciaryError::BloodQuantumProhibited(_))
    ));
    assert!(matches!(
        belonging.add_natal_and_lived_belonging("mutually-exclusive-racial-checkbox: Group B"),
        Err(FiduciaryError::ExclusiveRacialCheckboxProhibited(_))
    ));
    assert!(matches!(
        belonging.add_developmental_nurture_weave("typed as owl:Thing"),
        Err(FiduciaryError::ProhibitedOwlAssertionOnPerson(_))
    ));
    assert!(matches!(
        belonging.add_kinship_of_love_and_nurture("linked via owl:sameAs to login"),
        Err(FiduciaryError::ProhibitedOwlAssertionOnPerson(_))
    ));

    // Also verify Oxigraph SPARQL SHACL catches raw hostile Turtle assertions
    let bad_ttl = r#"
        <did:qi:z6MkHostile> a qdb:NaturalPerson , <http://www.w3.org/2002/07/owl#Thing> ;
            qctx:bloodQuantumFraction "1/8" ;
            qctx:exclusiveRacialCheckbox "single-box" ;
            <http://www.w3.org/2002/07/owl#sameAs> <urn:platform:account:99> .
    "#;
    let report = verify_fiduciary_conformance(bad_ttl);
    assert!(!report.is_valid());
    let ids: Vec<&str> = report.violations.iter().map(|v| v.shape_id).collect();
    assert!(ids.contains(&"qctx:human-belonging-no-blood-quantum"));
    assert!(ids.contains(&"qctx:human-belonging-no-racial-checkbox"));
    assert!(ids.contains(&"qdb:natural-person-no-owl-thing-or-sameas"));
}

fn valid_guardrail() -> SupportiveInstrumentGuardrail {
    SupportiveInstrumentGuardrail {
        instrument_id: "urn:wellfair:instrument:triage-assistant-01".to_string(),
        associated_actor_id: "did:qi:z6MkClinicianOrAdvocate01".to_string(),
        interaction_posture: InteractionPosture::SupportiveProposal,
        preserves_human_discretion: true,
        issues_unappealable_human_decree: false,
        extracts_behavioral_score_from_qualia: false,
        disclosed_agent_involvement: true,
        employs_adversarial_provocation_elicitation: false,
        purpose_charter: PurposeLimitationCharter {
            charter_id: "urn:wellfair:charter:housing-intake-only".to_string(),
            mandated_purpose_scope: "qtool:Purpose_HousingIntakeOnly".to_string(),
            prohibits_secondary_intelligence_harvesting: true,
            prohibits_unauthorized_model_training: true,
            respects_author_copyright_and_moral_rights: true,
        },
    }
}

#[test]
fn test_supportive_instrument_guardrail_and_charter_enforcement() {
    let good = valid_guardrail();
    let ttl = good.to_turtle().expect("valid guardrail turtle");
    let report = verify_fiduciary_conformance(&ttl);
    assert!(
        report.is_valid(),
        "valid guardrail failed SHACL: {}",
        report.to_json()
    );

    let mut no_discretion = valid_guardrail();
    no_discretion.preserves_human_discretion = false;
    assert_eq!(
        no_discretion.validate(),
        Err(FiduciaryError::HumanDiscretionRequired)
    );

    let mut decree = valid_guardrail();
    decree.issues_unappealable_human_decree = true;
    assert_eq!(
        decree.validate(),
        Err(FiduciaryError::UnappealableDecreeProhibited)
    );

    let mut behavioral_score = valid_guardrail();
    behavioral_score.extracts_behavioral_score_from_qualia = true;
    assert_eq!(
        behavioral_score.validate(),
        Err(FiduciaryError::BehavioralQualiaScoringProhibited)
    );

    let mut undisclosed = valid_guardrail();
    undisclosed.disclosed_agent_involvement = false;
    assert_eq!(
        undisclosed.validate(),
        Err(FiduciaryError::UndisclosedAgentInvolvement)
    );

    let mut provocation = valid_guardrail();
    provocation.employs_adversarial_provocation_elicitation = true;
    assert_eq!(
        provocation.validate(),
        Err(FiduciaryError::AdversarialProvocationProhibited)
    );

    let mut bad_charter = valid_guardrail();
    bad_charter.purpose_charter.prohibits_unauthorized_model_training = false;
    assert!(matches!(
        bad_charter.validate(),
        Err(FiduciaryError::PurposeLimitationViolated(_))
    ));

    // Also verify Oxigraph SPARQL SHACL catches raw violating Turtle
    let bad_tool_ttl = r#"
        <urn:bad:tool> a qtool:SupportiveInstrument , qtool:PurposeBoundedServiceActivity ;
            qtool:interactionPosture "authoritarian-decree" ;
            qtool:issuesUnappealableHumanDecree true ;
            qqualia:extractsBehavioralScoreFromQualia 92 ;
            qtool:disclosedAgentInvolvement false ;
            qtool:employsAdversarialProvocationElicitation true .
    "#;
    let bad_report = verify_fiduciary_conformance(bad_tool_ttl);
    assert!(!bad_report.is_valid());
    let ids: Vec<&str> = bad_report.violations.iter().map(|v| v.shape_id).collect();
    assert!(ids.contains(&"qtool:supportive-instrument-suitability"));
    assert!(ids.contains(&"qtool:service-correspondence-integrity"));
}

#[test]
fn test_nine_stage_qprod_workflow_and_oxigraph_roundtrip() {
    assert_eq!(ProductionStage::ALL.len(), 9);
    let expected = [
        (1, "STAGE-1:DISCOVER", "https://ns.civics.au/qualiadb/production#Stage1_Discover"),
        (2, "STAGE-2:SPECIFY", "https://ns.civics.au/qualiadb/production#Stage2_Specify"),
        (3, "STAGE-3:PLAN", "https://ns.civics.au/qualiadb/production#Stage3_Plan"),
        (4, "STAGE-4:CRAFT", "https://ns.civics.au/qualiadb/production#Stage4_Craft"),
        (5, "STAGE-5:SUBSTANTIATE", "https://ns.civics.au/qualiadb/production#Stage5_Substantiate"),
        (6, "STAGE-6:ACTUATE", "https://ns.civics.au/qualiadb/production#Stage6_Actuate"),
        (7, "STAGE-7:ACCEPT", "https://ns.civics.au/qualiadb/production#Stage7_Accept"),
        (8, "STAGE-8:DERIVE", "https://ns.civics.au/qualiadb/production#Stage8_Derive"),
        (9, "STAGE-9:SEAL-STREAM", "https://ns.civics.au/qualiadb/production#Stage9_SealAndStream"),
    ];

    for (stage, (num, acronym, iri)) in ProductionStage::ALL.iter().zip(expected.iter()) {
        assert_eq!(stage.stage_number(), *num);
        assert_eq!(stage.stage_acronym(), *acronym);
        assert_eq!(stage.rdf_iri(), *iri);
        assert!(!stage.human_name().is_empty());
    }

    let mut vault = InformaticsFiduciaryVault::new(
        "did:qi:z6MkFiduciaryVault009",
        "did:qi:z6MkStewardPerson009",
    )
    .unwrap();
    vault.set_production_stage(ProductionStage::Stage9SealAndStream);
    let ttl = vault.to_turtle().unwrap();

    let mut store = HealthStore::new().unwrap();
    store.load_turtle(&ttl).unwrap();
    let res = store
        .query(
            "SELECT ?stage ?acr WHERE { \
               <did:qi:z6MkFiduciaryVault009> \
                 <https://ns.civics.au/qualiadb/production#activeProductionStage> ?stage ; \
                 <https://ns.civics.au/qualiadb/production#stageAcronym> ?acr . \
             }",
        )
        .unwrap();
    assert!(res.contains("https://ns.civics.au/qualiadb/production#Stage9_SealAndStream"));
    assert!(res.contains("STAGE-9:SEAL-STREAM"));
}
