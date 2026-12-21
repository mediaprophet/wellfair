// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! Serene Hospitality & Multi-Lens state model aligned with `aether::hospitality_lens`.

use aether::hospitality_lens::{
    AssistiveMicroLensScale, HospitalityLensError, PresentationLensKind, SereneHospitalityTokens,
    SERENE_HOSPITALITY_DEFAULT_ID,
};

/// Approved `qdb:sensorySafetyMode` profiles from v1.9 SHACL `qdb:SpatialLensAccessibilityShape`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SensorySafetyMode {
    #[default]
    SereneHospitalityDefault,
    GentleContemplative,
    IntergenerationalHighClarity,
    ResearchFullTelemetry,
}

impl SensorySafetyMode {
    pub const ALL: [Self; 4] = [
        Self::SereneHospitalityDefault,
        Self::GentleContemplative,
        Self::IntergenerationalHighClarity,
        Self::ResearchFullTelemetry,
    ];

    pub const fn n3_id(self) -> &'static str {
        match self {
            Self::SereneHospitalityDefault => SERENE_HOSPITALITY_DEFAULT_ID,
            Self::GentleContemplative => "gentle-contemplative",
            Self::IntergenerationalHighClarity => "intergenerational-high-clarity",
            Self::ResearchFullTelemetry => "research-full-telemetry",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SereneHospitalityDefault => "Serene Hospitality Default",
            Self::GentleContemplative => "Gentle Contemplative",
            Self::IntergenerationalHighClarity => "Intergenerational High Clarity",
            Self::ResearchFullTelemetry => "Research Full Telemetry",
        }
    }
}

/// Host UI state for `serene-hospitality-default` toggle and 1-click Page/Map/Spatial Lens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WellfairHospitalityState {
    pub active_lens: PresentationLensKind,
    pub serene_hospitality_enabled: bool,
    pub sensory_safety_mode: SensorySafetyMode,
    pub tokens: SereneHospitalityTokens,
    pub micro_scale: AssistiveMicroLensScale,
    pub epistemic_provenance_overlay: bool,
    pub user_controlled_time_scrubbing: bool,
    pub transition_count: u64,
}

impl Default for WellfairHospitalityState {
    fn default() -> Self {
        Self::serene_default()
    }
}

impl WellfairHospitalityState {
    /// Initializes WellFair in `serene-hospitality-default` on `PageLens`.
    pub fn serene_default() -> Self {
        Self {
            active_lens: PresentationLensKind::PageLens,
            serene_hospitality_enabled: true,
            sensory_safety_mode: SensorySafetyMode::SereneHospitalityDefault,
            tokens: SereneHospitalityTokens::serene_default(),
            micro_scale: AssistiveMicroLensScale::default(),
            epistemic_provenance_overlay: true,
            user_controlled_time_scrubbing: true,
            transition_count: 0,
        }
    }

    /// Validates hospitality invariants (Harding `< 3.0 Hz`, zero dark-pattern popups, contrast).
    pub fn validate(&self) -> Result<(), HospitalityLensError> {
        self.tokens.validate()
    }

    /// Toggles `serene-hospitality-default` on/off while preserving Harding safety invariants.
    pub fn toggle_serene_hospitality(&mut self) {
        self.serene_hospitality_enabled = !self.serene_hospitality_enabled;
        if self.serene_hospitality_enabled {
            self.sensory_safety_mode = SensorySafetyMode::SereneHospitalityDefault;
            self.tokens = SereneHospitalityTokens::serene_default();
        } else {
            self.sensory_safety_mode = SensorySafetyMode::ResearchFullTelemetry;
            let mut expanded = SereneHospitalityTokens::serene_default();
            expanded.min_contrast_ratio = 4.8;
            self.tokens = expanded;
        }
        self.transition_count = self.transition_count.saturating_add(1);
    }

    /// 1-click transition to any v1.9 presentation lens (`PageLens`, `MapLens`, `SpatialLens`).
    pub fn select_lens(&mut self, lens: PresentationLensKind) {
        if self.active_lens != lens {
            self.active_lens = lens;
            self.transition_count = self.transition_count.saturating_add(1);
        }
        if lens == PresentationLensKind::SpatialLens {
            self.user_controlled_time_scrubbing = true;
            self.epistemic_provenance_overlay = true;
        }
    }

    pub fn switch_to_page_lens(&mut self) {
        self.select_lens(PresentationLensKind::PageLens);
    }

    pub fn switch_to_map_lens(&mut self) {
        self.select_lens(PresentationLensKind::MapLens);
    }

    pub fn switch_to_spatial_lens(&mut self) {
        self.select_lens(PresentationLensKind::SpatialLens);
    }

    /// Returns the mandatory 1-click escape targets (`PageLens`, `MapLens`) per N3 Rule 4.
    pub const fn one_click_escape_targets(&self) -> [PresentationLensKind; 2] {
        [PresentationLensKind::PageLens, PresentationLensKind::MapLens]
    }
}
