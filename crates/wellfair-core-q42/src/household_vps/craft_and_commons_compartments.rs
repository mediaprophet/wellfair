//! Adult craft/practice compartment isolation (forge, apothecary, commons),
//! Australian ABN Modulus-89 trade characterisation, and WSL2 / Primary OS migration capsules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use crate::sanctuary_ingest::{q_hash_u64, NQuin48};
use serde::{Deserialize, Serialize};

use super::topology_and_seats::{
    FamilyVillagePersonalVps, FamilyVpsAccessOutcome, HouseholdSeatRole,
};

/// A distinct craft, small-business shopfront, or professional practice hosted on the Family VPS
/// (e.g. Father's Blacksmith/Engineering Forge vs. Mother's Clinical Apothecary/Practice).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageShopfrontOrCraftWork {
    pub work_id: String,
    pub title: String,
    pub craft_archetype: String,
    pub shopfront_subdomain: String,
    pub owner_principal_did: String,
    pub co_steward_dids: Vec<String>,
    pub treasury_account_id: String,
    pub hosted_qap_ids: Vec<String>,
    pub public_qcdn_catalog_enabled: bool,
    pub isolated_from_other_family_works: bool,
}

impl FamilyVillagePersonalVps {
    /// Evaluates whether `caller_did` is permitted to administer or publish to a specific
    /// `VillageShopfrontOrCraftWork` on the Family VPS, enforcing strict compartment isolation
    /// between Father's works, Mother's works, and children's seats.
    pub fn authorize_family_craft_work_operation(
        &self,
        work_id: &str,
        caller_did: &str,
        now_unix: u64,
    ) -> FamilyVpsAccessOutcome {
        let make_quin = |code: u64| {
            NQuin48::new(
                q_hash_u64(work_id),
                q_hash_u64("vps:familyCraftWorkAccess"),
                code,
                q_hash_u64(caller_did),
                now_unix,
            )
        };

        let Some(work) = self.family_works.iter().find(|w| w.work_id == work_id) else {
            return FamilyVpsAccessOutcome::BlockedFailClosed {
                reason: format!(
                    "Work '{work_id}' not found on Family VPS '{}'",
                    self.homestead_root_domain
                ),
                receipt_quin: make_quin(0),
            };
        };

        if let Some(seat) = self.seats.iter().find(|s| s.natural_person_did == caller_did) {
            if matches!(seat.role, HouseholdSeatRole::ChildOrAdolescentDependent { .. }) {
                return FamilyVpsAccessOutcome::BlockedFailClosed {
                    reason: format!(
                        "Blocked: minor dependent seat '{}' cannot administer adult shopfront '{}'",
                        seat.display_name, work.shopfront_subdomain
                    ),
                    receipt_quin: make_quin(0),
                };
            }
        }

        if work.owner_principal_did == caller_did
            || work.co_steward_dids.iter().any(|d| d == caller_did)
        {
            FamilyVpsAccessOutcome::PermittedAdultCraftWork {
                work_id: work.work_id.clone(),
                shopfront_subdomain: work.shopfront_subdomain.clone(),
                receipt_quin: make_quin(1),
            }
        } else {
            FamilyVpsAccessOutcome::BlockedFailClosed {
                reason: format!(
                    "Compartment Isolation: '{}' is owned by '{}' and isolated from caller '{}'",
                    work.shopfront_subdomain, work.owner_principal_did, caller_did
                ),
                receipt_quin: make_quin(0),
            }
        }
    }
}

