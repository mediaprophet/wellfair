// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Native Aether RSX `serene-hospitality-default` toggle and 1-click Page/Map/Spatial Lens bar.

use crate::fiduciary_views::hospitality_state::WellfairHospitalityState;
use aether::hospitality_lens::PresentationLensKind;
use aether::prelude::*;

/// Compact, calm navigation bar for toggling `serene-hospitality-default` and switching
/// between **Page Lens**, **Map Lens**, and **Spatial Lens** in one click.
#[component]
pub fn SereneHospitalityLensBar(mut state: Signal<WellfairHospitalityState>) -> Element {
    let current = state();
    let ordered_lenses = [
        PresentationLensKind::PageLens,
        PresentationLensKind::MapLens,
        PresentationLensKind::SpatialLens,
    ];

    rsx! {
        section {
            class: "wellfair-serene-hospitality-lens-bar",
            "data-active-lens": "{current.active_lens.id()}",
            "data-sensory-safety-mode": "{current.sensory_safety_mode.n3_id()}",
            "data-harding-max-hz": "{current.tokens.harding_flash_hz_max}",
            style: "background:#0b1222;border-bottom:1px solid #1e293b;padding:8px 14px;display:flex;justify-content:space-between;align-items:center;flex-wrap:wrap;gap:10px;",
            div { style: "display:flex;align-items:center;gap:8px;flex-wrap:wrap;",
                button {
                    r#type: "button",
                    "aria-pressed": "{current.serene_hospitality_enabled}",
                    style: if current.serene_hospitality_enabled {
                        "background:#064e3b;color:#34d399;border:1px solid #059669;border-radius:6px;padding:5px 10px;font-size:11px;font-weight:700;cursor:pointer;"
                    } else {
                        "background:#1e293b;color:#cbd5e1;border:1px solid #475569;border-radius:6px;padding:5px 10px;font-size:11px;font-weight:600;cursor:pointer;"
                    },
                    onclick: move |_| {
                        let mut next = state();
                        next.toggle_serene_hospitality();
                        state.set(next);
                    },
                    if current.serene_hospitality_enabled {
                        "serene-hospitality-default: ON (Harding <= 2.5 Hz · Zero Dark Patterns)"
                    } else {
                        "serene-hospitality-default: OFF (Research Full Telemetry · Harding <= 2.5 Hz)"
                    }
                }
                span {
                    style: "color:#94a3b8;font-size:11px;font-family:monospace;",
                    "Mode: {current.sensory_safety_mode.n3_id()} · Contrast >= {current.tokens.min_contrast_ratio:.1}:1"
                }
            }

            nav {
                role: "tablist",
                "aria-label": "1-Click Presentation Lens Switcher",
                style: "display:flex;align-items:center;gap:6px;flex-wrap:wrap;",
                for lens in ordered_lenses {
                    button {
                        key: "{lens.id()}",
                        r#type: "button",
                        role: "tab",
                        "aria-selected": "{current.active_lens == lens}",
                        style: if current.active_lens == lens {
                            "background:#38bdf8;color:#090d16;border:none;border-radius:6px;padding:5px 10px;font-size:11px;font-weight:700;cursor:pointer;"
                        } else {
                            "background:#111827;color:#cbd5e1;border:1px solid #334155;border-radius:6px;padding:5px 10px;font-size:11px;cursor:pointer;"
                        },
                        onclick: move |_| {
                            let mut next = state();
                            next.select_lens(lens);
                            state.set(next);
                        },
                        "{lens.label()}"
                    }
                }
                span {
                    style: "background:#111827;color:#38bdf8;border:1px solid #334155;border-radius:4px;padding:3px 7px;font-size:10px;font-family:monospace;",
                    "Active IRI: {current.active_lens.ontology_iri()}"
                }
            }
        }
    }
}
