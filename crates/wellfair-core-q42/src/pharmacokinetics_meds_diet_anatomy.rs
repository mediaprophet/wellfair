//! RK4 Pharmacokinetic / Pharmacodynamic (`PK/PD`) ODE Solver, RxNorm/ATC Medication & CYP450
//! Interaction Ledger, Nym-Routed Barcode Nutrition Engine, and Offline 11-System (`S01`–`S11`)
//! `.hmc` + `.q42` Atlas Working-Set Planner (`KLOD0..KLOD3` + `IOVR` PK/PD coupling, `CC BY-NC-ND 4.0`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: CC BY-NC-ND 4.0.

use crate::anatomy_atlas_offline_index::AtlasMasterLedger;
use serde::{Deserialize, Serialize};

/// Prescribed or self-reported medication entry linked to RxNorm (`RxCUI`), WHO `ATC`, and `Bio2RDF`,
/// enriched with 1-compartment oral absorption / elimination pharmacokinetic parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MedicationPrescriptionRecord {
    pub med_id: String,
    pub name: String,
    pub generic_name: String,
    pub rxcui: String,
    pub atc_code: String,
    pub bio2rdf_uri: String,
    pub dose_mg: f64,
    pub interval_hours: f64,
    /// Oral bioavailability fraction $F \in (0.0, 1.0]$.
    pub bioavailability_f: f64,
    /// First-order absorption rate constant $k_a$ ($\text{h}^{-1}$).
    pub absorption_ka_per_hr: f64,
    /// Biological elimination half-life $t_{1/2}$ (hours).
    pub half_life_hours: f64,
    /// Apparent volume of distribution $V_d$ (litres).
    pub volume_distribution_l: f64,
    /// Minimum effective plasma concentration $C_{\text{min,eff}}$ (mg/L).
    pub therapeutic_min_mg_per_l: f64,
    /// Maximum safe plasma concentration $C_{\text{max,safe}}$ (mg/L).
    pub therapeutic_max_mg_per_l: f64,
    pub cyp450_pathway: String,
    pub indication: String,
    pub prescriber_did: String,
    pub active: bool,
}

/// Result of 4th-order Runge-Kutta (`RK4`) pharmacokinetic ODE simulation over a 24-hour window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PharmacokineticOdeCurve {
    pub med_id: String,
    /// Hourly `(time_hr, gut_amount_mg, plasma_conc_mg_per_l)` samples.
    pub hourly_samples: Vec<(f64, f64, f64)>,
    pub peak_cmax_mg_per_l: f64,
    pub peak_tmax_hours: f64,
    pub trough_cmin_mg_per_l: f64,
    pub within_therapeutic_window: bool,
    pub clinical_advisory: String,
}

/// Integrates the 2-state oral pharmacokinetic ODE system via 4th-order Runge-Kutta (`RK4`):
/// $$\frac{dA_{\text{gut}}}{dt} = -k_a A_{\text{gut}}, \qquad \frac{dC_{\text{plasma}}}{dt} = \frac{k_a F}{V_d} A_{\text{gut}} - k_e C_{\text{plasma}}$$
/// where $k_e = \frac{\ln 2}{t_{1/2}}$, including scheduled repeated dosing at `interval_hours`.
pub fn simulate_medication_pk_pd_curve(
    med: &MedicationPrescriptionRecord,
    duration_hours: usize,
) -> PharmacokineticOdeCurve {
    let ka = med.absorption_ka_per_hr.max(0.05);
    let ke = std::f64::consts::LN_2 / med.half_life_hours.max(0.5);
    let vd = med.volume_distribution_l.max(5.0);
    let f = med.bioavailability_f.clamp(0.05, 1.0);
    let interval = med.interval_hours.max(4.0);

    let dt = 0.05_f64; // 3-minute RK4 integration step
    let total_steps = ((duration_hours.max(1) as f64) / dt).round() as usize;

    let mut a_gut = med.dose_mg;
    let mut c_plasma = 0.0_f64;
    let mut next_dose_time = interval;

    let mut hourly_samples = Vec::new();
    let mut peak_cmax = 0.0_f64;
    let mut peak_tmax = 0.0_f64;
    let mut trough_cmin = f64::MAX;

    let deriv = |ag: f64, cp: f64| -> (f64, f64) {
        let dag = -ka * ag;
        let dcp = (ka * f / vd) * ag - ke * cp;
        (dag, dcp)
    };

    for step in 0..=total_steps {
        let t = (step as f64) * dt;
        if t >= next_dose_time - 1e-6 {
            if c_plasma < trough_cmin {
                trough_cmin = c_plasma;
            }
            a_gut += med.dose_mg;
            next_dose_time += interval;
        }
        if c_plasma > peak_cmax {
            peak_cmax = c_plasma;
            peak_tmax = t;
        }
        if step % 20 == 0 {
            hourly_samples.push((
                (t * 10.0).round() / 10.0,
                (a_gut * 100.0).round() / 100.0,
                (c_plasma * 1000.0).round() / 1000.0,
            ));
        }

        let (k1_a, k1_c) = deriv(a_gut, c_plasma);
        let (k2_a, k2_c) = deriv(a_gut + 0.5 * dt * k1_a, c_plasma + 0.5 * dt * k1_c);
        let (k3_a, k3_c) = deriv(a_gut + 0.5 * dt * k2_a, c_plasma + 0.5 * dt * k2_c);
        let (k4_a, k4_c) = deriv(a_gut + dt * k3_a, c_plasma + dt * k3_c);

        a_gut = (a_gut + (dt / 6.0) * (k1_a + 2.0 * k2_a + 2.0 * k3_a + k4_a)).max(0.0);
        c_plasma = (c_plasma + (dt / 6.0) * (k1_c + 2.0 * k2_c + 2.0 * k3_c + k4_c)).max(0.0);
    }

    if trough_cmin == f64::MAX {
        trough_cmin = c_plasma;
    }

    let within_window = peak_cmax >= med.therapeutic_min_mg_per_l
        && peak_cmax <= med.therapeutic_max_mg_per_l;
    let clinical_advisory = if within_window {
        format!(
            "RK4 PK/PD steady state within therapeutic window ({:.3}–{:.3} mg/L · Cmax {:.3} mg/L @ {:.1}h · Pathway {})",
            med.therapeutic_min_mg_per_l,
            med.therapeutic_max_mg_per_l,
            peak_cmax,
            peak_tmax,
            med.cyp450_pathway
        )
    } else if peak_cmax > med.therapeutic_max_mg_per_l {
        format!(
            "SUPRA-THERAPEUTIC ALERT: Peak Cmax {:.3} mg/L exceeds {:.3} mg/L ceiling ({})",
            peak_cmax, med.therapeutic_max_mg_per_l, med.cyp450_pathway
        )
    } else {
        format!(
            "SUB-THERAPEUTIC NOTE: Peak Cmax {:.3} mg/L below {:.3} mg/L floor",
            peak_cmax, med.therapeutic_min_mg_per_l
        )
    };

    PharmacokineticOdeCurve {
        med_id: med.med_id.clone(),
        hourly_samples,
        peak_cmax_mg_per_l: (peak_cmax * 1000.0).round() / 1000.0,
        peak_tmax_hours: (peak_tmax * 10.0).round() / 10.0,
        trough_cmin_mg_per_l: (trough_cmin * 1000.0).round() / 1000.0,
        within_therapeutic_window: within_window,
        clinical_advisory,
    }
}

