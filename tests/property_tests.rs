// Load the shared helpers - Purpose: Command runner
mod common;
// Import the helpers - Purpose: Fake storage
use common::*;
// Import the property tools - Purpose: Generate many inputs
use proptest::prelude::*;
// Import the metrics - Purpose: Bounds and identity
use reference_coverage_probe::metrics::{Metric, MetricKind};
// Import the measures - Purpose: Bounds
use reference_coverage_probe::reference_measures::reference_measures_measure;

// Define a function called token_list - Purpose: Generate short token lists from a small alphabet
fn token_list() -> impl Strategy<Value = Vec<String>> { prop::collection::vec("[a-d]", 0..12) }

// Define the property block - Purpose: Each function below runs on many generated inputs
proptest! {
    // Mark the next function as a test - Purpose: Run it
    #[test]
    // Define a property called scores_stay_in_range - Purpose: Every metric gives a share
    fn scores_stay_in_range(candidate in token_list(), references in prop::collection::vec(token_list(), 0..4)) {
        // Loop block: for each metric, check bounds - Purpose: Zero to one
        for metric in [MetricKind::RougeOne, MetricKind::RougeLongest, MetricKind::Bleu] { let value = metric.metrics_score(&candidate, &references); prop_assert!((0.0..=1.0).contains(&value), "{value}"); }
    }

    // Mark the next function as a test - Purpose: Run it
    #[test]
    // Define a property called a_reference_scores_one_against_itself - Purpose: Identity
    fn a_reference_scores_one_against_itself(text in prop::collection::vec("[a-d]", 1..12)) {
        // Loop block: for each metric, check identity - Purpose: Exactly one after rounding
        for metric in [MetricKind::RougeOne, MetricKind::RougeLongest, MetricKind::Bleu] { prop_assert!((metric.metrics_score(&text, std::slice::from_ref(&text)) - 1.0).abs() < 1e-9); }
    }

    // Mark the next function as a test - Purpose: Run it
    #[test]
    // Define a property called diversity_ignores_order_and_stays_in_range - Purpose: Order of references never matters
    fn diversity_ignores_order_and_stays_in_range(mut lists in prop::collection::vec(token_list(), 0..6)) {
        // Measure the first order - Purpose: Baseline
        let first = reference_measures_measure(&lists, 1);
        // Reverse the list - Purpose: Another order
        lists.reverse();
        // Measure again - Purpose: Compare
        let second = reference_measures_measure(&lists, 1);
        // Check equality - Purpose: Same numbers
        prop_assert_eq!((first.distinct_reference_count, first.mean_pairwise_diversity), (second.distinct_reference_count, second.mean_pairwise_diversity));
        // Check the range - Purpose: Zero to one
        prop_assert!(first.mean_pairwise_diversity.is_none_or(|value| (0.0..=1.0).contains(&value)));
    }

    // Mark the next function as a test - Purpose: Run it
    #[test]
    // Define a property called no_input_bytes_make_the_program_panic - Purpose: Every input ends in a documented exit code
    fn no_input_bytes_make_the_program_panic(text in "\\PC{0,200}") {
        // Seed every file with the same noise - Purpose: Any reader may meet it
        let storage = FakeStorage::with(&[("r", text.as_str()), ("p", text.as_str()), ("c", text.as_str())]);
        // Loop block: for each command, check the code - Purpose: Never zero or four on noise
        for arguments in [vec!["count", "--references", "r"], vec!["check", "--references", "r", "--policy", "p"], vec!["report", "--input", "c"]] { prop_assert!([2, 3].contains(&run(&storage, &arguments).0)); }
    }
}
