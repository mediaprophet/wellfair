//! `sanctuary_ingest` (formerly `domain_mail_and_sanctuary_importers`):
//!
//! 1. **Domain-Based QDP Communications & Mail System (`draft-webcivics-QDP`)** (`qdp_domain_mail`)
//! 2. **Multi-Source Importers into the Sanctuary Uncategorized Intake Staging Area (`sanctuary://intake/uncategorized`)** (`historical_archive_importers`)
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

pub mod historical_archive_importers;
pub mod qdp_domain_mail;
#[cfg(test)]
mod tests;

pub use historical_archive_importers::*;
pub use qdp_domain_mail::*;