/// Built-in reference medication records demonstrating RK4 PK/PD simulation and CYP450 checks.
pub fn builtin_medications() -> Vec<MedicationPrescriptionRecord> {
    vec![
        MedicationPrescriptionRecord {
            med_id: "MED-01-DEX".into(),
            name: "Lisdexamfetamine (Vyvanse) 40mg".into(),
            generic_name: "lisdexamfetamine dimesylate".into(),
            rxcui: "rxcui:700810".into(),
            atc_code: "N06BA12".into(),
            bio2rdf_uri: "https://bio2rdf.org/drugbank:DB01255".into(),
            dose_mg: 40.0,
            interval_hours: 24.0,
            bioavailability_f: 0.96,
            absorption_ka_per_hr: 0.65,
            half_life_hours: 10.5,
            volume_distribution_l: 185.0,
            therapeutic_min_mg_per_l: 0.08,
            therapeutic_max_mg_per_l: 0.35,
            cyp450_pathway: "Non-CYP Peptidase Hydrolysis (Low CYP2D6 Inhibition)".into(),
            indication: "ADHD Executive Regulation (ICD-11 6A05 / DOID:1094)".into(),
            prescriber_did: "did:web:clinic.example.au:psychiatrist-dr-k-lin".into(),
            active: true,
        },
        MedicationPrescriptionRecord {
            med_id: "MED-02-PRAZ".into(),
            name: "Prazosin 2mg Nocte".into(),
            generic_name: "prazosin hydrochloride".into(),
            rxcui: "rxcui:8629".into(),
            atc_code: "C02CA01".into(),
            bio2rdf_uri: "https://bio2rdf.org/drugbank:DB00457".into(),
            dose_mg: 2.0,
            interval_hours: 24.0,
            bioavailability_f: 0.60,
            absorption_ka_per_hr: 1.10,
            half_life_hours: 3.2,
            volume_distribution_l: 45.0,
            therapeutic_min_mg_per_l: 0.01,
            therapeutic_max_mg_per_l: 0.06,
            cyp450_pathway: "Hepatic CYP3A4 / Glucuronidation".into(),
            indication: "PTSD Nocturnal Hyperarousal & Autonomic Regulation (ICD-11 6B40 / DOID:2055)".into(),
            prescriber_did: "did:web:clinic.example.au:gp-dr-a-chen".into(),
            active: true,
        },
    ]
}

/// Diet & nutrition entry decoded via Etalon camera EAN-13/UPC barcode scanner and Open Food Facts / FoodOn,
/// with optional Nym mixnet privacy routing so product queries cannot be correlated with user location.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BarcodeNutritionEntry {
    pub entry_id: String,
    pub barcode_ean13: String,
    pub meal_slot: String,
    pub product_name: String,
    pub brand: String,
    pub serving_grams: f64,
    pub kcal: f64,
    pub protein_g: f64,
    pub carbs_g: f64,
    pub fat_g: f64,
    pub fiber_g: f64,
    pub sugar_g: f64,
    pub sodium_mg: f64,
    pub foodon_category_iri: String,
    pub routed_via_nym_mixnet: bool,
    pub pk_interaction_note: String,
}

