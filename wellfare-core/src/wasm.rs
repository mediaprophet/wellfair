use wasm_bindgen::prelude::*;
use wasm_bindgen::JsValue;
use serde_wasm_bindgen;

use crate::parser::{parse_weight_csv, parse_sleep_csv, parse_heart_rate_csv, parse_steps_csv};
use crate::rdf::{weight_to_turtle, sleep_to_turtle, heart_rate_to_turtle, steps_to_turtle};
use crate::store::HealthStore;
use crate::shapes::validate_turtle;

#[wasm_bindgen]
pub fn parse_weight_csv_json(content: &str) -> Result<JsValue, JsValue> {
    match parse_weight_csv(content) {
        Ok(records) => serde_wasm_bindgen::to_value(&records).map_err(|e| JsValue::from_str(&format!("serde error: {}", e))),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn parse_sleep_csv_json(content: &str) -> Result<JsValue, JsValue> {
    match parse_sleep_csv(content) {
        Ok(records) => serde_wasm_bindgen::to_value(&records).map_err(|e| JsValue::from_str(&format!("serde error: {}", e))),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn parse_heart_rate_csv_json(content: &str) -> Result<JsValue, JsValue> {
    match parse_heart_rate_csv(content) {
        Ok(records) => serde_wasm_bindgen::to_value(&records).map_err(|e| JsValue::from_str(&format!("serde error: {}", e))),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn parse_steps_csv_json(content: &str) -> Result<JsValue, JsValue> {
    match parse_steps_csv(content) {
        Ok(records) => serde_wasm_bindgen::to_value(&records).map_err(|e| JsValue::from_str(&format!("serde error: {}", e))),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn weight_turtle_from_csv(content: &str) -> Result<String, JsValue> {
    match parse_weight_csv(content) {
        Ok(records) => Ok(weight_to_turtle(&records)),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn sleep_turtle_from_csv(content: &str) -> Result<String, JsValue> {
    match parse_sleep_csv(content) {
        Ok(records) => Ok(sleep_to_turtle(&records)),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn heart_rate_turtle_from_csv(content: &str) -> Result<String, JsValue> {
    match parse_heart_rate_csv(content) {
        Ok(records) => Ok(heart_rate_to_turtle(&records)),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

#[wasm_bindgen]
pub fn steps_turtle_from_csv(content: &str) -> Result<String, JsValue> {
    match parse_steps_csv(content) {
        Ok(records) => Ok(steps_to_turtle(&records)),
        Err(e) => Err(JsValue::from_str(&e)),
    }
}

// ==========================================
// RDF STORE — SPARQL queries over health data
// ==========================================

/// Opaque JS handle to a HealthStore instance.
#[wasm_bindgen]
pub struct WasmHealthStore(HealthStore);

#[wasm_bindgen]
impl WasmHealthStore {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<WasmHealthStore, JsValue> {
        HealthStore::new()
            .map(WasmHealthStore)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Load a Turtle document into the default graph of the store.
    pub fn load_turtle(&mut self, turtle: &str) -> Result<(), JsValue> {
        self.0.load_turtle(turtle).map_err(|e| JsValue::from_str(&e))
    }

    /// Execute a SPARQL SELECT / ASK / CONSTRUCT query.
    /// SELECT → JSON SPARQL results; ASK → {"boolean":true/false}; CONSTRUCT → Turtle.
    pub fn query(&self, sparql: &str) -> Result<String, JsValue> {
        self.0.query(sparql).map_err(|e| JsValue::from_str(&e))
    }
}

// ==========================================
// VAULT DATA → TURTLE  (wf: namespace)
// ==========================================

/// Serialize vault medication records (JSON array from wf-meds IDB store) → Turtle.
#[wasm_bindgen]
pub fn vault_meds_to_turtle(json: &str) -> Result<String, JsValue> {
    crate::rdf::vault_meds_to_turtle(json).map_err(|e| JsValue::from_str(&e))
}

/// Serialize vault diet log entries (JSON array from wf-dl IDB store) → Turtle.
#[wasm_bindgen]
pub fn vault_diet_to_turtle(json: &str) -> Result<String, JsValue> {
    crate::rdf::vault_diet_to_turtle(json).map_err(|e| JsValue::from_str(&e))
}

/// Serialize vault biometric records (JSON array from wf-biometrics IDB store) → Turtle.
#[wasm_bindgen]
pub fn vault_biometrics_to_turtle(json: &str) -> Result<String, JsValue> {
    crate::rdf::vault_biometrics_to_turtle(json).map_err(|e| JsValue::from_str(&e))
}

// ==========================================
// SHACL-VIA-SPARQL VALIDATION
// ==========================================

/// Validate a Turtle document against all registered health and fiduciary shapes.
/// Returns JSON: {"valid":bool,"checked":N,"violations":[{"shape":"...","message":"..."}]}
#[wasm_bindgen]
pub fn validate_health_turtle(turtle: &str) -> String {
    validate_turtle(turtle).to_json()
}

/// Validate a Turtle document specifically against humanitarian/fiduciary SHACL shapes.
#[wasm_bindgen]
pub fn validate_fiduciary_turtle_json(turtle: &str) -> String {
    crate::shapes::validate_fiduciary_turtle(turtle).to_json()
}

/// Serialize a JSON InformaticsFiduciaryVault descriptor to canonical v1.9 Turtle.
#[wasm_bindgen]
pub fn fiduciary_vault_to_turtle(json: &str) -> Result<String, JsValue> {
    let vault: crate::fiduciary::InformaticsFiduciaryVault =
        serde_json::from_str(json).map_err(|e| JsValue::from_str(&e.to_string()))?;
    vault
        .to_turtle()
        .map_err(|e| JsValue::from_str(&e.to_string()))
}
