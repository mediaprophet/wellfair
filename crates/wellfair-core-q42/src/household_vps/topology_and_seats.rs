//! Personal & Family VPS topology, member seats, and multi-device store-and-forward mesh.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::sanctuary_ingest::{q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use super::child_guardianship_and_school::ChildSchoolFederationBridge;
use super::craft_and_commons_compartments::VillageShopfrontOrCraftWork;

/// Deployment topology for a Personal & Family `webizen-host` VPS.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersonalVpsTopologyMode {
    /// Local household hardware appliance (`:8080` LAN / mesh homestead server).
    LocalHomesteadAppliance,
    /// Online cloud VPS (`:4242` public front-door relay + client-encrypted `.q42j` Shamir backup shards).
    OnlineCloudVpsRelay,
    /// Hybrid paired topology: local Sanctuary Keep hardware (`:8080`) paired with an online
    /// cloud VPS front-door (`:4242`) via Noise_XX + ML-KEM-1024 + QDNF tunnel.
    HybridPairedLocalAndCloudVps,
}

impl PersonalVpsTopologyMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LocalHomesteadAppliance => {
                "Local Homestead Appliance (:8080 LAN/Mesh Sanctuary Keep)"
            }
            Self::OnlineCloudVpsRelay => {
                "Online Cloud VPS Front-Door (:4242 Encrypted .q42j Relay)"
            }
            Self::HybridPairedLocalAndCloudVps => {
                "Hybrid Paired Local Homestead (:8080) + Online Cloud VPS (:4242)"
            }
        }
    }
}

/// Role of a natural person seat on a Family & Village Personal VPS.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HouseholdSeatRole {
    /// Adult parent/steward operating independent craft, trade, or fiduciary works (e.g. Father / Mother).
    AdultStewardAndCraftPrincipal {
        kinship_label: String,
        fiduciary_or_trade_title: String,
    },
    /// Child or adolescent dependent protected by `GuardianshipSemantics` (`UNCRC` + `spc:GuardianshipArrangement`).
    ChildOrAdolescentDependent {
        age_years: u8,
        guardian_dids: Vec<String>,
        enrolled_school_domain: Option<String>,
    },
    /// Supported elder or extended family member with optional co-signatory advocate.
    SupportedElderOrKin {
        kinship_label: String,
        advocate_guardian_did: Option<String>,
    },
}

/// An isolated natural-person seat on the Family & Village Personal VPS.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HouseholdVpsMemberSeat {
    pub seat_id: String,
    pub natural_person_did: String,
    pub display_name: String,
    pub personal_subdomain: String,
    pub role: HouseholdSeatRole,
    pub isolated_slg_arena_mib: u32,
    pub sanctuary_lane_fingerprint_hex: String,
}

/// Outcome of evaluating an operation on a Family Craft Work or Child/School Bridge on the VPS.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FamilyVpsAccessOutcome {
    PermittedAdultCraftWork {
        work_id: String,
        shopfront_subdomain: String,
        receipt_quin: NQuin48,
    },
    PermittedGuardianApprovedSchoolExchange {
        bridge_id: String,
        child_school_subdomain: String,
        receipt_quin: NQuin48,
    },
    BlockedFailClosed {
        reason: String,
        receipt_quin: NQuin48,
    },
}

/// Complete Multi-Tenant Family, Household & Village Small-Business Personal VPS Node (`webizen-host`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FamilyVillagePersonalVps {
    pub vps_node_id: String,
    pub homestead_root_domain: String,
    pub topology: PersonalVpsTopologyMode,
    pub local_sanctuary_bind: String,
    pub online_relay_bind: Option<String>,
    pub seats: Vec<HouseholdVpsMemberSeat>,
    pub family_works: Vec<VillageShopfrontOrCraftWork>,
    pub school_bridges: Vec<ChildSchoolFederationBridge>,
}

