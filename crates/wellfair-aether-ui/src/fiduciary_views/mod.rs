// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

//! WellFair Native Aether RSX Fiduciary Views & Serene Hospitality Lens Switcher (`WP-V19-01`).
//!
//! Provides:
//! - `WellfairHospitalityState` aligned with `aether::hospitality_lens` (`serene-hospitality-default`,
//!   1-click `PageLens` / `MapLens` / `SpatialLens` transitions, Harding `< 3.0 Hz` flash guard).
//! - `SereneHospitalityLensBar` native Aether RSX lens switcher & serene toggle.
//! - `BelongingAndFiduciaryVaultPanel` native Aether RSX additive belonging, 4-way EIS firewall,
//!   non-extractive `qqualia:*`, and `qtool:PurposeLimitationCharter` dashboard (zero racial
//!   checkboxes and zero blood-quantum fields).

pub mod belonging_vault_panel;
pub mod hospitality_state;
pub mod lens_switcher_bar;

#[cfg(test)]
mod tests;

pub use belonging_vault_panel::BelongingAndFiduciaryVaultPanel;
pub use hospitality_state::{SensorySafetyMode, WellfairHospitalityState};
pub use lens_switcher_bar::SereneHospitalityLensBar;
