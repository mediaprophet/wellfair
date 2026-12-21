// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Native Aether RSX Additive Belonging & Kinship Vault Panel (`qctx:HumanBelongingContinuum`),
//! Four-Way `EIS` Firewall, Non-Extractive `qqualia:*`, and `qtool:PurposeLimitationCharter`.
//!
//! Strictly omits all racial checkboxes and blood-quantum fraction fields.

use crate::fiduciary_views::hospitality_state::WellfairHospitalityState;
use aether::prelude::*;
use wellfair_core_q42::fiduciary::{
    build_seeded_belonging_continuum, build_seeded_enumerated_identity_state,
    build_seeded_relational_qualia_contexts, build_seeded_service_correspondence,
    build_seeded_supportive_instrument, validate_service_correspondence,
    validate_supportive_instrument, AncestralBioregionalLineage, BelongingFacetKind,
};

const PANEL_CARD: &str =
    "background:#0f172a;border:1px solid #1e293b;border-radius:8px;padding:12px;display:grid;gap:8px;";
const ITEM_BOX: &str =
    "background:#131c2e;border:1px solid #1e293b;border-radius:6px;padding:10px;display:grid;gap:4px;";
const PILL_OK: &str =
    "background:#064e3b;color:#34d399;border:1px solid #059669;border-radius:4px;padding:2px 7px;font-size:10px;font-family:monospace;";
const PILL_INFO: &str =
    "background:#1e293b;color:#38bdf8;border:1px solid #334155;border-radius:4px;padding:2px 7px;font-size:10px;font-family:monospace;";

