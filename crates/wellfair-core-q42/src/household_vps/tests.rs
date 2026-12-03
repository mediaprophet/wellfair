//! Unit tests for `household_vps` submodules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;

#[test]
fn family_household_and_village_small_business_personal_vps_isolates_father_mother_works_and_child_school_bridges() {
    let vps = build_seeded_family_village_personal_vps();
    assert_eq!(
        vps.topology,
        PersonalVpsTopologyMode::HybridPairedLocalAndCloudVps
    );
    assert_eq!(vps.seats.len(), 4);
    assert_eq!(vps.family_works.len(), 3);
    assert_eq!(vps.school_bridges.len(), 2);

    assert!(matches!(
        vps.authorize_family_craft_work_operation(
            "WORK-FATHER-FORGE",
            "did:webizen:person:alex-mercer",
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::PermittedAdultCraftWork { .. }
    ));
    assert!(matches!(
        vps.authorize_family_craft_work_operation(
            "WORK-MOTHER-APOTHECARY",
            "did:webizen:person:alex-mercer",
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::BlockedFailClosed { .. }
    ));
    assert!(matches!(
        vps.authorize_family_craft_work_operation(
            "WORK-MOTHER-APOTHECARY",
            "did:webizen:person:dr-elena-rostova",
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::PermittedAdultCraftWork { .. }
    ));
    assert!(matches!(
        vps.authorize_family_craft_work_operation(
            "WORK-FAMILY-COMMONS",
            "did:webizen:person:dr-elena-rostova",
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::PermittedAdultCraftWork { .. }
    ));
    assert!(matches!(
        vps.authorize_family_craft_work_operation(
            "WORK-FATHER-FORGE",
            "did:webizen:person:leo-mercer",
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::BlockedFailClosed { .. }
    ));
    assert!(matches!(
        vps.evaluate_child_school_interaction(
            "did:webizen:person:leo-mercer",
            "melbourne-commons-school.edu.au",
            false,
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::PermittedGuardianApprovedSchoolExchange { .. }
    ));
    assert!(matches!(
        vps.evaluate_child_school_interaction(
            "did:webizen:person:leo-mercer",
            "melbourne-commons-school.edu.au",
            true,
            1_763_999_000
        ),
        FamilyVpsAccessOutcome::BlockedFailClosed { .. }
    ));

    // Verify Multi-Device Availability Mesh (Phone Elevator + Sleeping Laptop + Mac Mini Home Server / VPS Persistence)
    let mut mesh = build_seeded_multi_device_persistence_mesh();
    let env1 = mesh.dispatch_respecting_availability(
        "ENV-MAIL-01",
        "did:webizen:person:dr-elena-rostova",
        DispatchedPayloadKind::QdpRelationshipScopedMail,
        "Clinical Autonomic Follow-Up while laptop is offline",
        "sha256_mail_payload_01",
        false,
        1_763_999_000,
    );
    assert_eq!(
        env1.delivery_state,
        SpoolDeliveryState::SpooledAtRecipientPersistenceLayerAwaitingWorkstation
    );
    assert_eq!(
        env1.target_persistence_node_id.as_deref(),
        Some("DEV-MAC-MINI-HOME-SERVER")
    );

    let _env2 = mesh.dispatch_respecting_availability(
        "ENV-SETTLE-02",
        "did:webizen:person:marcus-vance",
        DispatchedPayloadKind::CooperativeProjectClaimOrSettlement,
        "Stage-8 Settlement Co-Sign Request (Requires Phone Elevation)",
        "sha256_settle_payload_02",
        true,
        1_763_999_000,
    );
    let phone_kp = crate::qecp_identities::identity_qecp_keypair("did:webizen:person:alex-mercer");
    let phone_sig = mesh
        .sign_phone_elevation_with_keypair("ENV-SETTLE-02", &phone_kp)
        .unwrap();
    // Tampered phone elevation signature MUST fail closed
    let mut bad_phone_sig = phone_sig.clone();
    bad_phone_sig.replace_range(bad_phone_sig.len() - 2.., "00");
    if bad_phone_sig == phone_sig {
        bad_phone_sig.replace_range(bad_phone_sig.len() - 2.., "ff");
    }
    assert!(mesh
        .elevate_permission_on_phone("ENV-SETTLE-02", &bad_phone_sig)
        .is_err());

    let st_elev = mesh
        .elevate_permission_on_phone("ENV-SETTLE-02", phone_sig)
        .unwrap();
    assert_eq!(
        st_elev,
        SpoolDeliveryState::ElevatedByPhoneCosignerAwaitingWorkstationHydration
    );
    let drained = mesh.wake_workstation_and_drain_spool();
    assert_eq!(drained, 2);

    // Verify ATO Modulus-89 Australian ABN validator & Nominated VPS Installation
    assert_eq!(
        validate_australian_abn_mod89("51 824 753 556").unwrap(),
        "51 824 753 556"
    );
    assert!(validate_australian_abn_mod89("51 824 753 557").is_err());

    let nom = build_seeded_australian_abn_vps_nomination();
    let plan = instigate_nominated_vps_installation(&nom, 1_763_999_000).unwrap();
    assert!(plan.auto_gst_escrow_enabled);
    assert_eq!(plan.qcdn_cost_recovery_pool_target_cents, 54_000);
    assert!(plan.receipt_quin.verify_parity());

    let wsl_bridge = build_wsl2_linux_kernel_bridge_profile(true);
    assert!(wsl_bridge.ebpf_socket_quota_enforcement_active);
    assert!(wsl_bridge.nftables_deontic_split_horizon_active);
    let reanchor_sig = crate::qecp_identities::sign_os_migration_reanchor_with_keypair(
        &phone_kp,
        "did:webizen:person:alex-mercer",
        4,
        3,
        2,
    )
    .unwrap();
    let capsule = seal_windows_to_webizen_primary_os_migration_capsule(
        "did:webizen:person:alex-mercer",
        wsl_bridge.substrate_mode,
        4,
        3,
        2,
        &reanchor_sig,
        1_763_999_000,
    )
    .unwrap();
    assert!(capsule.evidentiary_timestamps_preserved_across_os_wipe);
    assert!(capsule.receipt_quin.verify_parity());

    let seats = build_seeded_machine_onboarding_account_assignments();
    assert_eq!(seats.len(), 4);
    assert_eq!(
        seats[0].confidence_tier,
        OnboardingConfidenceTier::Tier3HighAssuranceMultiFactorPrincipal
    );
    assert_eq!(
        seats[1].confidence_tier,
        OnboardingConfidenceTier::Tier3HighAssuranceMultiFactorPrincipal
    );
    assert_eq!(
        seats[2].confidence_tier,
        OnboardingConfidenceTier::Tier2DesktopAndMobilePaired
    );
    assert_eq!(
        seats[3].confidence_tier,
        OnboardingConfidenceTier::Tier1LocalApparatusBound
    );
    assert!(seats.iter().all(|s| s.receipt_quin.verify_parity()));
}