pub fn validate_australian_abn_mod89(raw_abn: &str) -> Result<String, String> {
    let digits: Vec<u32> = raw_abn
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| {
            c.to_digit(10)
                .ok_or_else(|| format!("Invalid non-digit character '{c}' in ABN '{raw_abn}'"))
        })
        .collect::<Result<Vec<u32>, String>>()?;

    if digits.len() != 11 {
        return Err(format!(
            "Australian ABN must have exactly 11 digits (got {} in '{raw_abn}')",
            digits.len()
        ));
    }
    if digits[0] == 0 {
        return Err("Australian ABN cannot start with 0".to_string());
    }

    const WEIGHTS: [u32; 11] = [10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19];
    let mut sum = (digits[0] - 1) * WEIGHTS[0];
    for i in 1..11 {
        sum += digits[i] * WEIGHTS[i];
    }

    if sum % 89 != 0 {
        return Err(format!(
            "ABN '{raw_abn}' failed ATO Modulus-89 checksum (sum={sum}, sum % 89 = {})",
            sum % 89
        ));
    }

    Ok(format!(
        "{}{} {}{}{} {}{}{} {}{}{}",
        digits[0],
        digits[1],
        digits[2],
        digits[3],
        digits[4],
        digits[5],
        digits[6],
        digits[7],
        digits[8],
        digits[9],
        digits[10]
    ))
}