/// Additive Belonging & Kinship Vault panel with zero racial checkboxes or blood-quantum fields.
#[component]
pub fn BelongingAndFiduciaryVaultPanel(
    hospitality: Signal<WellfairHospitalityState>,
) -> Element {
    let mut vault = use_signal(build_seeded_belonging_continuum);
    let mut new_bioregion = use_signal(String::new);
    let mut new_heritage = use_signal(String::new);
    let mut status_note = use_signal(String::new);

    let current_vault = vault();
    let current_hosp = hospitality();
    let eis = build_seeded_enumerated_identity_state();
    let eis_ok = eis.validate_four_way_firewall().is_ok();
    let qualia_contexts = build_seeded_relational_qualia_contexts();
    let supportive_tool = build_seeded_supportive_instrument();
    let correspondence = build_seeded_service_correspondence();
    let tool_ok = validate_supportive_instrument(&supportive_tool).is_ok();
    let corr_ok = validate_service_correspondence(&correspondence).is_ok();

    rsx! {
        div { style: "display:grid;gap:14px;",
            // 1. Additive qctx:HumanBelongingContinuum Vault
            div { style: PANEL_CARD,
                div { style: "display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:8px;",
                    div {
                        strong { style: "color:#38bdf8;font-size:14px;",
                            "Additive Human Belonging & Kinship Vault (qctx:HumanBelongingContinuum)"
                        }
                        div { style: "color:#94a3b8;font-size:11px;",
                            "Principal: {current_vault.display_name} ({current_vault.natural_person_did}) · Fiduciary Steward: {current_vault.stewarded_by_fiduciary_uri} · Active Lens: {current_hosp.active_lens.label()}"
                        }
                    }
                    span { style: PILL_OK,
                        "5/5 Additive Facets · Zero Racial Checkboxes · Zero Blood-Quantum Fields"
                    }
                }

                // Interactive additive lineage entry (no checkboxes, no fractions)
                div { style: "display:flex;gap:8px;flex-wrap:wrap;align-items:center;",
                    input {
                        r#type: "text",
                        placeholder: "Additive bioregion (e.g. Gippsland Lakes)",
                        style: "flex:1;min-width:180px;background:#131c2e;border:1px solid #334155;color:#e2e8f0;border-radius:4px;padding:6px 10px;font-size:12px;",
                        value: "{new_bioregion}",
                        oninput: move |e| new_bioregion.set(e.value()),
                    }
                    input {
                        r#type: "text",
                        placeholder: "Cultural heritage or stewardship note",
                        style: "flex:1;min-width:180px;background:#131c2e;border:1px solid #334155;color:#e2e8f0;border-radius:4px;padding:6px 10px;font-size:12px;",
                        value: "{new_heritage}",
                        oninput: move |e| new_heritage.set(e.value()),
                    }
                    button {
                        r#type: "button",
                        style: "background:#059669;color:#ffffff;border:none;border-radius:5px;padding:6px 12px;font-size:12px;font-weight:700;cursor:pointer;",
                        onclick: move |_| {
                            let bio = new_bioregion().trim().to_string();
                            let her = new_heritage().trim().to_string();
                            if !bio.is_empty() && !her.is_empty() {
                                let mut next = vault();
                                let idx = next.ancestral_bioregional_lineages.len() + 1;
                                next.ancestral_bioregional_lineages.push(AncestralBioregionalLineage {
                                    lineage_uri: format!("urn:qctx:lineage:additive-{idx}"),
                                    bioregion_label: bio,
                                    cultural_heritage_label: her,
                                    characterized_place_uri: None,
                                });
                                vault.set(next);
                                new_bioregion.set(String::new());
                                new_heritage.set(String::new());
                                status_note.set("Added additive lineage entry under fiduciary custody.".into());
                            }
                        },
                        "Add Additive Lineage"
                    }
                }
                if !status_note().is_empty() {
                    div { style: "color:#34d399;font-size:11px;font-family:monospace;", "{status_note}" }
                }

                // All 5 additive facets rendered non-exclusively
                div { style: "display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:10px;",
                    div { style: ITEM_BOX,
                        strong { style: "color:#38bdf8;font-size:12px;", "1. {BelongingFacetKind::AncestralBioregionalLineage.label()}" }
                        for item in current_vault.ancestral_bioregional_lineages.iter() {
                            div { key: "{item.lineage_uri}", style: "color:#e2e8f0;font-size:11px;",
                                "• {item.bioregion_label} — {item.cultural_heritage_label}"
                            }
                        }
                    }
                    div { style: ITEM_BOX,
                        strong { style: "color:#38bdf8;font-size:12px;", "2. {BelongingFacetKind::CustodialKnowledgeStewardship.label()}" }
                        for item in current_vault.custodial_knowledge_stewardships.iter() {
                            div { key: "{item.stewardship_uri}", style: "color:#e2e8f0;font-size:11px;",
                                "• {item.tradition_or_praxis} ({item.provenance_q42_did})"
                            }
                        }
                    }
                    div { style: ITEM_BOX,
                        strong { style: "color:#38bdf8;font-size:12px;", "3. {BelongingFacetKind::NatalAndLivedBelonging.label()}" }
                        for item in current_vault.natal_and_lived_belongings.iter() {
                            div { key: "{item.place_uri}", style: "color:#e2e8f0;font-size:11px;",
                                "• {item.characterized_place_label} ({item.lived_period_label}) — {item.community_role}"
                            }
                        }
                    }
                    div { style: ITEM_BOX,
                        strong { style: "color:#38bdf8;font-size:12px;", "4. {BelongingFacetKind::KinshipOfLoveAndNurture.label()}" }
                        for item in current_vault.kinships_of_love_and_nurture.iter() {
                            div { key: "{item.kinship_uri}", style: "color:#e2e8f0;font-size:11px;",
                                "• {item.relation_label} · Undivided Heritages: {item.undivided_cultural_heritages.join(\", \")}"
                            }
                        }
                    }
                    div { style: ITEM_BOX,
                        strong { style: "color:#38bdf8;font-size:12px;", "5. {BelongingFacetKind::DevelopmentalNurtureWeave.label()}" }
                        for item in current_vault.developmental_nurture_weaves.iter() {
                            div { key: "{item.weave_uri}", style: "color:#e2e8f0;font-size:11px;",
                                "• {item.developmental_epoch} · Mentors: {item.formative_mentors_or_elders.join(\", \")}"
                            }
                        }
                    }
                }
            }

            // 2. Four-Way EIS Firewall, Non-Extractive qqualia:* & Supportive qtool:* Guardrails
            div { style: PANEL_CARD,
                strong { style: "color:#38bdf8;font-size:14px;",
                    "Four-Way EIS Firewall, Non-Extractive qqualia:* & Supportive qtool:* Guardrails"
                }
                div { style: "display:grid;grid-template-columns:repeat(auto-fit,minmax(260px,1fr));gap:10px;",
                    div { style: ITEM_BOX,
                        strong { style: "color:#34d399;font-size:12px;", "EIS Four-Way Identity Firewall" }
                        div { style: "color:#cbd5e1;font-size:11px;",
                            "Crypto Instruments: {eis.crypto_identifiers.len()} (>= 2) · Datasets: {eis.entity_centric_datasets.len()} (>= 1) · Commercial Platform Owner: None"
                        }
                        span { style: PILL_OK, "Firewall Verified: {eis_ok} (Zero owl:Thing · Zero owl:sameAs)" }
                    }
                    div { style: ITEM_BOX,
                        strong { style: "color:#a78bfa;font-size:12px;", "Non-Extractive qqualia:* Contexts ({qualia_contexts.len()})" }
                        for ctx in qualia_contexts.iter() {
                            div { key: "{ctx.context_id}", style: "color:#cbd5e1;font-size:11px;",
                                "• {ctx.scope.label()}: {ctx.descriptive_summary}"
                            }
                        }
                        span { style: PILL_OK, "extractsBehavioralScoreFromQualia: BLOCKED (Fail-Closed)" }
                    }
                    div { style: ITEM_BOX,
                        strong { style: "color:#fbbf24;font-size:12px;", "Supportive qtool:* & PurposeLimitationCharter" }
                        div { style: "color:#cbd5e1;font-size:11px;",
                            "Posture: {supportive_tool.interaction_posture.as_n3_literal()} · Human Discretion: {supportive_tool.preserves_human_discretion} · Disclosed Involvement: {correspondence.disclosed_agent_involvement}"
                        }
                        span { style: PILL_INFO, "Tool Guardrail: {tool_ok} · Correspondence Charter: {corr_ok}" }
                    }
                }
            }
        }
    }
}