/// Builds the canonical seeded Family & Village Small-Business Personal VPS (`mercer-homestead.au`).
pub fn build_seeded_family_village_personal_vps() -> FamilyVillagePersonalVps {
    let alex_did = "did:webizen:person:alex-mercer";
    let elena_did = "did:webizen:person:dr-elena-rostova";
    let leo_did = "did:webizen:person:leo-mercer";
    let maya_did = "did:webizen:person:maya-mercer";

    let seats = vec![
        HouseholdVpsMemberSeat {
            seat_id: "SEAT-FATHER-ALEX".to_string(),
            natural_person_did: alex_did.to_string(),
            display_name: "Alex Mercer (Father · Master Blacksmith & Precision CAD Fabricator)".to_string(),
            personal_subdomain: "alex.mercer-homestead.au".to_string(),
            role: HouseholdSeatRole::AdultStewardAndCraftPrincipal {
                kinship_label: "Father & Co-Steward Guardian".to_string(),
                fiduciary_or_trade_title: "Master Blacksmith, Toolmaker & Systems Engineer".to_string(),
            },
            isolated_slg_arena_mib: 42,
            sanctuary_lane_fingerprint_hex: "pbkdf2_hkdf_lane_alex_99a1e4c2".to_string(),
        },
        HouseholdVpsMemberSeat {
            seat_id: "SEAT-MOTHER-ELENA".to_string(),
            natural_person_did: elena_did.to_string(),
            display_name: "Dr. Elena Rostova-Mercer (Mother · Clinical Psychiatrist & Apothecary)".to_string(),
            personal_subdomain: "elena.mercer-homestead.au".to_string(),
            role: HouseholdSeatRole::AdultStewardAndCraftPrincipal {
                kinship_label: "Mother & Co-Steward Guardian".to_string(),
                fiduciary_or_trade_title: "Specialist Medical Practitioner (AHPRA MED0001849201)".to_string(),
            },
            isolated_slg_arena_mib: 42,
            sanctuary_lane_fingerprint_hex: "pbkdf2_hkdf_lane_elena_88b2f5d3".to_string(),
        },
        HouseholdVpsMemberSeat {
            seat_id: "SEAT-CHILD-LEO".to_string(),
            natural_person_did: leo_did.to_string(),
            display_name: "Leo Mercer (Child · Age 11 · Year 6 Student)".to_string(),
            personal_subdomain: "leo.mercer-homestead.au".to_string(),
            role: HouseholdSeatRole::ChildOrAdolescentDependent {
                age_years: 11,
                guardian_dids: vec![alex_did.to_string(), elena_did.to_string()],
                enrolled_school_domain: Some("melbourne-commons-school.edu.au".to_string()),
            },
            isolated_slg_arena_mib: 42,
            sanctuary_lane_fingerprint_hex: "pbkdf2_hkdf_lane_leo_77c3a6e4".to_string(),
        },
        HouseholdVpsMemberSeat {
            seat_id: "SEAT-CHILD-MAYA".to_string(),
            natural_person_did: maya_did.to_string(),
            display_name: "Maya Mercer (Adolescent · Age 15 · Year 10 STEM & Music Apprentice)".to_string(),
            personal_subdomain: "maya.mercer-homestead.au".to_string(),
            role: HouseholdSeatRole::ChildOrAdolescentDependent {
                age_years: 15,
                guardian_dids: vec![alex_did.to_string(), elena_did.to_string()],
                enrolled_school_domain: Some("melbourne-commons-school.edu.au".to_string()),
            },
            isolated_slg_arena_mib: 42,
            sanctuary_lane_fingerprint_hex: "pbkdf2_hkdf_lane_maya_66d4b7f5".to_string(),
        },
    ];

    let family_works = vec![
        VillageShopfrontOrCraftWork {
            work_id: "WORK-FATHER-FORGE".to_string(),
            title: "Mercer Village Forge & Precision CAD Fabrication Workshop".to_string(),
            craft_archetype: "Village Blacksmith, Custom Joinery & Precision Engineering Shopfront".to_string(),
            shopfront_subdomain: "forge.mercer-homestead.au".to_string(),
            owner_principal_did: alex_did.to_string(),
            co_steward_dids: vec![],
            treasury_account_id: "acct-father-forge-trade".to_string(),
            hosted_qap_ids: vec!["poet".to_string(), "cooperative-projects".to_string()],
            public_qcdn_catalog_enabled: true,
            isolated_from_other_family_works: true,
        },
        VillageShopfrontOrCraftWork {
            work_id: "WORK-MOTHER-APOTHECARY".to_string(),
            title: "Rostova Village Clinical Practice & Autonomic Sanctuary Dispensary".to_string(),
            craft_archetype: "Family Doctor, Autonomic Telehealth & Herbal/Pharmacokinetic Apothecary".to_string(),
            shopfront_subdomain: "apothecary.mercer-homestead.au".to_string(),
            owner_principal_did: elena_did.to_string(),
            co_steward_dids: vec![],
            treasury_account_id: "acct-mother-clinical-practice".to_string(),
            hosted_qap_ids: vec!["wellfair".to_string()],
            public_qcdn_catalog_enabled: true,
            isolated_from_other_family_works: true,
        },
        VillageShopfrontOrCraftWork {
            work_id: "WORK-FAMILY-COMMONS".to_string(),
            title: "Mercer Household Commons, Kitchen Ledger & Solar Microgrid".to_string(),
            craft_archetype: "Shared Family Homestead Calendar, Nutrition & Mutual Stewardship".to_string(),
            shopfront_subdomain: "commons.mercer-homestead.au".to_string(),
            owner_principal_did: alex_did.to_string(),
            co_steward_dids: vec![elena_did.to_string()],
            treasury_account_id: "acct-family-household-commons".to_string(),
            hosted_qap_ids: vec!["wellfair".to_string(), "cooperative-projects".to_string()],
            public_qcdn_catalog_enabled: false,
            isolated_from_other_family_works: true,
        },
    ];

    let school_bridges = vec![
        ChildSchoolFederationBridge {
            bridge_id: "BRIDGE-SCHOOL-LEO-01".to_string(),
            child_did: leo_did.to_string(),
            child_display_name: "Leo Mercer (Age 11 · Year 6)".to_string(),
            child_school_subdomain: "school.leo.mercer-homestead.au".to_string(),
            school_institution_domain: "melbourne-commons-school.edu.au".to_string(),
            school_institution_name: "Melbourne Cooperative & Civic Grammar School".to_string(),
            approving_guardian_dids: vec![alex_did.to_string(), elena_did.to_string()],
            required_guardian_quorum: 1,
            retain_learning_claims_in_family_vps: true,
            block_unconsented_commercial_or_stranger_contact: true,
            active: true,
        },
        ChildSchoolFederationBridge {
            bridge_id: "BRIDGE-SCHOOL-MAYA-02".to_string(),
            child_did: maya_did.to_string(),
            child_display_name: "Maya Mercer (Age 15 · Year 10)".to_string(),
            child_school_subdomain: "school.maya.mercer-homestead.au".to_string(),
            school_institution_domain: "melbourne-commons-school.edu.au".to_string(),
            school_institution_name: "Melbourne Cooperative & Civic Grammar School".to_string(),
            approving_guardian_dids: vec![alex_did.to_string(), elena_did.to_string()],
            required_guardian_quorum: 1,
            retain_learning_claims_in_family_vps: true,
            block_unconsented_commercial_or_stranger_contact: true,
            active: true,
        },
    ];

    FamilyVillagePersonalVps {
        vps_node_id: "VPS-MERCER-HOMESTEAD-AU-01".to_string(),
        homestead_root_domain: "mercer-homestead.au".to_string(),
        topology: PersonalVpsTopologyMode::HybridPairedLocalAndCloudVps,
        local_sanctuary_bind: "192.168.1.42:8080".to_string(),
        online_relay_bind: Some("vps.mercer-homestead.au:4242".to_string()),
        seats,
        family_works,
        school_bridges,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceEndpointRole {
    PhonePocketCosignerAndElevator,
    IntermittentDesktopOrLaptopWorkstation,
    DedicatedHomeServerAppliance,
    OnlineCloudVpsPersistenceRelay,
}

impl DeviceEndpointRole {
    pub const fn label(self) -> &'static str {
        match self {
            Self::PhonePocketCosignerAndElevator => {
                "Phone Install (Hardware Pocket Co-Signer & Permission Elevator)"
            }
            Self::IntermittentDesktopOrLaptopWorkstation => {
                "Desktop / Laptop Workstation (Intermittent Availability)"
            }
            Self::DedicatedHomeServerAppliance => {
                "Dedicated Home Server (e.g. Mac Mini / Local Persistence Appliance :8080)"
            }
            Self::OnlineCloudVpsPersistenceRelay => {
                "Online Cloud VPS (Always-On Encrypted Persistence & Q-CDN Relay :4242)"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceAvailabilityState {
    OnlineReady,
    OnlineLowPowerCosignerOnly,
    OfflineOrSleeping,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserDeviceEndpoint {
    pub device_id: String,
    pub owner_did: String,
    pub display_name: String,
    pub role: DeviceEndpointRole,
    pub availability: DeviceAvailabilityState,
    pub is_designated_persistence_layer: bool,
    pub wireguard_or_qdnf_endpoint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DispatchedPayloadKind {
    QdpRelationshipScopedMail,
    ChatGraphDelegatedTurnOrMessage,
    CrossQapLibraryArtifactShare,
    CooperativeProjectClaimOrSettlement,
    QcdnContentDistributionBundle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpoolDeliveryState {
    QueuedInSenderOutboundRetrySpool,
    SpooledAtRecipientPersistenceLayerAwaitingWorkstation,
    ElevatedByPhoneCosignerAwaitingWorkstationHydration,
    DeliveredAndHydratedOnWorkstation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreAndForwardEnvelope {
    pub envelope_id: String,
    pub sender_did: String,
    pub recipient_did: String,
    pub payload_kind: DispatchedPayloadKind,
    pub summary_subject: String,
    pub encrypted_payload_digest_hex: String,
    pub requires_phone_permission_elevation: bool,
    pub phone_elevation_signature_hex: Option<String>,
    pub target_persistence_node_id: Option<String>,
    pub delivery_state: SpoolDeliveryState,
    pub lamport_clock: u64,
    pub receipt_quin: NQuin48,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiDevicePersistenceMesh {
    pub owner_did: String,
    pub devices: Vec<UserDeviceEndpoint>,
    pub spooled_envelopes: Vec<StoreAndForwardEnvelope>,
    pub next_lamport: u64,
}

impl MultiDevicePersistenceMesh {
    #[allow(clippy::too_many_arguments)]
    pub fn dispatch_respecting_availability(
        &mut self,
        envelope_id: impl Into<String>,
        sender_did: impl Into<String>,
        payload_kind: DispatchedPayloadKind,
        summary_subject: impl Into<String>,
        encrypted_payload_digest_hex: impl Into<String>,
        requires_phone_permission_elevation: bool,
        now_unix: u64,
    ) -> StoreAndForwardEnvelope {
        self.next_lamport += 1;
        let env_id = envelope_id.into();
        let sender = sender_did.into();

        let workstation_online = self.devices.iter().any(|d| {
            d.role == DeviceEndpointRole::IntermittentDesktopOrLaptopWorkstation
                && d.availability == DeviceAvailabilityState::OnlineReady
        });

        let active_persistence_node = self
            .devices
            .iter()
            .find(|d| {
                d.is_designated_persistence_layer
                    && d.availability != DeviceAvailabilityState::OfflineOrSleeping
            })
            .map(|d| d.device_id.clone());

        let delivery_state = if workstation_online && !requires_phone_permission_elevation {
            SpoolDeliveryState::DeliveredAndHydratedOnWorkstation
        } else if active_persistence_node.is_some() {
            SpoolDeliveryState::SpooledAtRecipientPersistenceLayerAwaitingWorkstation
        } else {
            SpoolDeliveryState::QueuedInSenderOutboundRetrySpool
        };

        let quin = NQuin48::new(
            q_hash_u64(&env_id),
            q_hash_u64("vps:storeAndForwardDispatch"),
            q_hash_u64(&self.owner_did),
            q_hash_u64(&sender),
            now_unix,
        );

        let env = StoreAndForwardEnvelope {
            envelope_id: env_id,
            sender_did: sender,
            recipient_did: self.owner_did.clone(),
            payload_kind,
            summary_subject: summary_subject.into(),
            encrypted_payload_digest_hex: encrypted_payload_digest_hex.into(),
            requires_phone_permission_elevation,
            phone_elevation_signature_hex: None,
            target_persistence_node_id: active_persistence_node,
            delivery_state,
            lamport_clock: self.next_lamport,
            receipt_quin: quin,
        };
        self.spooled_envelopes.push(env.clone());
        env
    }

    pub fn sign_phone_elevation_with_keypair(
        &self,
        envelope_id: &str,
        phone_keypair: &crate::qecp_identities::QecpKeypair,
    ) -> Result<String, String> {
        let env = self
            .spooled_envelopes
            .iter()
            .find(|e| e.envelope_id == envelope_id)
            .ok_or_else(|| format!("Envelope '{envelope_id}' not found in persistence spool"))?;
        crate::qecp_identities::sign_phone_elevation_with_keypair(
            phone_keypair,
            &self.owner_did,
            envelope_id,
            &env.encrypted_payload_digest_hex,
        )
    }

    pub fn elevate_permission_on_phone(
        &mut self,
        envelope_id: &str,
        phone_cosign_hex: impl Into<String>,
    ) -> Result<SpoolDeliveryState, String> {
        let phone_online = self.devices.iter().any(|d| {
            d.role == DeviceEndpointRole::PhonePocketCosignerAndElevator
                && d.availability != DeviceAvailabilityState::OfflineOrSleeping
        });
        if !phone_online {
            return Err("Phone Pocket Co-Signer is currently offline".to_string());
        }
        let cosign_str = phone_cosign_hex.into();
        let owner_did = self.owner_did.clone();
        let env = self
            .spooled_envelopes
            .iter_mut()
            .find(|e| e.envelope_id == envelope_id)
            .ok_or_else(|| format!("Envelope '{envelope_id}' not found in persistence spool"))?;
        let transcript = crate::qecp_identities::phone_elevation_transcript(
            envelope_id,
            &env.encrypted_payload_digest_hex,
        );
        crate::qecp_identities::verify_qecp_hex(
            &cosign_str,
            crate::qecp_identities::DOMAIN_PHONE_ELEVATION,
            Some(&owner_did),
            &transcript,
        )?;
        env.phone_elevation_signature_hex = Some(cosign_str);
        if env.delivery_state != SpoolDeliveryState::DeliveredAndHydratedOnWorkstation {
            env.delivery_state =
                SpoolDeliveryState::ElevatedByPhoneCosignerAwaitingWorkstationHydration;
        }
        Ok(env.delivery_state)
    }

    pub fn wake_workstation_and_drain_spool(&mut self) -> usize {
        for d in &mut self.devices {
            if d.role == DeviceEndpointRole::IntermittentDesktopOrLaptopWorkstation {
                d.availability = DeviceAvailabilityState::OnlineReady;
            }
        }
        let owner_did = self.owner_did.clone();
        let mut hydrated_count = 0usize;
        for env in &mut self.spooled_envelopes {
            if env.delivery_state != SpoolDeliveryState::DeliveredAndHydratedOnWorkstation {
                let phone_ok = if env.requires_phone_permission_elevation {
                    env.phone_elevation_signature_hex
                        .as_deref()
                        .map(|sig| {
                            let msg = crate::qecp_identities::phone_elevation_transcript(
                                &env.envelope_id,
                                &env.encrypted_payload_digest_hex,
                            );
                            crate::qecp_identities::verify_qecp_hex(
                                sig,
                                crate::qecp_identities::DOMAIN_PHONE_ELEVATION,
                                Some(&owner_did),
                                &msg,
                            )
                            .is_ok()
                        })
                        .unwrap_or(false)
                } else {
                    true
                };
                if phone_ok {
                    env.delivery_state = SpoolDeliveryState::DeliveredAndHydratedOnWorkstation;
                    hydrated_count += 1;
                }
            }
        }
        hydrated_count
    }
}

pub fn build_seeded_multi_device_persistence_mesh() -> MultiDevicePersistenceMesh {
    let owner_did = "did:webizen:person:alex-mercer";
    MultiDevicePersistenceMesh {
        owner_did: owner_did.to_string(),
        devices: vec![
            UserDeviceEndpoint {
                device_id: "DEV-PHONE-POCKET-COSIGNER".to_string(),
                owner_did: owner_did.to_string(),
                display_name: "Alex's Pixel 9 Pro (AVF Pocket Co-Signer & Permission Elevator)".to_string(),
                role: DeviceEndpointRole::PhonePocketCosignerAndElevator,
                availability: DeviceAvailabilityState::OnlineLowPowerCosignerOnly,
                is_designated_persistence_layer: false,
                wireguard_or_qdnf_endpoint: "10.42.0.2:51820".to_string(),
            },
            UserDeviceEndpoint {
                device_id: "DEV-LAPTOP-WORKSTATION".to_string(),
                owner_did: owner_did.to_string(),
                display_name: "Alex's Laptop Workstation (Poet / WellFair / Coop — Currently Asleep/Offline)".to_string(),
                role: DeviceEndpointRole::IntermittentDesktopOrLaptopWorkstation,
                availability: DeviceAvailabilityState::OfflineOrSleeping,
                is_designated_persistence_layer: false,
                wireguard_or_qdnf_endpoint: "10.42.0.3:51820".to_string(),
            },
            UserDeviceEndpoint {
                device_id: "DEV-MAC-MINI-HOME-SERVER".to_string(),
                owner_did: owner_did.to_string(),
                display_name: "Mercer Homestead Mac Mini M4 Home Server (Local Always-On Persistence :8080)".to_string(),
                role: DeviceEndpointRole::DedicatedHomeServerAppliance,
                availability: DeviceAvailabilityState::OnlineReady,
                is_designated_persistence_layer: true,
                wireguard_or_qdnf_endpoint: "192.168.1.42:8080".to_string(),
            },
            UserDeviceEndpoint {
                device_id: "DEV-BINARYLANE-CLOUD-VPS".to_string(),
                owner_did: owner_did.to_string(),
                display_name: "BinaryLane Melbourne Cloud VPS (Encrypted Store-and-Forward & Q-CDN Relay :4242)".to_string(),
                role: DeviceEndpointRole::OnlineCloudVpsPersistenceRelay,
                availability: DeviceAvailabilityState::OnlineReady,
                is_designated_persistence_layer: true,
                wireguard_or_qdnf_endpoint: "203.0.113.42:4242".to_string(),
            },
        ],
        spooled_envelopes: Vec::new(),
        next_lamport: 100,
    }
}
