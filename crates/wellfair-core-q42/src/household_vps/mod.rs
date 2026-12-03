//! `household_vps` (formerly `household_family_village_vps`):
//!
//! Multi-Person Family, Household & Village Small-Business Personal VPS (`webizen-host`)
//! supporting Local Homestead Appliances (`:8080`), Online Cloud VPS Relays (`:4242`), and
//! Hybrid Paired Topologies.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

pub mod child_guardianship_and_school;
pub mod craft_and_commons_compartments;
#[cfg(test)]
mod tests;
pub mod topology_and_seats;

pub use child_guardianship_and_school::*;
pub use craft_and_commons_compartments::*;
pub use topology_and_seats::*;
