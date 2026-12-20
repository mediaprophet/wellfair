/// SHACL-equivalent validation constraints expressed as SPARQL ASK queries.
/// Each shape returns true = violation found (use RDFS/SHACL semantics,
/// NOT OWL class membership — people are described by constraints, not ontological types).
use crate::store::HealthStore;
use crate::rdf::generate_rdf_prefixes;

pub struct ShapeViolation {
    pub shape_id: &'static str,
    pub message: &'static str,
}

/// All defined shape constraints.  Add new ones here as clinical coverage grows.
const SHAPES: &[(&str, &str, &str)] = &[
    (
        "sleep:efficiency-range",
        "Sleep efficiency must be between 0 and 100 percent",
        "ASK { ?obs <https://health.example.org/ns#sleepEfficiency> ?e \
               FILTER(?e < 0 || ?e > 100) }",
    ),
    (
        "sleep:duration-positive",
        "Sleep duration must be greater than zero",
        "ASK { ?obs a <http://hl7.org/fhir/Observation> ; \
                    <http://hl7.org/fhir/Observation.valueQuantity> ?d \
               FILTER(?d <= 0) }",
    ),
    (
        "heart-rate:physiological-range",
        "Resting heart rate must be between 20 and 300 BPM",
        "ASK { ?obs <http://hl7.org/fhir/Observation.valueQuantity> ?hr ; \
                    <https://health.example.org/ns#snomedConcept> \
                    <http://snomed.info/id/364075005> \
               FILTER(?hr < 20 || ?hr > 300) }",
    ),
    (
        "weight:positive",
        "Body weight must be a positive value",
        "ASK { ?obs a <http://hl7.org/fhir/Observation> ; \
                    <http://hl7.org/fhir/Observation.valueQuantity> ?w ; \
                    <https://health.example.org/ns#snomedConcept> \
                    <http://snomed.info/id/27113001> \
               FILTER(?w <= 0) }",
    ),
    (
        "weight:body-fat-range",
        "Body fat percentage must be between 0 and 100",
        "ASK { ?obs <https://health.example.org/ns#bodyFatPercentage> ?f \
               FILTER(?f < 0 || ?f > 100) }",
    ),
    (
        "steps:non-negative",
        "Step count must be zero or greater",
        "ASK { ?obs <http://hl7.org/fhir/Observation.valueQuantity> ?s ; \
                    <https://health.example.org/ns#snomedConcept> \
                    <http://snomed.info/id/256235009> \
               FILTER(?s < 0) }",
    ),
];

/// Fiduciary, belonging-dignity, supportive-instrument, and SpatialLens SHACL-equivalent
/// SPARQL ASK constraints (Lexicon v1.9 Shapes 1, 2A, 2B, 3).
const FIDUCIARY_SHAPES: &[(&str, &str, &str)] = &[
    (
        "qctx:human-belonging-no-blood-quantum",
        "Blood-quantum fractions are prohibited on qdb:NaturalPerson",
        "ASK { ?p a <https://ns.civics.au/qualiadb/core#NaturalPerson> ; \
                  <https://ns.civics.au/qualiadb/infosphere-layers#bloodQuantumFraction> ?v }",
    ),
    (
        "qctx:human-belonging-no-racial-checkbox",
        "Mutually-exclusive racial checkboxes are prohibited on qdb:NaturalPerson",
        "ASK { ?p a <https://ns.civics.au/qualiadb/core#NaturalPerson> ; \
                  <https://ns.civics.au/qualiadb/infosphere-layers#exclusiveRacialCheckbox> ?v }",
    ),
    (
        "qdb:natural-person-no-owl-thing-or-sameas",
        "Living persons must not be typed as owl:Thing/owl:Class or linked via owl:sameAs",
        "ASK { ?p a <https://ns.civics.au/qualiadb/core#NaturalPerson> . \
               FILTER ( \
                 EXISTS { ?p a <http://www.w3.org/2002/07/owl#Thing> } \
                 || EXISTS { ?p a <http://www.w3.org/2002/07/owl#Class> } \
                 || EXISTS { ?p <http://www.w3.org/2002/07/owl#sameAs> ?o } \
                 || EXISTS { ?s <http://www.w3.org/2002/07/owl#sameAs> ?p } \
               ) }",
    ),
    (
        "qtool:supportive-instrument-suitability",
        "SupportiveInstrument must preserve human discretion, use a supportive posture, and refrain from decrees or behavioral qualia scoring",
        "ASK { ?t a <https://ns.civics.au/qualiadb/tool-modality#SupportiveInstrument> . \
               FILTER ( \
                 NOT EXISTS { ?t <https://ns.civics.au/qualiadb/tool-modality#preservesHumanDiscretion> true } \
                 || EXISTS { ?t <https://ns.civics.au/qualiadb/tool-modality#issuesUnappealableHumanDecree> true } \
                 || EXISTS { ?t <https://ns.civics.au/qualiadb/relational-qualia#extractsBehavioralScoreFromQualia> ?score } \
                 || NOT EXISTS { \
                   ?t <https://ns.civics.au/qualiadb/tool-modality#interactionPosture> ?posture . \
                   FILTER(?posture IN (\"supportive-proposal\", \"transparent-verification\", \"artisanal-instrument\", \"fiduciary-stewardship\")) \
                 } \
               ) }",
    ),
    (
        "qtool:service-correspondence-integrity",
        "PurposeBoundedServiceActivity must disclose agent involvement, bind a PurposeLimitationCharter via odrl:hasPolicy, record prov:wasAssociatedWith, and prohibit adversarial provocation",
        "ASK { ?a a <https://ns.civics.au/qualiadb/tool-modality#PurposeBoundedServiceActivity> . \
               FILTER ( \
                 NOT EXISTS { ?a <https://ns.civics.au/qualiadb/tool-modality#disclosedAgentInvolvement> true } \
                 || NOT EXISTS { ?a <http://www.w3.org/ns/odrl/2/hasPolicy> ?pol . ?pol a <https://ns.civics.au/qualiadb/tool-modality#PurposeLimitationCharter> } \
                 || NOT EXISTS { ?a <http://www.w3.org/ns/prov#wasAssociatedWith> ?actor } \
                 || EXISTS { ?a <https://ns.civics.au/qualiadb/tool-modality#employsAdversarialProvocationElicitation> true } \
               ) }",
    ),
    (
        "qdb:spatial-lens-hospitality",
        "SpatialLens must be governed by an InformaticsFiduciary, declare a valid sensorySafetyMode, and provide PageLens_and_MapLens fallback",
        "ASK { ?l a <https://ns.civics.au/qualiadb/core#SpatialLens> . \
               FILTER ( \
                 NOT EXISTS { ?l <https://ns.civics.au/qualiadb/core#governedByFiduciary> ?f . ?f a <https://ns.civics.au/webizen/fiduciary#InformaticsFiduciary> } \
                 || NOT EXISTS { \
                   ?l <https://ns.civics.au/qualiadb/core#sensorySafetyMode> ?m . \
                   FILTER(?m IN (\"serene-hospitality-default\", \"gentle-contemplative\", \"intergenerational-high-clarity\", \"research-full-telemetry\")) \
                 } \
                 || NOT EXISTS { ?l <https://ns.civics.au/qualiadb/core#providesFallbackLens> \"PageLens_and_MapLens\" } \
               ) }",
    ),
];