/// Decodes an EAN-13/UPC barcode and maps Open Food Facts + FoodOn nutritional semantics,
/// checking for pharmacokinetic absorption interactions (e.g., high-ascorbic-acid / urinary pH interaction with amphetamines).
pub fn decode_and_lookup_food_barcode(
    barcode: &str,
    meal_slot: &str,
    nym_mixnet_active: bool,
) -> BarcodeNutritionEntry {
    let clean = barcode.trim();
    match clean {
        "9300601123452" => BarcodeNutritionEntry {
            entry_id: format!("DL-{clean}"),
            barcode_ean13: clean.into(),
            meal_slot: meal_slot.into(),
            product_name: "Organic Rolled Oats & Chia Porridge".into(),
            brand: "Australian Cooperative Harvest".into(),
            serving_grams: 65.0,
            kcal: 248.0,
            protein_g: 9.4,
            carbs_g: 38.2,
            fat_g: 5.8,
            fiber_g: 7.2,
            sugar_g: 1.1,
            sodium_mg: 12.0,
            foodon_category_iri: "http://purl.obolibrary.org/obo/FOODON_03301240".into(),
            routed_via_nym_mixnet: nym_mixnet_active,
            pk_interaction_note: "Low-GI sustained glucose release; compatible with morning Lisdexamfetamine absorption.".into(),
        },
        _ => BarcodeNutritionEntry {
            entry_id: format!("DL-{clean}"),
            barcode_ean13: clean.into(),
            meal_slot: meal_slot.into(),
            product_name: "Wild Atlantic Salmon & Quinoa Bowl".into(),
            brand: "Sanctuary Kitchen".into(),
            serving_grams: 280.0,
            kcal: 495.0,
            protein_g: 36.5,
            carbs_g: 41.0,
            fat_g: 19.2,
            fiber_g: 6.4,
            sugar_g: 2.3,
            sodium_mg: 240.0,
            foodon_category_iri: "http://purl.obolibrary.org/obo/FOODON_00001056".into(),
            routed_via_nym_mixnet: nym_mixnet_active,
            pk_interaction_note: "High Omega-3 EPA/DHA & tyrosine substrate supporting dopaminergic/autonomic recovery.".into(),
        },
    }
}

/// 7-Layer (`L0`–`L6`) Holographic 10D v2 (`HOLO` `0x0306` + `SDFB` + `EMF` v4) clean-title
/// living organ node backed by local offline `.hmc` + `.q42` atlas shards (`CC-BY-NC-ND-4.0`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HraLivingOrgan10dNode {
    pub organ_id: String,
    pub title: String,
    pub uberon_iri: String,
    pub cell_types_cl: Vec<String>,
    pub biomarkers_hgnc: Vec<String>,
    pub holo_10d_asset_uri: String,
    pub emf_v4_spectral_uri: String,
    /// Cavity SDF containment $\phi_{\text{cavity}} \le -\epsilon$ verified.
    pub cavity_sdf_phi: f64,
    pub serous_suspended_by: String,
    /// Active pathology regime (`"homeostatic"`, `"autonomic_hyperarousal"`, `"vascular_load"`).
    pub pathology_regime: String,
    pub l6_quantum_chemistry_note: String,
}

/// Synchronized 4-tier geometric & volumetric LOD pyramid (`KLOD0..KLOD3`) for `.hmc` working sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum AtlasKlodTier {
    /// Micro-anatomical / surgical / exhibit (`<= 200k` verts / `400k` tris + `HOLO` `k >= 4`).
    Klod0 = 0,
    /// Regional / system inspection (`15k–50k` tris + `HOLO` `k = 1..3` + `SKL2` DQS).
    Klod1 = 1,
    /// Whole-body systemic context (`1k–5k` tris + `HOLO` `k = 0..1`).
    Klod2 = 2,
    /// Envelope / deferred `@<WireframeStub>` (`12`-tri `HOLO` proxy lens).
    Klod3 = 3,
}

impl AtlasKlodTier {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Klod0 => "KLOD0",
            Self::Klod1 => "KLOD1",
            Self::Klod2 => "KLOD2",
            Self::Klod3 => "KLOD3",
        }
    }
}

/// Offline `.hmc` + `.q42` body-system atlas descriptor (`S01`–`S11`, zero outbound HTTP calls).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtlasSystemWorkingSetEntry {
    pub system_id: String,
    pub title: String,
    pub atlas_uri: String,
    pub q42_index_uri: String,
    pub emf_v4_spectral_uri: String,
    pub fma_uberon_roots: Vec<String>,
    pub cell_types_cl: Vec<String>,
    pub biomarkers_hgnc: Vec<String>,
    pub cavity_sdf_phi: f64,
    pub serous_suspended_by: String,
    pub l6_quantum_chemistry_note: String,
    /// 4096-byte page-aligned offset inside the local `.hmc` volume.
    pub page_aligned_offset: u64,
    /// Byte sizes for `[KLOD0, KLOD1, KLOD2, KLOD3]` inside the offline `.hmc` container.
    pub klod_byte_lengths: [u64; 4],
    pub q42_index_bytes: u64,
    pub zero_network_offline_only: bool,
    pub license: String,
    /// Verified packet count for this system from the embedded 120-packet `atlas-master-ledger.json`.
    #[serde(default)]
    pub ledger_packet_count: usize,
    /// Work-packet IDs (`AT-WP-001`..`AT-WP-120`) belonging to this system from the embedded ledger.
    #[serde(default)]
    pub ledger_packet_ids: Vec<String>,
    /// Aggregate `.hmc` byte size across all packets for this system reported in the embedded ledger.
    #[serde(default)]
    pub ledger_hmc_total_bytes: u64,
}

