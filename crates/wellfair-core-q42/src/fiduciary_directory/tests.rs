//! Unit tests for `fiduciary_directory` submodules.
//!
//! Copyright (c) 2026 Timothy Charles Holborn. All rights reserved.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;

#[test]
fn submodule_decomposition_preserves_fiduciary_directory_invariants() {
    let artifact = build_seeded_interchangeable_library_artifact();
    assert!(artifact.evidence_informatics.evidence_receipt_quin.verify_parity());
    let vcs = builtin_webcivics_values_credentials();
    assert_eq!(vcs.len(), 2);
    let profiles = builtin_fiduciary_persona_profiles();
    assert_eq!(profiles.len(), 4);
}
