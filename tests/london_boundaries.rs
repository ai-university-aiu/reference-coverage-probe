// Load the shared helpers - Purpose: The recording fake storage
mod common;
// Import the helpers - Purpose: Run commands
use common::*;
// Import the report builder - Purpose: The unit that talks to the metric
use reference_coverage_probe::coverage_report::coverage_report_build;
// Import the readers - Purpose: Build inputs
use reference_coverage_probe::input_documents::{input_documents_read_entries, input_documents_read_policy};
// Import the metric trait - Purpose: The fake metric implements it
use reference_coverage_probe::metrics::Metric;
// Import interior mutability - Purpose: Record calls
use std::cell::RefCell;

// Define the structure called FakeMetric - Purpose: A stand-in that records calls and returns a fixed score
struct FakeMetric { seen: RefCell<Vec<(String, usize)>>, answer: f64 }

// Implement the trait - Purpose: Record and answer
impl Metric for FakeMetric {
    // Define the name - Purpose: Appears in the report
    fn metrics_name(&self) -> &'static str { "fake_metric" }
    // Define scoring - Purpose: Log the candidate and the reference count
    fn metrics_score(&self, candidate: &[String], references: &[Vec<String>]) -> f64 {
        // Record the call - Purpose: Tests check it
        self.seen.borrow_mut().push((candidate.join(" "), references.len()));
        // Return the fixed answer - Purpose: Steer the gate
        self.answer
    }
}

// Define a function called probe with an answer - Purpose: Build a report with the fake metric
fn probe(answer: f64) -> (serde_json::Value, Vec<(String, usize)>) {
    // Read the references - Purpose: Fixture
    let references = input_documents_read_entries(REFERENCES.as_bytes(), false, "references", "r").unwrap();
    // Read the paraphrases - Purpose: Fixture with a repeat
    let paraphrases = input_documents_read_entries(br#"{"inputs":[{"id":"wide","paraphrases":["One Two","one two!","three"]}]}"#, false, "paraphrases", "g").unwrap();
    // Read the policy - Purpose: Fixture
    let policy = input_documents_read_policy(POLICY.as_bytes(), "p").unwrap();
    // Create the fake - Purpose: Fixed answer
    let fake = FakeMetric { seen: RefCell::new(Vec::new()), answer };
    // Build the report - Purpose: Unit under test
    let report = coverage_report_build(&references, Some(&paraphrases), &policy, &fake).unwrap();
    // Return both - Purpose: Tests inspect them
    (report, fake.seen.into_inner())
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called probe_sends_each_new_paraphrase_once_with_all_references - Purpose: Fix the conversation with the metric
fn probe_sends_each_new_paraphrase_once_with_all_references() {
    // Run the probe - Purpose: Score at the threshold
    let (report, seen) = probe(0.5);
    // Check the calls - Purpose: Repeats are not sent again
    assert_eq!(seen, [("one two".to_string(), 2), ("three".to_string(), 2)]);
    // Check the threshold is inclusive for passing - Purpose: Only values below fail
    assert_eq!(report["totals"]["paraphrases_failing"], 0);
    // Check the metric name - Purpose: Taken from the metric itself
    assert_eq!(report["metric"]["name"], "fake_metric");
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called probe_uses_the_rounded_answer_of_the_metric - Purpose: Platform differences in the last digits cannot flip the gate
fn probe_uses_the_rounded_answer_of_the_metric() {
    // Check a hair under the threshold - Purpose: Rounds up to it and passes
    assert_eq!(probe(0.49999999999).0["totals"]["paraphrases_failing"], 0);
    // Check clearly below - Purpose: Fails
    assert_eq!(probe(0.4).0["totals"]["paraphrases_failing"], 2);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called check_reads_policy_first_and_writes_once - Purpose: Fix the conversation with storage
fn check_reads_policy_first_and_writes_once() {
    // Seed the fake - Purpose: Ordinary input
    let storage = FakeStorage::with(&[("r", REFERENCES), ("g", PARAPHRASES), ("p", POLICY)]);
    // Run with an output - Purpose: Exercise writing
    run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p", "--out", "o"]);
    // Check the order - Purpose: A bad policy stops before any data is read
    assert_eq!(*storage.calls.borrow(), ["read p", "read r", "read g", "write o"]);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called bad_policy_stops_before_data_and_output - Purpose: No partial work
fn bad_policy_stops_before_data_and_output() {
    // Seed the fake - Purpose: Broken policy
    let storage = FakeStorage::with(&[("p", "{}")]);
    // Run the command - Purpose: Refused
    assert_eq!(run(&storage, &["check", "--references", "r", "--policy", "p", "--out", "o"]).0, 2);
    // Check the calls - Purpose: Only the policy was touched
    assert_eq!(*storage.calls.borrow(), ["read p"]);
}
