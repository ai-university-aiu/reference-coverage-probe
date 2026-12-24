// Load the shared helpers - Purpose: Fixtures and command runner
mod common;
// Import the helpers - Purpose: Fake storage
use common::*;
// Import the JSON type - Purpose: Documents under test
use serde_json::Value;

// Define a function called valid with a schema name and a document - Purpose: Check one document against one published schema
fn valid(name: &str, document: &str) -> bool {
    // Read the schema file - Purpose: The published one
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(format!("{}/schemas/{name}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap();
    // Validate the document - Purpose: True when it fits
    jsonschema::validator_for(&schema).unwrap().is_valid(&serde_json::from_str(document).unwrap())
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called inputs_and_outputs_fit_the_published_schemas - Purpose: The schemas describe the real program
fn inputs_and_outputs_fit_the_published_schemas() {
    // Check the inputs - Purpose: Fixtures are accepted
    assert!(valid("references", REFERENCES) && valid("paraphrases", PARAPHRASES) && valid("policy", POLICY));
    // Check a wrong input - Purpose: The schema also refuses
    assert!(!valid("references", r#"{"inputs":[{"id":"a"}]}"#) && !valid("policy", r#"{"metric":"x"}"#));
    // Seed the files - Purpose: Produce outputs
    let storage = FakeStorage::with(&[("r", REFERENCES), ("g", PARAPHRASES), ("p", POLICY)]);
    // Check the check report - Purpose: Output fits
    assert!(valid("coverage_report", &run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p"]).1));
    // Check the count report - Purpose: Output fits
    assert!(valid("count_report", &run(&storage, &["count", "--references", "r"]).1));
}
