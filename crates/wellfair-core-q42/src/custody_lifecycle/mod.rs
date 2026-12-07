//! Physical Anchor 6-Stage Custody Lifecycle, ACL s 100(4) Private Receipts,
//! Constant-Time Stalker Block-List Policy Gate, and Offline NFC Child Safeguarding Capsules (`WP-ANCHOR-09`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

pub mod acl_receipts;
pub mod nfc_child_capsule;
pub mod six_stage_fsm;
pub mod stalker_blocklist;

pub use acl_receipts::*;
pub use nfc_child_capsule::*;
pub use six_stage_fsm::*;
pub use stalker_blocklist::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sanctuary_bioseal::BlockListAccessPosture;
    use qap_format_core::compute_entry_digest32;

    const MFG_DID: &str = "did:qi:z6MkMfgWorkshopAt999999999999999999999999";
    const WHOLESALER_DID: &str = "did:qi:z6MkFreightHubDepot8888888888888888888888";
    const RETAILER_DID: &str = "did:qi:z6MkStoreFrontVic777777777777777777777777";
    const POS_DID: &str = "did:qi:z6MkPosCheckCounter6666666666666666666666";
    const BUYER_1_DID: &str = "did:qi:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";
    const BUYER_2_DID: &str = "did:qi:z6MkpTHR8VNsBxYAAWHut2Geadd9jSwuBV8xRoAnwWsdvktH";
    const GUARDIAN_A_DID: &str = "did:qi:z6MkvL3T8p9G4N7vY6Q5rW2xK1mJ8sP4tD9eF2hC3nB7aV9z";
    const GUARDIAN_B_DID: &str = "did:qi:z6MkGuardianParent555555555555555555555555";
    const RESPONDER_DID: &str = "did:qi:z6MkParamedicTee44444444444444444444444444";
    const STALKER_BOB_DID: &str = "did:qi:z6MkAdversaryBob3333333333333333333333333";
    const TRUSTED_CAROL_DID: &str = "did:qi:z6MkTrustedFriend2222222222222222222222222";
    const STRANGER_EVE_DID: &str = "did:qi:z6MkRandomStrangerEve11111111111111111111";
    const ACCC_RECALL_DID: &str = "did:qi:z6MkAcccSafetyAgency1111111111111111111111";

    fn sample_anchor128(tag: u8) -> PhysicalAnchorSpec {
        let mut digest_128 = [tag; 16];
        digest_128[0] = 0x42;
        digest_128[1] = 0xA0 | (tag & 0x0F);
        PhysicalAnchorSpec::Anchor128 {
            carrier_id: 4,
            digest_128,
            bom_slot: 17,
            governance_flags: 0x03,
        }
    }

    fn sample_anchor92(tag: u8) -> PhysicalAnchorSpec {
        PhysicalAnchorSpec::Anchor92 {
            mode: 2,
            shard_id: 0x042A,
            digest_80: [tag; 10],
        }
    }

    #[test]
    fn six_stage_custody_lifecycle_qr_seed_airlock_return_and_resale() {
        let pqc = TestAnchorPqcProvider::default();
        let mut registry = CustodyLifecycleRegistry::new();

        let anchor_a = sample_anchor128(0x11);
        let anchor_b = sample_anchor92(0x22);
        assert_eq!(anchor_a.shard_id(), anchor_b.shard_id());
        assert_eq!(anchor_a.to_canonical_bytes().unwrap().len(), 23);
        assert_eq!(anchor_b.to_canonical_bytes().unwrap().len(), 14);

        let salt_a = [0xA1u8; 32];
        let salt_b = [0xB2u8; 32];
        let seed_a = [0x17u8; 32];
        let seed_b = [0x28u8; 32];

        // Stage 1: Mint 2 cartons (Carton 1 clean, Carton 2 for O(1) stolen carton check).
        let (r_batch, mut bundles) = registry
            .stage1_mint_batch(
                MFG_DID,
                vec![
                    (
                        "CARTON-001".to_string(),
                        vec![
                            MintItemInput {
                                item_id: "ITEM-001".to_string(),
                                anchor: anchor_a,
                                item_salt: salt_a,
                                sk_0_seed: seed_a,
                            },
                            MintItemInput {
                                item_id: "ITEM-002".to_string(),
                                anchor: anchor_b,
                                item_salt: salt_b,
                                sk_0_seed: seed_b,
                            },
                        ],
                    ),
                    (
                        "CARTON-STOLEN".to_string(),
                        vec![MintItemInput {
                            item_id: "ITEM-STOLEN-999".to_string(),
                            anchor: sample_anchor128(0x99),
                            item_salt: [0x9Au8; 32],
                            sk_0_seed: [0x9Bu8; 32],
                        }],
                    ),
                ],
                1_765_000_000,
                &pqc,
            )
            .expect("Stage 1 mint succeeds");

        assert_eq!(bundles.len(), 2);
        let qr_payload_a = bundles[0].sealed_qr_seeds[0].export_qr_v3_payload().unwrap();
        assert_eq!(qr_payload_a.len(), 32);
        assert!(qr_payload_a.len() <= QR_V3_29X29_ECC_Q_BYTES);
        assert_eq!(
            registry.get_record("ITEM-001").unwrap().stage,
            CustodyStage::Dormant
        );

        let r_carton_1 = bundles[0].carton_sub_root;
        let r_carton_stolen = bundles[1].carton_sub_root;

        // Stage 2: Wholesale UNTP Traceability Event delegation.
        let untp_wholesale = registry
            .stage2_delegate_wholesale_batch(
                r_batch,
                vec![r_carton_1, r_carton_stolen],
                MFG_DID,
                WHOLESALER_DID,
                "https://untp.example/events/evt-001",
                "EVT-WHOLESALE-001",
                1_765_001_000,
                &pqc,
            )
            .expect("Stage 2 wholesale delegation succeeds");
        assert_eq!(untp_wholesale.delegate_did, WHOLESALER_DID);
        assert_eq!(
            registry.get_record("ITEM-001").unwrap().stage,
            CustodyStage::InTransit
        );

        // O(1) stolen carton root revocation blocks Carton 2 cleanly while Carton 1 proceeds!
        registry.revoke_stolen_carton_root(r_carton_stolen);
        assert!(registry.is_carton_revoked(&r_carton_stolen));
        assert!(!registry.is_carton_revoked(&r_carton_1));

        let stolen_res = registry.stage3_delegate_retail_carton(
            r_carton_stolen,
            WHOLESALER_DID,
            RETAILER_DID,
            "https://untp.example/events/evt-stolen",
            "EVT-RETAIL-STOLEN",
            1_765_002_000,
            &pqc,
        );
        assert!(matches!(
            stolen_res,
            Err(CustodyLifecycleError::CartonRevoked(_))
        ));

        // Stage 3: Wholesale delegates clean Carton 1 to retailer.
        registry
            .stage3_delegate_retail_carton(
                r_carton_1,
                WHOLESALER_DID,
                RETAILER_DID,
                "https://untp.example/events/evt-002",
                "EVT-RETAIL-001",
                1_765_002_100,
                &pqc,
            )
            .expect("Stage 3 retail carton delegation succeeds");
        assert_eq!(
            registry.get_record("ITEM-001").unwrap().stage,
            CustodyStage::RetailStock
        );

        // Stage 4a: POS issues PurchaseReceiptCredential over blinded c_i ONLY (Checkout Privacy Airlock).
        let c_1 = registry.get_record("ITEM-001").unwrap().sale_commitment_c_i;
        let anchor_a_bytes = anchor_a.to_canonical_bytes().unwrap();
        let unlinked_guess = pqc
            .commit_anchor(&anchor_a_bytes, &[0x01u8; 32])
            .unwrap();
        assert_ne!(c_1, unlinked_guess);

        let pos_req = PosCheckoutRequest {
            receipt_id: "POS-RCPT-2026-001".to_string(),
            sale_commitment_c_i: c_1,
            carton_sub_root: r_carton_1,
            carton_id: "CARTON-001".to_string(),
            pos_did: POS_DID.to_string(),
            untp_passport_uri: "https://untp.example/dpp/atlas-jacket-001".to_string(),
            purchased_at_unix: 1_765_003_000,
        };
        let pos_cred = registry
            .stage4_issue_pos_purchase_credential(&pos_req, &pqc)
            .expect("POS credential issued over blinded c_i");

        // POS cannot issue credential for stolen carton O(1).
        let mut stolen_pos = pos_req.clone();
        stolen_pos.carton_sub_root = r_carton_stolen;
        assert!(matches!(
            registry.stage4_issue_pos_purchase_credential(&stolen_pos, &pqc),
            Err(CustodyLifecycleError::CartonRevoked(_))
        ));

        // Stage 4b: Buyer proves Merkle inclusion, rotates pk_0 -> pk_1, and volatile-zeroizes sk_0_seed.
        let inclusion = registry
            .build_batch_inclusion_proof(
                &bundles[0].item_leaves,
                0,
                &[r_carton_1, r_carton_stolen],
                0,
            )
            .expect("builds Merkle inclusion proof");

        // Wrong physical anchor fails closed AND still volatile-zeroizes the supplied seed buffer!
        let mut bad_seed_buf = seed_a;
        let mut bad_salt_buf = salt_a;
        let err_wrong_anchor = registry.stage4_claim_to_active_vault(
            "ITEM-001",
            BUYER_1_DID,
            &sample_anchor128(0x77),
            &mut bad_salt_buf,
            &mut bad_seed_buf,
            &pos_cred,
            &inclusion,
            1_765_003_100,
            &pqc,
        );
        assert_eq!(err_wrong_anchor, Err(CustodyLifecycleError::CommitmentMismatch));
        assert_eq!(bad_seed_buf, [0u8; 32]);
        assert_eq!(bad_salt_buf, [0u8; 32]);

        // Legitimate buyer claim succeeds & volatile-zeroizes sk_0_seed inside SealedRetailQrSeed!
        let mut claim_salt = salt_a;
        registry
            .stage4_claim_to_active_vault(
                "ITEM-001",
                BUYER_1_DID,
                &anchor_a,
                &mut claim_salt,
                bundles[0].sealed_qr_seeds[0].expose_mut_for_claim(),
                &pos_cred,
                &inclusion,
                1_765_003_200,
                &pqc,
            )
            .expect("Stage 4 buyer claim succeeds");
        assert!(bundles[0].sealed_qr_seeds[0].is_zeroized());
        assert_eq!(claim_salt, [0u8; 32]);

        let rec_active = registry.get_record("ITEM-001").unwrap();
        assert_eq!(rec_active.stage, CustodyStage::Active);
        assert_eq!(rec_active.custodian_did.as_deref(), Some(BUYER_1_DID));
        assert!(rec_active.nquin_history.iter().all(|q| q.verify_parity()));

        // Stage 5: Buy-Claim-Return shelf hijack protection!
        // Attempting return with forged signature or reusing old sk_0_seed MUST fail closed.
        let buyer1_pk = pqc.derive_did_public_key(BUYER_1_DID).unwrap();
        let new_salt = [0xC3u8; 32];
        let new_seed = [0x39u8; 32];
        let new_c_i = pqc.commit_anchor(&anchor_a_bytes, &new_salt).unwrap();
        let new_pk_0 = pqc.derive_genesis_public_key(&new_seed).unwrap();

        let mut bad_relinquish = CustodyRelinquish {
            relinquish_id: "REL-001".to_string(),
            item_id: "ITEM-001".to_string(),
            buyer_did: BUYER_1_DID.to_string(),
            buyer_pk_1: buyer1_pk.clone(),
            retailer_did: RETAILER_DID.to_string(),
            old_commitment_c_i: c_1,
            replacement_commitment_c_i: new_c_i,
            replacement_genesis_pk_0: new_pk_0.clone(),
            relinquished_at_unix: 1_765_004_000,
            buyer_signature: vec![0xFF; 32],
            retailer_countersignature: vec![0xFF; 32],
        };
        let mut try_salt = new_salt;
        let mut try_seed = new_seed;
        assert!(matches!(
            registry.stage5_initiate_retail_return(
                "ITEM-001",
                &bad_relinquish,
                &anchor_a,
                &mut try_salt,
                &mut try_seed,
                &pqc,
            ),
            Err(CustodyLifecycleError::ReturnHijackBlocked(_))
        ));
        assert_eq!(try_seed, [0u8; 32]);

        // Reusing old sk_0_seed for replacement fails closed even with valid signature!
        let mut hijack_relinquish = CustodyRelinquish {
            relinquish_id: "REL-HIJACK".to_string(),
            item_id: "ITEM-001".to_string(),
            buyer_did: BUYER_1_DID.to_string(),
            buyer_pk_1: buyer1_pk.clone(),
            retailer_did: RETAILER_DID.to_string(),
            old_commitment_c_i: c_1,
            replacement_commitment_c_i: new_c_i,
            replacement_genesis_pk_0: pqc.derive_genesis_public_key(&seed_a).unwrap(),
            relinquished_at_unix: 1_765_004_050,
            buyer_signature: Vec::new(),
            retailer_countersignature: Vec::new(),
        };
        let hijack_payload = encode_relinquish_payload(&hijack_relinquish);
        hijack_relinquish.buyer_signature = pqc
            .sign_did_proof(BUYER_1_DID, QECP_DOMAIN_CUSTODY_RELINQUISH, &hijack_payload)
            .unwrap();
        hijack_relinquish.retailer_countersignature = pqc
            .sign_did_proof(RETAILER_DID, QECP_DOMAIN_CUSTODY_RELINQUISH, &hijack_payload)
            .unwrap();
        let mut reused_seed = seed_a;
        let mut reused_salt = new_salt;
        assert!(matches!(
            registry.stage5_initiate_retail_return(
                "ITEM-001",
                &hijack_relinquish,
                &anchor_a,
                &mut reused_salt,
                &mut reused_seed,
                &pqc,
            ),
            Err(CustodyLifecycleError::ReturnHijackBlocked(_))
        ));

        // Valid Stage 5 return with buyer CustodyRelinquish + retailer co-sig + fresh sk_0_seed'
        let rel_payload = encode_relinquish_payload(&bad_relinquish);
        bad_relinquish.buyer_signature = pqc
            .sign_did_proof(BUYER_1_DID, QECP_DOMAIN_CUSTODY_RELINQUISH, &rel_payload)
            .unwrap();
        bad_relinquish.retailer_countersignature = pqc
            .sign_did_proof(RETAILER_DID, QECP_DOMAIN_CUSTODY_RELINQUISH, &rel_payload)
            .unwrap();
        let mut return_salt = new_salt;
        let mut return_seed = new_seed;
        let mut resealed_qr = registry
            .stage5_initiate_retail_return(
                "ITEM-001",
                &bad_relinquish,
                &anchor_a,
                &mut return_salt,
                &mut return_seed,
                &pqc,
            )
            .expect("valid Stage 5 return transitions to RetailReSealEscrow");
        assert_eq!(return_seed, [0u8; 32]);
        assert_eq!(
            registry.get_record("ITEM-001").unwrap().stage,
            CustodyStage::RetailReSealEscrow
        );

        // Complete re-seal back to RetailStock under replacement seed sk_0_seed'.
        let new_leaf = merkle_item_leaf(&new_c_i, &new_pk_0);
        let new_carton_proof = build_merkle_root_and_proof(&[new_leaf], 0).unwrap();
        let new_batch_proof = build_merkle_root_and_proof(&[new_carton_proof.root], 0).unwrap();
        let reseal_sig = pqc
            .sign_did_proof(RETAILER_DID, QECP_DOMAIN_RESEAL_ATTEST, &new_batch_proof.root)
            .unwrap();
        registry
            .stage5_complete_reseal_to_retail_stock(
                "ITEM-001",
                RETAILER_DID,
                new_batch_proof.root,
                new_carton_proof.root,
                reseal_sig.clone(),
                1_765_004_200,
                &pqc,
            )
            .expect("re-seal returns item to RetailStock");

        // Buyer 2 buys re-sealed item cleanly; old sk_0_seed can never reclaim it!
        let pos_cred_2 = registry
            .stage4_issue_pos_purchase_credential(
                &PosCheckoutRequest {
                    receipt_id: "POS-RCPT-2026-002".to_string(),
                    sale_commitment_c_i: new_c_i,
                    carton_sub_root: new_carton_proof.root,
                    carton_id: "CARTON-RESEAL".to_string(),
                    pos_did: POS_DID.to_string(),
                    untp_passport_uri: "https://untp.example/dpp/atlas-jacket-001".to_string(),
                    purchased_at_unix: 1_765_005_000,
                },
                &pqc,
            )
            .unwrap();
        let batch_sig_2 = pqc
            .sign_did_proof(RETAILER_DID, QECP_DOMAIN_BATCH_ROOT, &new_batch_proof.root)
            .unwrap();
        let inclusion_2 = BatchInclusionProof {
            item_to_carton: new_carton_proof,
            carton_to_batch: new_batch_proof,
            manufacturer_did: RETAILER_DID.to_string(),
            manufacturer_pk: pqc.derive_did_public_key(RETAILER_DID).unwrap(),
            batch_root_signature: batch_sig_2,
        };
        let mut stale_seed_attempt = seed_a;
        let mut attempt_salt = new_salt;
        assert_eq!(
            registry.stage4_claim_to_active_vault(
                "ITEM-001",
                BUYER_2_DID,
                &anchor_a,
                &mut attempt_salt,
                &mut stale_seed_attempt,
                &pos_cred_2,
                &inclusion_2,
                1_765_005_050,
                &pqc,
            ),
            Err(CustodyLifecycleError::GenesisKeyMismatch)
        );
        assert_eq!(stale_seed_attempt, [0u8; 32]);

        let mut claim_salt_2 = new_salt;
        registry
            .stage4_claim_to_active_vault(
                "ITEM-001",
                BUYER_2_DID,
                &anchor_a,
                &mut claim_salt_2,
                resealed_qr.expose_mut_for_claim(),
                &pos_cred_2,
                &inclusion_2,
                1_765_005_100,
                &pqc,
            )
            .expect("Buyer 2 claims re-sealed item cleanly");

        // Stage 6a: P2P Resale (`Active -> Rebound`), wiping Buyer 2 endpoints cleanly.
        let buyer2_pk = pqc.derive_did_public_key(BUYER_2_DID).unwrap();
        let carol_pk = pqc.derive_did_public_key(TRUSTED_CAROL_DID).unwrap();
        let mut p2p_transfer = CustodyTransferCredential {
            transfer_id: "XFER-P2P-001".to_string(),
            item_id: "ITEM-001".to_string(),
            from_did: BUYER_2_DID.to_string(),
            from_pk: buyer2_pk,
            target: CustodyTransferTarget::PeerRecipient {
                recipient_did: TRUSTED_CAROL_DID.to_string(),
                recipient_pk_2: carol_pk.clone(),
            },
            prior_endpoints_wiped: true,
            transferred_at_unix: 1_765_006_000,
            owner_signature: Vec::new(),
        };
        let xfer_payload = encode_transfer_payload(&p2p_transfer);
        p2p_transfer.owner_signature = pqc
            .sign_did_proof(BUYER_2_DID, QECP_DOMAIN_P2P_TRANSFER, &xfer_payload)
            .unwrap();
        registry
            .stage6_transfer_or_release(&p2p_transfer, &pqc)
            .expect("Stage 6 P2P transfer succeeds");
        let rec_rebound = registry.get_record("ITEM-001").unwrap();
        assert_eq!(rec_rebound.stage, CustodyStage::Rebound);
        assert_eq!(rec_rebound.custodian_did.as_deref(), Some(TRUSTED_CAROL_DID));
        assert!(rec_rebound
            .payment_endpoints
            .iter()
            .all(|e| !e.contains(BUYER_2_DID)));
        assert!(rec_rebound
            .ar_endpoints
            .iter()
            .all(|e| !e.contains(BUYER_2_DID)));

        // Stage 6b: Carol releases to Op-Shop `BearerClaimable`, wiping Carol's endpoints completely.
        let mut bearer_secret = [0x5Du8; 32];
        let bearer_commit = compute_bearer_claim_commitment(&anchor_a_bytes, &bearer_secret);
        let mut opshop_release = CustodyTransferCredential {
            transfer_id: "XFER-OPSHOP-002".to_string(),
            item_id: "ITEM-001".to_string(),
            from_did: TRUSTED_CAROL_DID.to_string(),
            from_pk: carol_pk,
            target: CustodyTransferTarget::OpShopBearerClaimable {
                bearer_claim_commitment: bearer_commit,
            },
            prior_endpoints_wiped: true,
            transferred_at_unix: 1_765_007_000,
            owner_signature: Vec::new(),
        };
        let rel_opshop_payload = encode_transfer_payload(&opshop_release);
        opshop_release.owner_signature = pqc
            .sign_did_proof(
                TRUSTED_CAROL_DID,
                QECP_DOMAIN_P2P_TRANSFER,
                &rel_opshop_payload,
            )
            .unwrap();
        registry
            .stage6_transfer_or_release(&opshop_release, &pqc)
            .expect("Op-Shop BearerClaimable release succeeds");
        let rec_bearer = registry.get_record("ITEM-001").unwrap();
        assert_eq!(rec_bearer.stage, CustodyStage::BearerClaimable);
        assert!(rec_bearer.custodian_did.is_none());
        assert!(rec_bearer.payment_endpoints.is_empty());
        assert!(rec_bearer.ar_endpoints.is_empty());

        // New bearer Buyer 1 claims from Op-Shop; bearer_secret is volatile-zeroized.
        let new_owner_pk = pqc.derive_did_public_key(BUYER_1_DID).unwrap();
        let bearer_claim_payload =
            encode_bearer_claim_payload("ITEM-001", BUYER_1_DID, &bearer_commit, 1_765_008_000);
        let bearer_claim_sig = pqc
            .sign_did_proof(
                BUYER_1_DID,
                QECP_DOMAIN_BEARER_CLAIM,
                &bearer_claim_payload,
            )
            .unwrap();
        registry
            .stage6_claim_bearer_item(
                "ITEM-001",
                BUYER_1_DID,
                new_owner_pk,
                &anchor_a,
                &mut bearer_secret,
                &bearer_claim_sig,
                1_765_008_000,
                &pqc,
            )
            .expect("BearerClaimable item claimed cleanly");
        assert_eq!(bearer_secret, [0u8; 32]);
        let final_rec = registry.get_record("ITEM-001").unwrap();
        assert_eq!(final_rec.stage, CustodyStage::Rebound);
        assert!(final_rec.nquin_history.iter().all(|q| q.verify_parity()));
    }

    #[test]
    fn acl_s100_local_join_price_blinded_gift_voucher_and_pull_recall_checker() {
        let pqc = TestAnchorPqcProvider::default();
        let mut registry = CustodyLifecycleRegistry::new();
        let anchor = sample_anchor128(0x55);
        let mut salt = [0x44u8; 32];
        let seed = [0x33u8; 32];

        let (r_batch, mut bundles) = registry
            .stage1_mint_batch(
                MFG_DID,
                vec![(
                    "CARTON-ACL".to_string(),
                    vec![MintItemInput {
                        item_id: "JACKET-ACL-01".to_string(),
                        anchor,
                        item_salt: salt,
                        sk_0_seed: seed,
                    }],
                )],
                1_765_000_000,
                &pqc,
            )
            .unwrap();
        let r_carton = bundles[0].carton_sub_root;
        registry
            .stage2_delegate_wholesale_batch(
                r_batch,
                vec![r_carton],
                MFG_DID,
                WHOLESALER_DID,
                "https://untp.example/events/acl-w1",
                "EVT-ACL-W1",
                1_765_000_100,
                &pqc,
            )
            .unwrap();
        registry
            .stage3_delegate_retail_carton(
                r_carton,
                WHOLESALER_DID,
                RETAILER_DID,
                "https://untp.example/events/acl-r1",
                "EVT-ACL-R1",
                1_765_000_200,
                &pqc,
            )
            .unwrap();
        let c_i = registry
            .get_record("JACKET-ACL-01")
            .unwrap()
            .sale_commitment_c_i;
        let pos_cred = registry
            .stage4_issue_pos_purchase_credential(
                &PosCheckoutRequest {
                    receipt_id: "ACL-RCPT-100".to_string(),
                    sale_commitment_c_i: c_i,
                    carton_sub_root: r_carton,
                    carton_id: "CARTON-ACL".to_string(),
                    pos_did: POS_DID.to_string(),
                    untp_passport_uri: "https://untp.example/dpp/jacket-acl-01".to_string(),
                    purchased_at_unix: 1_765_000_300,
                },
                &pqc,
            )
            .unwrap();
        let inclusion = registry
            .build_batch_inclusion_proof(&bundles[0].item_leaves, 0, &[r_carton], 0)
            .unwrap();
        let mut claim_salt = salt;
        registry
            .stage4_claim_to_active_vault(
                "JACKET-ACL-01",
                BUYER_1_DID,
                &anchor,
                &mut claim_salt,
                bundles[0].sealed_qr_seeds[0].expose_mut_for_claim(),
                &pos_cred,
                &inclusion,
                1_765_000_400,
                &pqc,
            )
            .unwrap();

        let receipt = AclSection100Receipt {
            receipt_id: "ACL-RCPT-100".to_string(),
            supplier_name: "Melbourne Ethical Apparel Pty Ltd".to_string(),
            supplier_abn_acn: "ABN 51 824 753 556".to_string(),
            supply_date_iso: "2026-12-06T03:15:00Z".to_string(),
            item_description: "Merino Waterproof Shell Jacket (Size M)".to_string(),
            price_paid_cents: 42_995,
            currency: "AUD".to_string(),
            sale_commitment_c_i: c_i,
            untp_passport_uri: "https://untp.example/dpp/jacket-acl-01".to_string(),
            batch_id: "BATCH-2026-MERINO-42".to_string(),
            pos_did: POS_DID.to_string(),
        };

        // Join ACL s 100(4) receipt locally inside WellFair against physical anchor + custody record.
        let dossier = join_acl_receipt_locally(
            &receipt,
            registry.get_record("JACKET-ACL-01").unwrap(),
            &anchor,
            &mut salt,
            1_765_000_500,
            &pqc,
        )
        .expect("local ACL + UNTP DPP join succeeds");
        assert_eq!(salt, [0u8; 32]);
        assert!(dossier.nquin_audit.verify_parity());

        // Derive price-blinded gift warranty voucher and verify price is completely blinded!
        let blind_salt_raw = [0x7Eu8; 32];
        let mut blind_salt = blind_salt_raw;
        let voucher = derive_price_blinded_gift_voucher(
            &receipt,
            "GIFT-VOUCHER-2026-01",
            &r_batch,
            &mut blind_salt,
            POS_DID,
            1_765_000_600,
            &pqc,
        )
        .expect("derives price-blinded gift voucher");
        assert_eq!(blind_salt, [0u8; 32]);
        assert!(voucher.nquin_audit.verify_parity());

        let voucher_json = serde_json::to_string(&voucher).unwrap();
        assert!(!voucher_json.contains("price_paid_cents"));
        assert!(!voucher_json.contains("42995"));
        assert!(verify_price_blinded_gift_voucher(&voucher, &r_batch, &pqc).is_ok());
        assert!(voucher.verify_revealed_price(42_995, "AUD", &blind_salt_raw));
        assert!(!voucher.verify_revealed_price(10_000, "AUD", &blind_salt_raw));

        // Tampered voucher fails closed.
        let mut tampered_voucher = voucher.clone();
        tampered_voucher.supply_date_iso = "2020-01-01T00:00:00Z".to_string();
        assert_eq!(
            verify_price_blinded_gift_voucher(&tampered_voucher, &r_batch, &pqc),
            Err(CustodyLifecycleError::PriceDisclosureVerificationFailed)
        );

        // Pull-based local safety recall checker: clear bulletin, then recalled batch bulletin.
        let clean_bulletin = SafetyRecallBulletin::build_signed(
            "ACCC-2026-12-06-A",
            1_765_001_000,
            ACCC_RECALL_DID,
            vec![BatchSafetyRecallNotice {
                notice_id: "PRA-2026-9901".to_string(),
                batch_id: "BATCH-OTHER-99".to_string(),
                severity: RecallSeverity::Advisory,
                hazard_summary: "Loose toggle cord".to_string(),
                remedy_instruction: "Return for free replacement".to_string(),
                issued_date_iso: "2026-12-06".to_string(),
                recall_authority_uri: "https://www.productsafety.gov.au/recalls/9901".to_string(),
            }],
            &pqc,
        )
        .unwrap();
        let clear = check_local_safety_recalls(
            &receipt.batch_id,
            &receipt.sale_commitment_c_i,
            &clean_bulletin,
            1_765_001_100,
            &pqc,
        )
        .unwrap();
        assert!(matches!(clear, RecallCheckOutcome::Clear { .. }));

        let matched_bulletin = SafetyRecallBulletin::build_signed(
            "ACCC-2026-12-06-B",
            1_765_002_000,
            ACCC_RECALL_DID,
            vec![BatchSafetyRecallNotice {
                notice_id: "PRA-2026-9902".to_string(),
                batch_id: "BATCH-2026-MERINO-42".to_string(),
                severity: RecallSeverity::CriticalSafetyHazard,
                hazard_summary: "Button clasp flammability non-compliance".to_string(),
                remedy_instruction: "Cease use immediately and claim full ACL refund".to_string(),
                issued_date_iso: "2026-12-06".to_string(),
                recall_authority_uri: "https://www.productsafety.gov.au/recalls/9902".to_string(),
            }],
            &pqc,
        )
        .unwrap();
        let hit = check_local_safety_recalls(
            &receipt.batch_id,
            &receipt.sale_commitment_c_i,
            &matched_bulletin,
            1_765_002_100,
            &pqc,
        )
        .unwrap();
        assert!(matches!(hit, RecallCheckOutcome::RecallMatched { .. }));

        // Spoofed recall bulletin fails signature verification.
        let mut forged_bulletin = matched_bulletin;
        forged_bulletin.notices[0].hazard_summary = "Forged notice".to_string();
        assert!(matches!(
            check_local_safety_recalls(
                &receipt.batch_id,
                &receipt.sale_commitment_c_i,
                &forged_bulletin,
                1_765_002_200,
                &pqc,
            ),
            Err(CustodyLifecycleError::RecallBulletinInvalid(_))
        ));
    }

    #[test]
    fn stalker_blocklist_disables_public_agent_and_returns_byte_identical_generic_artwork() {
        let mut gate = AnchorAuraPolicyGate::new(
            "ART-JACKET-42",
            BUYER_1_DID,
            "Southern Cross Botanical Print",
            "Atelier Atlas",
            "Edition textile weave #42 — public craft catalog entry.",
            "Personal memory note: worn at Brunswick community workshop.",
        )
        .unwrap();

        gate.allow_trusted_social_peer(TRUSTED_CAROL_DID).unwrap();
        // Even if Bob was previously trusted before turning hostile, acp:deny must override!
        gate.allow_trusted_social_peer(STALKER_BOB_DID).unwrap();
        gate.add_none_of_exclusion(STRANGER_EVE_DID);
        gate.add_protective_block(STALKER_BOB_DID, "protective-safety-block", 1_765_010_000);

        // PublicAgent fallback MUST automatically disable whenever ProtectiveBlockList is active.
        assert!(!gate.public_agent_fallback_enabled());

        let bob_scan = gate.evaluate_scan(Some(STALKER_BOB_DID), 1_765_010_100);
        let burner_scan = gate.evaluate_scan(None, 1_765_010_100);
        let eve_noneof_scan = gate.evaluate_scan(Some(STRANGER_EVE_DID), 1_765_010_100);
        let unknown_stranger_scan =
            gate.evaluate_scan(Some("did:qi:z6MkUnknownScanner111111111111"), 1_765_010_100);
        let carol_trusted_scan = gate.evaluate_scan(Some(TRUSTED_CAROL_DID), 1_765_010_100);

        assert_eq!(bob_scan.posture, BlockListAccessPosture::GenericArtworkOnly);
        assert_eq!(bob_scan.acp_rule_precedence, "acp:deny");
        assert!(!bob_scan.public_agent_enabled);
        assert_eq!(burner_scan.posture, BlockListAccessPosture::GenericArtworkOnly);
        assert_eq!(eve_noneof_scan.posture, BlockListAccessPosture::GenericArtworkOnly);
        assert_eq!(
            unknown_stranger_scan.posture,
            BlockListAccessPosture::GenericArtworkOnly
        );

        // Fixed 512-byte response is 100% byte-for-byte identical across blocked, burner, noneOf, and stranger!
        assert_eq!(bob_scan.external_packet.as_bytes().len(), AURA_FIXED_RESPONSE_BYTES);
        assert_eq!(
            bob_scan.external_packet.as_bytes(),
            burner_scan.external_packet.as_bytes()
        );
        assert_eq!(
            bob_scan.external_packet.as_bytes(),
            eve_noneof_scan.external_packet.as_bytes()
        );
        assert_eq!(
            bob_scan.external_packet.as_bytes(),
            unknown_stranger_scan.external_packet.as_bytes()
        );
        assert!(!bob_scan
            .external_packet
            .payload_summary()
            .contains("Brunswick"));
        assert!(!bob_scan
            .external_packet
            .payload_summary()
            .contains(BUYER_1_DID));

        // Trusted, unblocked peer Carol still sees the private social lens cleanly.
        assert_eq!(
            carol_trusted_scan.posture,
            BlockListAccessPosture::NormalDisclosure
        );
        assert!(carol_trusted_scan
            .external_packet
            .payload_summary()
            .contains("Brunswick"));
        assert!(bob_scan.internal_audit_nquin.verify_parity());
        assert!(carol_trusted_scan.internal_audit_nquin.verify_parity());
    }

    #[test]
    fn nfc_child_capsule_quorum_size_bounds_and_72h_tee_audit_lock() {
        let pqc = TestAnchorPqcProvider::default();
        let sealer = TestHpkeCapsuleSealer::default();

        let t0 = 1_765_100_000u64;
        let epoch_expires = t0 + 30 * 86_400;
        let mut subkey_secret = [0x6Au8; 32];
        let mut enclave = ResponderTeeEnclave::provision(
            "ANVIL-NP64-AMBULANCE-VIC-007",
            RESPONDER_DID,
            "EPOCH-2026-W49-SUBKEY",
            t0,
            epoch_expires,
            &mut subkey_secret,
            t0,
            &sealer,
        )
        .expect("provisions responder TEE enclave");
        assert_eq!(subkey_secret, [0u8; 32]);

        let capsule = ChildEmergencyCapsule {
            capsule_id: "CHILD-CAP-MAYA-01".to_string(),
            first_name: "Maya".to_string(),
            guardian_phone: "+61-400-555-019".to_string(),
            critical_medical_alerts: vec![
                "Severe peanut anaphylaxis — EpiPen Jr in front pocket".to_string(),
            ],
            guardian_quorum_dids: vec![GUARDIAN_A_DID.to_string(), GUARDIAN_B_DID.to_string()],
            quorum_policy: ParentalQuorumPolicy::TwoOfTwo,
            epoch_id: "EPOCH-2026-W49".to_string(),
            epoch_subkey_id: "EPOCH-2026-W49-SUBKEY".to_string(),
            issued_at_unix: t0,
            expires_at_unix: t0 + 14 * 86_400,
            inert_to_strangers: true,
        };
        let digest = capsule.approval_digest();
        let sig_a = GuardianQuorumApproval {
            guardian_did: GUARDIAN_A_DID.to_string(),
            signature: pqc
                .sign_did_proof(GUARDIAN_A_DID, QECP_DOMAIN_GUARDIAN_QUORUM, &digest)
                .unwrap(),
        };
        let sig_b = GuardianQuorumApproval {
            guardian_did: GUARDIAN_B_DID.to_string(),
            signature: pqc
                .sign_did_proof(GUARDIAN_B_DID, QECP_DOMAIN_GUARDIAN_QUORUM, &digest)
                .unwrap(),
        };

        // 2-of-2 policy fails closed with only 1 approval (or duplicate same-guardian approvals).
        assert!(matches!(
            seal_child_capsule_for_nfc_tag(
                &capsule,
                &[sig_a.clone(), sig_a.clone()],
                NfcTagStandard::Iso15693GarmentButton,
                4096,
                &enclave.epoch_subkey_pk,
                &sealer,
                &pqc,
            ),
            Err(TeeLockError::InvalidQuorum(_))
        ));

        // Out-of-range NFC tag capacity (< 4096 or > 8192) fails closed.
        assert!(matches!(
            seal_child_capsule_for_nfc_tag(
                &capsule,
                &[sig_a.clone(), sig_b.clone()],
                NfcTagStandard::NtagInnerLiningMatrix,
                2048,
                &enclave.epoch_subkey_pk,
                &sealer,
                &pqc,
            ),
            Err(TeeLockError::InvalidNfcTagCapacity(2048))
        ));

        let tag_image = seal_child_capsule_for_nfc_tag(
            &capsule,
            &[sig_a, sig_b],
            NfcTagStandard::Iso15693GarmentButton,
            4096,
            &enclave.epoch_subkey_pk,
            &sealer,
            &pqc,
        )
        .expect("seals 2-of-2 child NFC capsule");

        // Verify 1800..=2400 byte payload inside 4096..=8192 byte tag, 100% inert to strangers.
        assert!((NFC_CAPSULE_MIN_BYTES..=NFC_CAPSULE_MAX_BYTES)
            .contains(&tag_image.sealed_payload.len()));
        assert!(tag_image.sealed_payload.len() <= tag_image.tag_capacity_bytes);
        let raw_text_probe = String::from_utf8_lossy(&tag_image.sealed_payload);
        assert!(!raw_text_probe.contains("Maya"));
        assert!(!raw_text_probe.contains("555-019"));
        assert!(!raw_text_probe.contains("EpiPen"));

        // Stranger with wrong key fails AEAD unseal.
        let wrong_secret = compute_entry_digest32(b"STRANGER-RANDOM-KEY");
        assert!(matches!(
            sealer.unseal_capsule(
                &tag_image.sealed_payload,
                &tag_image.epoch_subkey_id,
                &wrong_secret,
                &tag_image.aad,
            ),
            Err(TeeLockError::HpkeUnsealFailed(_))
        ));

        // Offline decryption WITHOUT audit token enqueueing MUST refuse fail-closed.
        assert_eq!(
            enclave.offline_decrypt_nfc_capsule(&tag_image, t0 + 100, false, &sealer, &pqc),
            Err(TeeLockError::AuditTokenNotEnqueued)
        );
        assert_eq!(enclave.monotonic_counter, 0);

        // Authorized offline emergency decryption co-signs & enqueues DelayedStoreAndForwardAuditToken.
        let (decrypted, token) = enclave
            .offline_decrypt_nfc_capsule(&tag_image, t0 + 120, true, &sealer, &pqc)
            .expect("offline emergency decryption succeeds with TEE audit co-signature");
        assert_eq!(decrypted.first_name, "Maya");
        assert_eq!(enclave.monotonic_counter, 1);
        assert_eq!(enclave.pending_audit_tokens.len(), 1);
        assert!(token.nquin_audit.verify_parity());
        assert!(ResponderTeeEnclave::verify_audit_token(&token, &pqc).is_ok());

        // Exactly at 72 hours (259_200 s) post-reconnection: still allowed.
        assert!(enclave
            .unseal_epoch_subkey(t0 + TEE_AUDIT_LOCK_MAX_AGE_SECS)
            .is_ok());

        // At 72h + 1s (259_201 s) with un-flushed audit token: 72h hardware lock trips fail-closed!
        let overdue_time = t0 + TEE_AUDIT_LOCK_MAX_AGE_SECS + 1;
        assert!(matches!(
            enclave.unseal_epoch_subkey(overdue_time),
            Err(TeeLockError::UnflushedAuditTokenOverdue72h {
                oldest_age_secs: 259_201,
                deadline_secs: 259_200,
                pending_count: 1,
            })
        ));
        assert!(matches!(
            enclave.offline_decrypt_nfc_capsule(&tag_image, overdue_time, true, &sealer, &pqc),
            Err(TeeLockError::UnflushedAuditTokenOverdue72h { .. })
        ));

        // Forged/incomplete Databox flush receipt fails closed and leaves lock engaged.
        let mut bad_flush = enclave
            .build_databox_flush_receipt("FLUSH-BAD", GUARDIAN_A_DID, overdue_time, &pqc)
            .unwrap();
        bad_flush.acknowledged_token_ids.clear();
        assert!(matches!(
            enclave.flush_audit_tokens_to_databox(&bad_flush, &pqc),
            Err(TeeLockError::AuditFlushRejected(_))
        ));

        // Legitimate guardian Databox flush clears pending tokens and unlocks unseal_epoch_subkey!
        let good_flush = enclave
            .build_databox_flush_receipt("FLUSH-001", GUARDIAN_A_DID, overdue_time, &pqc)
            .unwrap();
        assert_eq!(
            enclave
                .flush_audit_tokens_to_databox(&good_flush, &pqc)
                .unwrap(),
            1
        );
        assert!(enclave.pending_audit_tokens.is_empty());
        assert!(enclave.unseal_epoch_subkey(overdue_time + 10).is_ok());

        // Clock rollback and expired epoch must refuse fail-closed.
        assert!(matches!(
            enclave.unseal_epoch_subkey(overdue_time - 1),
            Err(TeeLockError::ClockRollbackDetected { .. })
        ));
        assert!(matches!(
            enclave.unseal_epoch_subkey(epoch_expires),
            Err(TeeLockError::EpochExpired { .. })
        ));
    }

    #[test]
    fn one_of_two_quorum_anchor92_and_acl_validation_guards() {
        let pqc = TestAnchorPqcProvider::default();
        let sealer = TestHpkeCapsuleSealer::default();
        let t0 = 1_765_200_000u64;
        let mut subkey_secret = [0x91u8; 32];
        let mut enclave = ResponderTeeEnclave::provision(
            "ANVIL-NP64-SCHOOL-NURSE-002",
            RESPONDER_DID,
            "EPOCH-2026-W50-SUBKEY",
            t0,
            t0 + 7 * 86_400,
            &mut subkey_secret,
            t0,
            &sealer,
        )
        .unwrap();

        let cap = ChildEmergencyCapsule {
            capsule_id: "CHILD-CAP-LEO-02".to_string(),
            first_name: "Leo".to_string(),
            guardian_phone: "+61-400-555-088".to_string(),
            critical_medical_alerts: vec!["Type 1 diabetes — insulin pump".to_string()],
            guardian_quorum_dids: vec![GUARDIAN_A_DID.to_string(), GUARDIAN_B_DID.to_string()],
            quorum_policy: ParentalQuorumPolicy::OneOfTwo,
            epoch_id: "EPOCH-2026-W50".to_string(),
            epoch_subkey_id: "EPOCH-2026-W50-SUBKEY".to_string(),
            issued_at_unix: t0,
            expires_at_unix: t0 + 5 * 86_400,
            inert_to_strangers: true,
        };
        let digest = cap.approval_digest();
        let single_approval = GuardianQuorumApproval {
            guardian_did: GUARDIAN_B_DID.to_string(),
            signature: pqc
                .sign_did_proof(GUARDIAN_B_DID, QECP_DOMAIN_GUARDIAN_QUORUM, &digest)
                .unwrap(),
        };
        let tag = seal_child_capsule_for_nfc_tag(
            &cap,
            &[single_approval],
            NfcTagStandard::NtagInnerLiningMatrix,
            8192,
            &enclave.epoch_subkey_pk,
            &sealer,
            &pqc,
        )
        .expect("1-of-2 quorum seals NTAG 8192B tag");
        assert!((NFC_CAPSULE_MIN_BYTES..=NFC_CAPSULE_MAX_BYTES).contains(&tag.sealed_payload.len()));
        let (dec, _) = enclave
            .offline_decrypt_nfc_capsule(&tag, t0 + 30, true, &sealer, &pqc)
            .unwrap();
        assert_eq!(dec.first_name, "Leo");

        // Verify Anchor92 claim and invalid ACL ABN rejection.
        let mut reg = CustodyLifecycleRegistry::new();
        let anchor92 = sample_anchor92(0x31);
        let salt = [0x19u8; 32];
        let seed = [0x29u8; 32];
        let (r_batch, mut bundles) = reg
            .stage1_mint_batch(
                MFG_DID,
                vec![(
                    "CARTON-A92".to_string(),
                    vec![MintItemInput {
                        item_id: "TEXTILE-92".to_string(),
                        anchor: anchor92,
                        item_salt: salt,
                        sk_0_seed: seed,
                    }],
                )],
                t0,
                &pqc,
            )
            .unwrap();
        let r_carton = bundles[0].carton_sub_root;
        reg.stage2_delegate_wholesale_batch(
            r_batch,
            vec![r_carton],
            MFG_DID,
            WHOLESALER_DID,
            "https://untp.example/events/a92-w",
            "EVT-A92-W",
            t0 + 10,
            &pqc,
        )
        .unwrap();
        reg.stage3_delegate_retail_carton(
            r_carton,
            WHOLESALER_DID,
            RETAILER_DID,
            "https://untp.example/events/a92-r",
            "EVT-A92-R",
            t0 + 20,
            &pqc,
        )
        .unwrap();
        let c_92 = reg.get_record("TEXTILE-92").unwrap().sale_commitment_c_i;
        let pos = reg
            .stage4_issue_pos_purchase_credential(
                &PosCheckoutRequest {
                    receipt_id: "POS-92".to_string(),
                    sale_commitment_c_i: c_92,
                    carton_sub_root: r_carton,
                    carton_id: "CARTON-A92".to_string(),
                    pos_did: POS_DID.to_string(),
                    untp_passport_uri: "https://untp.example/dpp/textile-92".to_string(),
                    purchased_at_unix: t0 + 30,
                },
                &pqc,
            )
            .unwrap();
        let inc = reg
            .build_batch_inclusion_proof(&bundles[0].item_leaves, 0, &[r_carton], 0)
            .unwrap();
        let mut claim_salt = salt;
        reg.stage4_claim_to_active_vault(
            "TEXTILE-92",
            BUYER_1_DID,
            &anchor92,
            &mut claim_salt,
            bundles[0].sealed_qr_seeds[0].expose_mut_for_claim(),
            &pos,
            &inc,
            t0 + 40,
            &pqc,
        )
        .expect("Anchor92 claim succeeds");

        let bad_abn = AclSection100Receipt {
            receipt_id: "BAD-ABN".to_string(),
            supplier_name: "Supplier".to_string(),
            supplier_abn_acn: "12345".to_string(),
            supply_date_iso: "2026-12-06".to_string(),
            item_description: "Garment".to_string(),
            price_paid_cents: 5000,
            currency: "AUD".to_string(),
            sale_commitment_c_i: c_92,
            untp_passport_uri: "https://untp.example/dpp/textile-92".to_string(),
            batch_id: "BATCH-92".to_string(),
            pos_did: POS_DID.to_string(),
        };
        assert!(matches!(
            bad_abn.validate(),
            Err(CustodyLifecycleError::ReceiptValidationFailed(_))
        ));
    }
}