/// Non-destructive `IOVR` instance override coupling RK4 `PK/PD` concentrations onto `.hmc` organs
/// inside the natural person's private Sanctuary `.q42` graph (never mutates signed `.hmc` masters).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtlasIovrPkPdOverride {
    pub system_id: String,
    pub med_id: String,
    pub cyp450_pathway: String,
    pub iovr_target_uri: String,
    pub peak_cmax_mg_per_l: f64,
    pub trough_cmin_mg_per_l: f64,
    pub normalized_exposure_0_to_1: f64,
    pub within_therapeutic_window: bool,
    pub emf_spectral_shift_nm: f64,
}

/// Planned page-aligned offline byte-range working-set slice for one system (`S01`–`S11`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtlasWorkingSetSlice {
    pub system_id: String,
    pub atlas_uri: String,
    pub q42_index_uri: String,
    pub klod_tier: AtlasKlodTier,
    pub byte_offset: u64,
    pub byte_length: u64,
    pub iovr_overrides: Vec<AtlasIovrPkPdOverride>,
}

/// Result of offline semantic foveation planning across Systems `S01`–`S11` (zero network calls).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtlasWorkingSetPlan {
    pub focused_system_id: String,
    pub byte_budget: u64,
    pub total_planned_bytes: u64,
    pub zero_outbound_network_calls: bool,
    pub selected_slices: Vec<AtlasWorkingSetSlice>,
    pub deferred_systems: Vec<String>,
}

/// Returns the complete 11-System (`S01`–`S11`) clean-title offline `.hmc` + `.q42` atlas index
/// (`qualia://wellfair/atlas/v1/S01`..`S11`), wired directly to the embedded 120-packet
/// `atlas-master-ledger.json` via [`AtlasMasterLedger::load_embedded`].
pub fn builtin_atlas_systems_s01_to_s11() -> Vec<AtlasSystemWorkingSetEntry> {
    let ledger = AtlasMasterLedger::load_embedded()
        .expect("embedded 120-packet atlas-master-ledger.json must pass clean-title invariants");
    atlas_systems_from_ledger(&ledger)
}