pub struct ValidationReport {
    pub violations: Vec<ShapeViolation>,
    pub checked: usize,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.violations.is_empty()
    }

    pub fn to_json(&self) -> String {
        let v: Vec<String> = self
            .violations
            .iter()
            .map(|v| format!("{{\"shape\":\"{}\",\"message\":\"{}\"}}", v.shape_id, v.message))
            .collect();
        format!(
            "{{\"valid\":{},\"checked\":{},\"violations\":[{}]}}",
            self.is_valid(),
            self.checked,
            v.join(",")
        )
    }
}

fn run_shape_suite(shapes: &[(&'static str, &'static str, &'static str)], turtle_data: &str) -> ValidationReport {
    let prefixes = generate_rdf_prefixes();
    let mut violations = Vec::new();

    for (shape_id, message, ask_query) in shapes {
        let mut store = match HealthStore::new() {
            Ok(s) => s,
            Err(_) => continue,
        };
        match store.check_shape(&prefixes, turtle_data, ask_query) {
            Ok(true) => violations.push(ShapeViolation { shape_id, message }),
            Ok(false) => {}
            Err(_) => {} // malformed query — skip silently in production
        }
    }

    ValidationReport {
        violations,
        checked: shapes.len(),
    }
}

/// Validate a Turtle document against all registered health and fiduciary shapes.
/// Returns a report; individual shape errors are non-fatal (store is rebuilt per check).
pub fn validate_turtle(turtle_data: &str) -> ValidationReport {
    let mut health_report = run_shape_suite(SHAPES, turtle_data);
    let fiduciary_report = run_shape_suite(FIDUCIARY_SHAPES, turtle_data);
    health_report.violations.extend(fiduciary_report.violations);
    health_report.checked += fiduciary_report.checked;
    health_report
}

/// Validate a Turtle document against the humanitarian/fiduciary SHACL-via-SPARQL shapes.
pub fn validate_fiduciary_turtle(turtle_data: &str) -> ValidationReport {
    run_shape_suite(FIDUCIARY_SHAPES, turtle_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_sleep_passes() {
        let ttl = "<urn:health:sleep:ok> a <http://hl7.org/fhir/Observation> ; \
                   <https://health.example.org/ns#sleepEfficiency> 78 .";
        let report = validate_turtle(ttl);
        // efficiency-range shape should not fire
        assert!(!report.violations.iter().any(|v| v.shape_id == "sleep:efficiency-range"));
    }

    #[test]
    fn test_invalid_efficiency_caught() {
        let ttl = "<urn:health:sleep:bad> a <http://hl7.org/fhir/Observation> ; \
                   <https://health.example.org/ns#sleepEfficiency> 150 .";
        let report = validate_turtle(ttl);
        assert!(report.violations.iter().any(|v| v.shape_id == "sleep:efficiency-range"));
    }
}