pub const AU_STANDARD_GST_THRESHOLD_CENTS: u64 = 7_500_000;
pub const AU_NON_PROFIT_GST_THRESHOLD_CENTS: u64 = 15_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VpsTradeAndAbnCharacterisation {
    CostRecoveryAndMicroTradeBelowAbnThreshold {
        statement_by_supplier_reason: String,
        monthly_hosting_and_bandwidth_cost_cents: u64,
    },
    RegisteredAustralianTradeWithAbn {
        abn_formatted: String,
        entity_trading_name: String,
        projected_annual_turnover_cents: u64,
        gst_registered_10_percent: bool,
        monthly_hosting_and_bandwidth_cost_cents: u64,
    },
    CooperativeCommonsWithAbn {
        abn_formatted: String,
        cooperative_name: String,
        projected_annual_turnover_cents: u64,
        gst_registered_10_percent: bool,
        monthly_hosting_and_bandwidth_cost_cents: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VpsProviderNominationInfo {
    pub provider_name: String,
    pub region_and_jurisdiction_iso: String,
    pub public_ipv4: String,
    pub public_ipv6: Option<String>,
    pub ssh_port: u16,
    pub bootstrap_auth_fingerprint: String,
    pub primary_qdp_domain: String,
    pub steward_natural_person_did: String,
    pub monthly_bandwidth_quota_gib: u64,
    pub storage_quota_gib: u64,
    pub raw_australian_abn: Option<String>,
    pub trading_or_homestead_name: String,
    pub is_non_profit_cooperative: bool,
    pub projected_annual_turnover_cents: u64,
    pub monthly_provider_invoice_cost_cents: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstigatedVpsInstallationPlan {
    pub installation_id: String,
    pub provider_name: String,
    pub target_host_endpoint: String,
    pub primary_qdp_domain: String,
    pub trade_characterisation: VpsTradeAndAbnCharacterisation,
    pub auto_gst_escrow_enabled: bool,
    pub qcdn_cost_recovery_pool_target_cents: u64,
    pub generated_qdp_dns_txt_record: String,
    pub generated_bootstrap_command: String,
    pub receipt_quin: NQuin48,
}

pub fn instigate_nominated_vps_installation(
    info: &VpsProviderNominationInfo,
    now_unix: u64,
) -> Result<InstigatedVpsInstallationPlan, String> {
    if info.public_ipv4.trim().is_empty() || info.primary_qdp_domain.trim().is_empty() {
        return Err("VPS nomination requires a non-empty public IPv4/IPv6 address and primary QDP domain".to_string());
    }

    let (trade_characterisation, auto_gst_escrow_enabled, abn_opt) =
        if let Some(ref raw_abn) = info.raw_australian_abn {
            let formatted_abn = validate_australian_abn_mod89(raw_abn)?;
            if info.is_non_profit_cooperative {
                let gst = info.projected_annual_turnover_cents >= AU_NON_PROFIT_GST_THRESHOLD_CENTS;
                (
                    VpsTradeAndAbnCharacterisation::CooperativeCommonsWithAbn {
                        abn_formatted: formatted_abn.clone(),
                        cooperative_name: info.trading_or_homestead_name.clone(),
                        projected_annual_turnover_cents: info.projected_annual_turnover_cents,
                        gst_registered_10_percent: gst,
                        monthly_hosting_and_bandwidth_cost_cents: info.monthly_provider_invoice_cost_cents,
                    },
                    gst,
                    Some(formatted_abn),
                )
            } else {
                let gst = info.projected_annual_turnover_cents >= AU_STANDARD_GST_THRESHOLD_CENTS;
                (
                    VpsTradeAndAbnCharacterisation::RegisteredAustralianTradeWithAbn {
                        abn_formatted: formatted_abn.clone(),
                        entity_trading_name: info.trading_or_homestead_name.clone(),
                        projected_annual_turnover_cents: info.projected_annual_turnover_cents,
                        gst_registered_10_percent: gst,
                        monthly_hosting_and_bandwidth_cost_cents: info.monthly_provider_invoice_cost_cents,
                    },
                    gst,
                    Some(formatted_abn),
                )
            }
        } else {
            if info.projected_annual_turnover_cents >= AU_STANDARD_GST_THRESHOLD_CENTS {
                return Err(format!(
                    "Projected annual turnover ({} AUD cents) meets or exceeds the $75,000 AUD GST threshold; a valid 11-digit Australian ABN is required",
                    info.projected_annual_turnover_cents
                ));
            }
            (
                VpsTradeAndAbnCharacterisation::CostRecoveryAndMicroTradeBelowAbnThreshold {
                    statement_by_supplier_reason:
                        "ATO Statement by a Supplier: Infrastructure & Q-CDN content distribution cost-recovery below $75,000 AUD threshold"
                            .to_string(),
                    monthly_hosting_and_bandwidth_cost_cents: info.monthly_provider_invoice_cost_cents,
                },
                false,
                None,
            )
        };

    let qcdn_cost_recovery_pool_target_cents = info.monthly_provider_invoice_cost_cents.saturating_mul(12);
    let abn_clause = abn_opt
        .as_ref()
        .map(|a| format!("; qdp:abn \"{}\"", a))
        .unwrap_or_else(|| "; qdp:costRecovery \"ATO-Statement-By-Supplier\"".to_string());
    let generated_qdp_dns_txt_record = format!(
        "_qdp.{} IN TXT \"v=QDP1; qdp:signer <{}>; qdp:ipv4 \"{}\"{}; qdp:costRecoveryTargetCents \"{}\"; qdp:gstEscrow \"{}\"",
        info.primary_qdp_domain,
        info.steward_natural_person_did,
        info.public_ipv4,
        abn_clause,
        qcdn_cost_recovery_pool_target_cents,
        auto_gst_escrow_enabled
    );
    let generated_bootstrap_command = format!(
        "ssh -p {} root@{} \"WEBIZEN_DOMAIN='{}' WEBIZEN_STEWARD_DID='{}' WEBIZEN_COST_RECOVERY_CENTS='{}' WEBIZEN_GST_ESCROW='{}' bash -s\" < /var/lib/webizen-host/deploy/install-vps.sh",
        info.ssh_port,
        info.public_ipv4,
        info.primary_qdp_domain,
        info.steward_natural_person_did,
        qcdn_cost_recovery_pool_target_cents,
        auto_gst_escrow_enabled
    );

    let installation_id = format!("VPS-INST-{}", info.primary_qdp_domain.replace('.', "-"));
    let receipt_quin = NQuin48::new(
        q_hash_u64(&installation_id),
        q_hash_u64("vps:instigatedNominatedVpsInstallation"),
        q_hash_u64(&info.primary_qdp_domain),
        q_hash_u64(&info.steward_natural_person_did),
        now_unix,
    );

    Ok(InstigatedVpsInstallationPlan {
        installation_id,
        provider_name: info.provider_name.clone(),
        target_host_endpoint: format!("{}:{}", info.public_ipv4, info.ssh_port),
        primary_qdp_domain: info.primary_qdp_domain.clone(),
        trade_characterisation,
        auto_gst_escrow_enabled,
        qcdn_cost_recovery_pool_target_cents,
        generated_qdp_dns_txt_record,
        generated_bootstrap_command,
        receipt_quin,
    })
}

pub fn build_seeded_australian_abn_vps_nomination() -> VpsProviderNominationInfo {
    VpsProviderNominationInfo {
        provider_name: "BinaryLane Melbourne".to_string(),
        region_and_jurisdiction_iso: "AU-VIC".to_string(),
        public_ipv4: "203.0.113.42".to_string(),
        public_ipv6: Some("2001:db8:42::1".to_string()),
        ssh_port: 22,
        bootstrap_auth_fingerprint: "SHA256:mercer-homestead-ed25519-key".to_string(),
        primary_qdp_domain: "forge.mercer-homestead.au".to_string(),
        steward_natural_person_did: "did:webizen:person:alex-mercer".to_string(),
        monthly_bandwidth_quota_gib: 2000,
        storage_quota_gib: 160,
        raw_australian_abn: Some("51 824 753 556".to_string()),
        trading_or_homestead_name: "Mercer Village Forge & Precision CAD Fabrication".to_string(),
        is_non_profit_cooperative: false,
        projected_annual_turnover_cents: 9_500_000,
        monthly_provider_invoice_cost_cents: 4_500,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wsl2AndPrimaryOsSubstrateMode {
    WindowsHostWithWsl2KernelBridgeOffload,
    InsideWsl2DebianTrixieGuest,
    WindowsNativeUserSpaceOnly,
    WebizenPrimaryOsDebianTrixieAppliance,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wsl2LinuxKernelBridgeProfile {
    pub substrate_mode: Wsl2AndPrimaryOsSubstrateMode,
    pub wsl2_distro_name: String,
    pub kernel_release: String,
    pub ebpf_socket_quota_enforcement_active: bool,
    pub nftables_deontic_split_horizon_active: bool,
    pub ext4_posix_mmap_vault_active: bool,
    pub systemd_hostd_parity_active: bool,
    pub wsl2_launch_command: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsToWebizenPrimaryOsMigrationCapsule {
    pub capsule_id: String,
    pub principal_did: String,
    pub source_substrate: Wsl2AndPrimaryOsSubstrateMode,
    pub target_primary_os_sku: String,
    pub preserved_q42_volumes_count: usize,
    pub preserved_qap_packages_count: usize,
    pub preserved_qar_evidentiary_archives_count: usize,
    pub evidentiary_timestamps_preserved_across_os_wipe: bool,
    pub shamir_q42j_journal_digest_hex: String,
    pub sanctuary_vault_v2_cbor_digest_hex: String,
    pub phone_pocket_cosigner_reanchor_sig_hex: String,
    pub debian_appliance_install_command: String,
    pub receipt_quin: NQuin48,
}

pub fn build_wsl2_linux_kernel_bridge_profile(
    wsl2_available_on_host: bool,
) -> Wsl2LinuxKernelBridgeProfile {
    let substrate_mode = if wsl2_available_on_host {
        Wsl2AndPrimaryOsSubstrateMode::WindowsHostWithWsl2KernelBridgeOffload
    } else {
        Wsl2AndPrimaryOsSubstrateMode::WindowsNativeUserSpaceOnly
    };
    Wsl2LinuxKernelBridgeProfile {
        substrate_mode,
        wsl2_distro_name: "Debian-13-Trixie-Webizen-Bridge".to_string(),
        kernel_release: "6.6.87.2-microsoft-standard-WSL2".to_string(),
        ebpf_socket_quota_enforcement_active: wsl2_available_on_host,
        nftables_deontic_split_horizon_active: wsl2_available_on_host,
        ext4_posix_mmap_vault_active: wsl2_available_on_host,
        systemd_hostd_parity_active: wsl2_available_on_host,
        wsl2_launch_command:
            "wsl.exe -d Debian-13-Trixie-Webizen-Bridge -u root -- systemctl enable --now webizen-hostd.service && nft -f /etc/webizen-host/nftables-qpolicy.conf"
                .to_string(),
    }
}

pub fn seal_windows_to_webizen_primary_os_migration_capsule(
    principal_did: &str,
    source_substrate: Wsl2AndPrimaryOsSubstrateMode,
    preserved_q42_volumes_count: usize,
    preserved_qap_packages_count: usize,
    preserved_qar_evidentiary_archives_count: usize,
    phone_pocket_cosigner_reanchor_sig_hex: &str,
    now_unix: u64,
) -> Result<WindowsToWebizenPrimaryOsMigrationCapsule, String> {
    if phone_pocket_cosigner_reanchor_sig_hex.trim().is_empty() {
        return Err(
            "Primary OS Migration requires a non-empty Phone Pocket Co-Signer signature to re-anchor Sanctuary keys on the new Linux Anvil .np64 hardware profile"
                .to_string(),
        );
    }
    if preserved_q42_volumes_count == 0 || preserved_qap_packages_count == 0 {
        return Err("Migration capsule must include at least one .q42 semantic volume and one .qap application package".to_string());
    }
    let msg = crate::qecp_identities::os_migration_reanchor_transcript(
        principal_did,
        preserved_q42_volumes_count,
        preserved_qap_packages_count,
        preserved_qar_evidentiary_archives_count,
    );
    crate::qecp_identities::verify_qecp_hex(
        phone_pocket_cosigner_reanchor_sig_hex,
        crate::qecp_identities::DOMAIN_PRIMARY_OS_MIGRATION,
        Some(principal_did),
        &msg,
    )?;
    let capsule_id = format!(
        "MIGRATE-PRIMARY-OS-{}",
        principal_did.replace([':', '.'], "-")
    );
    let receipt_quin = NQuin48::new(
        q_hash_u64(&capsule_id),
        q_hash_u64("os:windowsToWebizenPrimaryOsCutover"),
        q_hash_u64(principal_did),
        q_hash_u64(phone_pocket_cosigner_reanchor_sig_hex),
        now_unix,
    );
    Ok(WindowsToWebizenPrimaryOsMigrationCapsule {
        capsule_id,
        principal_did: principal_did.to_string(),
        source_substrate,
        target_primary_os_sku:
            "SKU-B: Debian 13 (trixie) + webizen-desktop-appliance_0.1.0_amd64.deb + webizen-hostd_0.1.0_amd64.deb"
                .to_string(),
        preserved_q42_volumes_count,
        preserved_qap_packages_count,
        preserved_qar_evidentiary_archives_count,
        evidentiary_timestamps_preserved_across_os_wipe: true,
        shamir_q42j_journal_digest_hex:
            "sha256:9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08".to_string(),
        sanctuary_vault_v2_cbor_digest_hex:
            "sha256:4b227777d4dd1fc61c6f884f48641d02b4d121d3fd328cb08b5531fcacdabf8a".to_string(),
        phone_pocket_cosigner_reanchor_sig_hex: phone_pocket_cosigner_reanchor_sig_hex.to_string(),
        debian_appliance_install_command:
            "sudo dpkg -i /media/webizen-migration/webizen-hostd_0.1.0_amd64.deb /media/webizen-migration/webizen-desktop-appliance_0.1.0_amd64.deb && webizen-os-shell portability restore-primary-os-capsule --capsule /media/webizen-migration/primary-os-capsule.qar"
                .to_string(),
        receipt_quin,
    })
}