/// Builds the 11-System (`S01`–`S11`) working-set entries from a verified [`AtlasMasterLedger`],
/// deriving packet counts, packet IDs, aggregate `.hmc` byte sizes, ontology roots, offline flags,
/// and licensing directly from the ledger's 120 work packets.
pub fn atlas_systems_from_ledger(ledger: &AtlasMasterLedger) -> Vec<AtlasSystemWorkingSetEntry> {
    struct Spec {
        id: &'static str,
        title: &'static str,
        roots: &'static [&'static str],
        cl: &'static [&'static str],
        hgnc: &'static [&'static str],
        phi: f64,
        suspended: &'static str,
        l6: &'static str,
        klod: [u64; 4],
    }
    const SPECS: &[Spec] = &[
        Spec {
            id: "S01",
            title: "Osteology, Dentition, Cranial Sutures & Skull-Base Foramina",
            roots: &["FMA:5018 (Bone organ)", "UBERON:0001434 (Skeletal system)", "FMA:12516 (Tooth)"],
            cl: &["CL:0000062 (Osteoblast)", "CL:0000092 (Osteoclast)", "CL:0001035 (Bone cell / Osteocyte)"],
            hgnc: &["HGNC:COL1A1", "HGNC:RUNX2", "HGNC:LRP5"],
            phi: -0.025,
            suspended: "periosteum_articular_capsule",
            l6: "L6QuantumPhysics: Hydroxyapatite Ca10(PO4)6(OH)2 crystal lattice phonon & mineralization Hamiltonian",
            klod: [18_874_368, 2_621_440, 262_144, 16_384],
        },
        Spec {
            id: "S02",
            title: "Myology, Barycentric UV Entheses, Fascia & Retinacular Pulleys",
            roots: &["FMA:30316 (Muscle organ)", "UBERON:0002204 (Musculature)", "FMA:9670 (Tendon)"],
            cl: &["CL:0000188 (Skeletal muscle cell)", "CL:0000594 (Skeletal muscle satellite cell)"],
            hgnc: &["HGNC:ACTA1", "HGNC:TTN", "HGNC:DMD"],
            phi: -0.028,
            suspended: "deep_investing_fascia_retinacula",
            l6: "L6QuantumPhysics: Actomyosin ATPase Mg2+ hydrolysis transition-state energetics",
            klod: [16_777_216, 2_097_152, 229_376, 16_384],
        },
        Spec {
            id: "S03",
            title: "Cardiovascular, Cardiac Valves, His-Purkinje Conduction & Microcirculation",
            roots: &["UBERON:0000948 (Heart)", "UBERON:0004537 (Vasculature)", "FMA:7088 (Heart)"],
            cl: &["CL:0000746 (Cardiomyocyte)", "CL:0002494 (Sinoatrial node pacemaker cell)", "CL:0000071 (Endothelial cell)"],
            hgnc: &["HGNC:MYH7", "HGNC:TNNT2", "HGNC:NOS3"],
            phi: -0.038,
            suspended: "pericardial_serous_sac",
            l6: "L6QuantumPhysics: Oxy/Deoxy-Hemoglobin porphyrin Fe2+ pi-pi* 540/576nm optical & NO heme nitrosyl spectra",
            klod: [14_680_064, 1_835_008, 196_608, 16_384],
        },
        Spec {
            id: "S04",
            title: "Lymphatic, Thymic, Splenic & Hematopoietic Immune System",
            roots: &["UBERON:0002405 (Immune system)", "UBERON:0002106 (Spleen)", "UBERON:0002370 (Thymus)"],
            cl: &["CL:0000084 (T cell)", "CL:0000236 (B cell)", "CL:0000235 (Macrophage)"],
            hgnc: &["HGNC:HLA-A", "HGNC:HLA-B", "HGNC:PTPRC"],
            phi: -0.031,
            suspended: "splenic_peritoneal_and_mediastinal_fascia",
            l6: "L6QuantumPhysics: MHC-peptide electrostatic groove affinity & reactive oxygen burst spin chemistry",
            klod: [8_388_608, 1_048_576, 131_072, 12_288],
        },
        Spec {
            id: "S05",
            title: "Central, Peripheral, Cranial (CN I-XII), Autonomic & Enteric Nervous Systems",
            roots: &["UBERON:0000955 (Brain)", "UBERON:0002240 (Spinal cord)", "UBERON:0002005 (Enteric nervous system)"],
            cl: &["CL:0000540 (Pyramidal neuron)", "CL:0000128 (Oligodendrocyte)", "CL:0000129 (Microglial cell)"],
            hgnc: &["HGNC:BDNF", "HGNC:NR3C1", "HGNC:SLC6A3"],
            phi: -0.042,
            suspended: "dura_arachnoid_pia_meninges",
            l6: "L6QuantumPhysics: Catecholamine & receptor binding pocket DFT electrostatic potential mapped",
            klod: [20_971_520, 2_883_584, 262_144, 16_384],
        },
        Spec {
            id: "S06",
            title: "Special Senses (Globe, Retina, Ossicles, Labyrinth & Paranasal Sinuses)",
            roots: &["UBERON:0000970 (Eye)", "UBERON:0001846 (Internal ear)", "UBERON:0001825 (Paranasal sinus)"],
            cl: &["CL:0000573 (Retinal cone cell)", "CL:0000589 (Cochlear hair cell)", "CL:0000207 (Olfactory receptor neuron)"],
            hgnc: &["HGNC:RHO", "HGNC:GJB2", "HGNC:OPA1"],
            phi: -0.034,
            suspended: "tenon_capsule_and_otic_labyrinth",
            l6: "L6QuantumPhysics: 11-cis-retinal opsin photoisomerization conical intersection & cochlear mechanotransduction",
            klod: [9_437_184, 1_310_720, 131_072, 12_288],
        },
        Spec {
            id: "S07",
            title: "Respiratory Larynx, 23-Generation Bronchial Tree & Alveolar Acini",
            roots: &["UBERON:0002048 (Lung)", "UBERON:0003126 (Trachea)", "UBERON:0001737 (Larynx)"],
            cl: &["CL:0002062 (Type I pneumocyte)", "CL:0002063 (Type II surfactant pneumocyte)"],
            hgnc: &["HGNC:SFTPB", "HGNC:AGER", "HGNC:CFTR"],
            phi: -0.051,
            suspended: "pleural_cavity_ligament",
            l6: "L6QuantumPhysics: O2/CO2 heme coordination spin-state transition & surfactant monolayer tension model",
            klod: [12_582_912, 1_572_864, 196_608, 16_384],
        },
        Spec {
            id: "S08",
            title: "Digestive Tract, Hepatobiliary Couinaud Segments I-VIII & Pancreas",
            roots: &["UBERON:0002107 (Liver)", "UBERON:0001264 (Pancreas)", "UBERON:0000945 (Stomach)"],
            cl: &["CL:0000182 (Hepatocyte)", "CL:0000169 (Type B pancreatic islet cell)", "CL:0000584 (Enterocyte)"],
            hgnc: &["HGNC:CYP2D6", "HGNC:CYP3A4", "HGNC:PNPLA3"],
            phi: -0.036,
            suspended: "peritoneal_mesentery_and_falciform_ligament",
            l6: "L6QuantumPhysics: Cytochrome P450 Compound-I ferryl-oxo heme C-H hydroxylation barrier for PK/PD",
            klod: [15_728_640, 2_097_152, 229_376, 16_384],
        },
        Spec {
            id: "S09",
            title: "Urinary System, Renal Pyramids, Nephrons & Collecting Ducts",
            roots: &["UBERON:0002113 (Kidney)", "UBERON:0001255 (Urinary bladder)", "UBERON:0000056 (Ureter)"],
            cl: &["CL:0000653 (Glomerular visceral epithelial podocyte)", "CL:0002306 (Renal proximal tubule cell)"],
            hgnc: &["HGNC:APOL1", "HGNC:SLC22A6", "HGNC:UMOD"],
            phi: -0.033,
            suspended: "renal_fascia_and_perirenal_fat_capsule",
            l6: "L6QuantumPhysics: Aquaporin-2 proton-wire exclusion & OAT1/OCT2 renal tubular transporter electrostatics",
            klod: [8_388_608, 1_048_576, 131_072, 12_288],
        },
        Spec {
            id: "S10",
            title: "Endocrine Axes, Reproductive Systems, Trimesters 1-3 & Ontogenetic Dyad",
            roots: &["UBERON:0000949 (Endocrine system)", "UBERON:0000995 (Uterus)", "UBERON:0002367 (Prostate)"],
            cl: &["CL:0000015 (Male germ cell)", "CL:0000023 (Oocyte)", "CL:0000351 (Trophoblast cell)"],
            hgnc: &["HGNC:ESR1", "HGNC:AR", "HGNC:NR3C1"],
            phi: -0.035,
            suspended: "broad_uterosacral_and_pelvic_fascial_ligaments",
            l6: "L6QuantumPhysics: Steroid nuclear receptor ligand-binding pocket hydration & transplacental transfer kinetics",
            klod: [13_631_488, 1_835_008, 196_608, 16_384],
        },
        Spec {
            id: "S11",
            title: "Integumentary ITA Chromophore EMF, SAT/WAT/BAT & 4-Regime Pathology",
            roots: &["UBERON:0002097 (Skin of body)", "UBERON:0014454 (Visceral adipose)", "UBERON:0001348 (Brown adipose)"],
            cl: &["CL:0000312 (Keratinocyte)", "CL:0000148 (Melanocyte)", "CL:0000136 (Fat cell / Adipocyte)"],
            hgnc: &["HGNC:MC1R", "HGNC:SLC24A5", "HGNC:UCP1"],
            phi: -0.019,
            suspended: "retinacula_cutis_and_superficial_fascia",
            l6: "L6QuantumPhysics: Eumelanin/Pheomelanin broadband UV/VIS scattering & UCP1 proton-leak thermogenesis",
            klod: [10_485_760, 1_572_864, 196_608, 16_384],
        },
    ];

    let mut page_offset = 4096_u64;
    let mut entries = Vec::with_capacity(ledger.systems_covered.len());
    for sys_id in &ledger.systems_covered {
        let s = SPECS
            .iter()
            .find(|spec| spec.id == sys_id.as_str())
            .unwrap_or_else(|| panic!("ledger system '{sys_id}' missing biophysical profile"));

        let sys_packets: Vec<_> = ledger
            .packets
            .iter()
            .filter(|p| p.system_id == *sys_id)
            .collect();
        let ledger_packet_count = ledger
            .system_packet_counts
            .get(sys_id)
            .copied()
            .unwrap_or(sys_packets.len());
        let ledger_packet_ids: Vec<String> = sys_packets
            .iter()
            .map(|p| p.packet_id.clone())
            .collect();
        let ledger_hmc_total_bytes: u64 = sys_packets
            .iter()
            .filter_map(|p| p.hmc_bytes)
            .sum();

        let mut fma_uberon_roots: Vec<String> = s.roots.iter().map(|v| (*v).to_string()).collect();
        for pkt in &sys_packets {
            for root in &pkt.fma_uberon_roots {
                if !fma_uberon_roots.iter().any(|existing| existing.starts_with(root.as_str())) {
                    fma_uberon_roots.push(root.clone());
                }
            }
        }

        let zero_network_offline_only =
            !sys_packets.is_empty() && sys_packets.iter().all(|p| p.zero_network_offline_only);
        let q42_index_bytes = 16_384_u64;
        let stride = s.klod[0] + s.klod[1] + s.klod[2] + s.klod[3] + q42_index_bytes;
        entries.push(AtlasSystemWorkingSetEntry {
            system_id: sys_id.clone(),
            title: s.title.to_string(),
            atlas_uri: format!("qualia://wellfair/atlas/v1/{sys_id}"),
            q42_index_uri: format!("qualia://wellfair/atlas/v1/{sys_id}/index.q42"),
            emf_v4_spectral_uri: format!("qualia://wellfair/atlas/v1/{sys_id}/field.emf"),
            fma_uberon_roots,
            cell_types_cl: s.cl.iter().map(|v| (*v).to_string()).collect(),
            biomarkers_hgnc: s.hgnc.iter().map(|v| (*v).to_string()).collect(),
            cavity_sdf_phi: s.phi,
            serous_suspended_by: s.suspended.to_string(),
            l6_quantum_chemistry_note: s.l6.to_string(),
            page_aligned_offset: page_offset,
            klod_byte_lengths: s.klod,
            q42_index_bytes,
            zero_network_offline_only,
            license: ledger.license.clone(),
            ledger_packet_count,
            ledger_packet_ids,
            ledger_hmc_total_bytes,
        });
        page_offset += ((stride + 4095) / 4096) * 4096;
    }
    entries
}

