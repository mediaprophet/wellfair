//! Unit tests for `sanctuary_ingest` submodules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;

#[test]
fn submodule_decomposition_preserves_sanctuary_ingest_invariants() {
    let vault = build_seeded_sanctuary_staging_vault();
    assert_eq!(vault.context_domains.len(), 2);
    assert_eq!(vault.staged_items.len(), 5);
    assert_eq!(vault.uncategorized_count(), 5);
}