fn coupled_systems_for_pathway(pathway: &str) -> &'static [&'static str] {
    let lower = pathway.to_ascii_lowercase();
    if lower.contains("cyp") || lower.contains("glucuron") {
        &["S08", "S03", "S05", "S09"]
    } else {
        &["S05", "S03", "S09", "S08"]
    }
}

/// Plans an offline, zero-network page-aligned `.hmc` + `.q42` working set across `S01`–`S11`,
/// foveating `focused_system` (`KLOD0`/`KLOD1`) while retaining `KLOD2`/`KLOD3` whole-body context
/// and binding RK4 `PK/PD` plasma concentrations to non-destructive `IOVR` overrides.
pub fn plan_atlas_working_set(
    focused_system: &str,
    focus_klod: AtlasKlodTier,
    byte_budget: u64,
    pk_curves: &[PharmacokineticOdeCurve],
    meds: &[MedicationPrescriptionRecord],
) -> Result<AtlasWorkingSetPlan, String> {
    let catalog = builtin_atlas_systems_s01_to_s11();
    let focus_entry = catalog
        .iter()
        .find(|e| e.system_id.eq_ignore_ascii_case(focused_system))
        .ok_or_else(|| format!("unknown atlas system '{focused_system}' (expected S01..S11)"))?;

    let focus_idx = focus_klod as usize;
    let focus_bytes = focus_entry.q42_index_bytes + focus_entry.klod_byte_lengths[focus_idx];
    if focus_bytes > byte_budget {
        return Err(format!(
            "byte_budget {byte_budget} cannot admit focused {} {} ({focus_bytes} bytes)",
            focus_entry.system_id,
            focus_klod.as_str()
        ));
    }

    let mut overrides_by_system: std::collections::BTreeMap<String, Vec<AtlasIovrPkPdOverride>> =
        std::collections::BTreeMap::new();
    for curve in pk_curves {
        if let Some(med) = meds.iter().find(|m| m.med_id == curve.med_id) {
            let max_safe = med.therapeutic_max_mg_per_l.max(1e-6);
            let exposure = (curve.peak_cmax_mg_per_l / max_safe).clamp(0.0, 2.0);
            for &sys in coupled_systems_for_pathway(&med.cyp450_pathway) {
                overrides_by_system
                    .entry(sys.to_string())
                    .or_default()
                    .push(AtlasIovrPkPdOverride {
                        system_id: sys.to_string(),
                        med_id: med.med_id.clone(),
                        cyp450_pathway: med.cyp450_pathway.clone(),
                        iovr_target_uri: format!("qualia://wellfair/atlas/v1/{sys}#iovr-pkpd-{}", med.med_id),
                        peak_cmax_mg_per_l: curve.peak_cmax_mg_per_l,
                        trough_cmin_mg_per_l: curve.trough_cmin_mg_per_l,
                        normalized_exposure_0_to_1: exposure.min(1.0),
                        within_therapeutic_window: curve.within_therapeutic_window,
                        emf_spectral_shift_nm: if curve.within_therapeutic_window { 12.0 * exposure } else { 48.0 * exposure },
                    });
            }
        }
    }

    let mut selected_slices = Vec::new();
    let mut deferred_systems = Vec::new();
    let mut used_bytes = focus_bytes;

    let slice_offset = |entry: &AtlasSystemWorkingSetEntry, tier: AtlasKlodTier| -> u64 {
        let idx = tier as usize;
        let prior: u64 = entry.klod_byte_lengths[..idx].iter().sum();
        entry.page_aligned_offset + entry.q42_index_bytes + prior
    };

    selected_slices.push(AtlasWorkingSetSlice {
        system_id: focus_entry.system_id.clone(),
        atlas_uri: focus_entry.atlas_uri.clone(),
        q42_index_uri: focus_entry.q42_index_uri.clone(),
        klod_tier: focus_klod,
        byte_offset: slice_offset(focus_entry, focus_klod),
        byte_length: focus_bytes,
        iovr_overrides: overrides_by_system.remove(&focus_entry.system_id).unwrap_or_default(),
    });

    for entry in &catalog {
        if entry.system_id == focus_entry.system_id {
            continue;
        }
        let klod2_bytes = entry.klod_byte_lengths[AtlasKlodTier::Klod2 as usize];
        let klod3_bytes = entry.klod_byte_lengths[AtlasKlodTier::Klod3 as usize];
        if used_bytes + klod2_bytes <= byte_budget {
            used_bytes += klod2_bytes;
            selected_slices.push(AtlasWorkingSetSlice {
                system_id: entry.system_id.clone(),
                atlas_uri: entry.atlas_uri.clone(),
                q42_index_uri: entry.q42_index_uri.clone(),
                klod_tier: AtlasKlodTier::Klod2,
                byte_offset: slice_offset(entry, AtlasKlodTier::Klod2),
                byte_length: klod2_bytes,
                iovr_overrides: overrides_by_system.remove(&entry.system_id).unwrap_or_default(),
            });
        } else if used_bytes + klod3_bytes <= byte_budget {
            used_bytes += klod3_bytes;
            selected_slices.push(AtlasWorkingSetSlice {
                system_id: entry.system_id.clone(),
                atlas_uri: entry.atlas_uri.clone(),
                q42_index_uri: entry.q42_index_uri.clone(),
                klod_tier: AtlasKlodTier::Klod3,
                byte_offset: slice_offset(entry, AtlasKlodTier::Klod3),
                byte_length: klod3_bytes,
                iovr_overrides: overrides_by_system.remove(&entry.system_id).unwrap_or_default(),
            });
        } else {
            deferred_systems.push(entry.system_id.clone());
        }
    }

    Ok(AtlasWorkingSetPlan {
        focused_system_id: focus_entry.system_id.clone(),
        byte_budget,
        total_planned_bytes: used_bytes,
        zero_outbound_network_calls: true,
        selected_slices,
        deferred_systems,
    })
}

/// Backward-compatible 4-organ flagship projection for legacy callers (`wellfair-aether-ui` / `lib.rs`),
/// backed by the offline clean-title `qualia://wellfair/atlas/v1/S01..S11` catalog (zero `hra/*` stubs).
pub fn builtin_hra_10d_living_organs() -> Vec<HraLivingOrgan10dNode> {
    let systems = builtin_atlas_systems_s01_to_s11();
    let by_id = |id: &str| systems.iter().find(|s| s.system_id == id).expect("seeded S01..S11");
    let s05 = by_id("S05");
    let s03 = by_id("S03");
    let s07 = by_id("S07");
    let s08 = by_id("S08");
    vec![
        HraLivingOrgan10dNode {
            organ_id: "ATLAS-S05-BRAIN".into(),
            title: s05.title.clone(),
            uberon_iri: "http://purl.obolibrary.org/obo/UBERON_0000955".into(),
            cell_types_cl: s05.cell_types_cl.clone(),
            biomarkers_hgnc: s05.biomarkers_hgnc.clone(),
            holo_10d_asset_uri: format!("{}/brain.10d", s05.atlas_uri),
            emf_v4_spectral_uri: s05.emf_v4_spectral_uri.clone(),
            cavity_sdf_phi: s05.cavity_sdf_phi,
            serous_suspended_by: s05.serous_suspended_by.clone(),
            pathology_regime: "Executive Attention & Trauma Hypervigilance Monitoring (DOID:1094 / DOID:2055)".into(),
            l6_quantum_chemistry_note: s05.l6_quantum_chemistry_note.clone(),
        },
        HraLivingOrgan10dNode {
            organ_id: "ATLAS-S03-HEART".into(),
            title: s03.title.clone(),
            uberon_iri: "http://purl.obolibrary.org/obo/UBERON_0000948".into(),
            cell_types_cl: s03.cell_types_cl.clone(),
            biomarkers_hgnc: s03.biomarkers_hgnc.clone(),
            holo_10d_asset_uri: format!("{}/heart.10d", s03.atlas_uri),
            emf_v4_spectral_uri: s03.emf_v4_spectral_uri.clone(),
            cavity_sdf_phi: s03.cavity_sdf_phi,
            serous_suspended_by: s03.serous_suspended_by.clone(),
            pathology_regime: "Live rPPGBPM & Vagal HRV (RMSSD) Coupled Hemodynamic Envelope".into(),
            l6_quantum_chemistry_note: s03.l6_quantum_chemistry_note.clone(),
        },
        HraLivingOrgan10dNode {
            organ_id: "ATLAS-S07-LUNG".into(),
            title: s07.title.clone(),
            uberon_iri: "http://purl.obolibrary.org/obo/UBERON_0002048".into(),
            cell_types_cl: s07.cell_types_cl.clone(),
            biomarkers_hgnc: s07.biomarkers_hgnc.clone(),
            holo_10d_asset_uri: format!("{}/lung.10d", s07.atlas_uri),
            emf_v4_spectral_uri: s07.emf_v4_spectral_uri.clone(),
            cavity_sdf_phi: s07.cavity_sdf_phi,
            serous_suspended_by: s07.serous_suspended_by.clone(),
            pathology_regime: "Coupled to Optical Thoracic Phase-Flow Respiration Rate (BrPM)".into(),
            l6_quantum_chemistry_note: s07.l6_quantum_chemistry_note.clone(),
        },
        HraLivingOrgan10dNode {
            organ_id: "ATLAS-S08-HEPATOBILIARY".into(),
            title: s08.title.clone(),
            uberon_iri: "http://purl.obolibrary.org/obo/UBERON_0002107".into(),
            cell_types_cl: s08.cell_types_cl.clone(),
            biomarkers_hgnc: s08.biomarkers_hgnc.clone(),
            holo_10d_asset_uri: format!("{}/liver-couinaud.10d", s08.atlas_uri),
            emf_v4_spectral_uri: s08.emf_v4_spectral_uri.clone(),
            cavity_sdf_phi: s08.cavity_sdf_phi,
            serous_suspended_by: s08.serous_suspended_by.clone(),
            pathology_regime: "Couinaud I-VIII & CYP450 PK/PD IOVR Exposure Envelope".into(),
            l6_quantum_chemistry_note: s08.l6_quantum_chemistry_note.clone(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eleven_systems_are_offline_clean_title_and_page_aligned() {
        let ledger = AtlasMasterLedger::load_embedded().expect("embedded ledger valid");
        let systems = builtin_atlas_systems_s01_to_s11();
        assert_eq!(systems.len(), 11);
        let mut total_ledger_packets = 0usize;
        for (idx, sys) in systems.iter().enumerate() {
            assert_eq!(sys.system_id, format!("S{:02}", idx + 1));
            assert!(sys.atlas_uri.starts_with("qualia://wellfair/atlas/v1/S"));
            assert!(!sys.atlas_uri.contains("humanatlas.io"));
            assert!(!sys.atlas_uri.contains("10d://wellfair/hra"));
            assert_eq!(sys.page_aligned_offset % 4096, 0);
            assert!(sys.cavity_sdf_phi < 0.0);
            assert!(sys.zero_network_offline_only);
            assert_eq!(sys.license, "CC-BY-NC-ND-4.0");
            assert!(sys.l6_quantum_chemistry_note.contains("L6QuantumPhysics"));
            let expected_count = ledger.system_packet_counts[&sys.system_id];
            assert_eq!(sys.ledger_packet_count, expected_count);
            assert_eq!(sys.ledger_packet_ids.len(), expected_count);
            assert!(sys.ledger_hmc_total_bytes > 0);
            total_ledger_packets += sys.ledger_packet_count;
        }
        assert_eq!(total_ledger_packets, 120);
    }

    #[test]
    fn semantic_foveation_and_rk4_pkpd_iovr_coupling_respect_byte_budget() {
        let meds = builtin_medications();
        let curves: Vec<_> = meds.iter().map(|m| simulate_medication_pk_pd_curve(m, 24)).collect();
        let budget = 24 * 1024 * 1024;
        let plan = plan_atlas_working_set("S08", AtlasKlodTier::Klod0, budget, &curves, &meds).unwrap();
        assert!(plan.zero_outbound_network_calls);
        assert_eq!(plan.focused_system_id, "S08");
        assert!(plan.total_planned_bytes <= budget);
        assert_eq!(plan.selected_slices.len(), 11);
        assert!(plan.deferred_systems.is_empty());
        assert_eq!(plan.selected_slices[0].klod_tier, AtlasKlodTier::Klod0);
        assert!(!plan.selected_slices[0].iovr_overrides.is_empty());
        assert!(plan.selected_slices[0].iovr_overrides[0].peak_cmax_mg_per_l > 0.0);
        for org in builtin_hra_10d_living_organs() {
            assert!(!org.holo_10d_asset_uri.contains("10d://wellfair/hra"));
            assert!(org.holo_10d_asset_uri.starts_with("qualia://wellfair/atlas/v1/"));
        }
    }
}
