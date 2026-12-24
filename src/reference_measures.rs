// Import the metric rounding - Purpose: Diversity is rounded like a score
use crate::metrics::metrics_round;
// Import the sets - Purpose: Find duplicates and compare token sets
use std::collections::{BTreeSet, HashSet};

// Derive the usual traits - Purpose: Allow comparing and printing
#[derive(Clone, Debug, PartialEq)]
// Define the structure called Notice - Purpose: Name something that was skipped or odd
pub struct Notice {
    // Field holding the code - Purpose: Stable name of the notice
    pub code: &'static str,
    // Field holding the position - Purpose: Which item, counted from one, when one item is meant
    pub position: Option<usize>,
}

// Derive the usual traits - Purpose: Allow printing
#[derive(Clone, Debug)]
// Define the structure called Measures - Purpose: What is known about the references of one input
pub struct Measures {
    // Field holding the number given - Purpose: Before any filtering
    pub reference_count: usize,
    // Field holding the distinct number - Purpose: Only these add coverage
    pub distinct_reference_count: usize,
    // Field holding the diversity - Purpose: Absent when fewer than two qualify
    pub mean_pairwise_diversity: Option<f64>,
    // Field holding the notices - Purpose: Never skip silently
    pub notices: Vec<Notice>,
}

// Define a function called reference_measures_diversity with token sets - Purpose: Average Jaccard distance over all pairs
fn reference_measures_diversity(sets: &[BTreeSet<&String>]) -> Option<f64> {
    // Conditional block: one set has no pair - Purpose: Not measured rather than zero
    if sets.len() < 2 { return None; }
    // Collect the distance of every pair - Purpose: One minus shared over union
    let mut distances: Vec<f64> = sets.iter().enumerate().flat_map(|(index, first)| sets[index + 1..].iter().map(move |second| 1.0 - first.intersection(second).count() as f64 / first.union(second).count() as f64)).collect();
    // Sort before adding - Purpose: The sum must not depend on reference order
    distances.sort_by(f64::total_cmp);
    // Return the rounded mean - Purpose: Printed and compared
    Some(metrics_round(distances.iter().sum::<f64>() / distances.len() as f64))
}

// Define a function called reference_measures_measure with the token lists of one input and the minimum length - Purpose: Count, flag and measure
pub fn reference_measures_measure(token_lists: &[Vec<String>], minimum_tokens: u64) -> Measures {
    // Create the collections - Purpose: Distinct lists, sets that qualify, and notices
    let (mut distinct, mut sets, mut notices) = (HashSet::new(), Vec::new(), Vec::new());
    // Loop block: classify each reference - Purpose: Empty, duplicate, short or eligible
    for (index, tokens) in token_lists.iter().enumerate() {
        // Choose the notice if any - Purpose: One reason per skipped item
        let code = if tokens.is_empty() {
            // Name an empty reference - Purpose: It holds no token
            "empty_reference"
        // Conditional block: a list seen before is a duplicate - Purpose: It adds no coverage
        } else if !distinct.insert(tokens) {
            // Name a duplicate - Purpose: Reported by position
            "duplicate_reference"
        // Conditional block: a short list is not used for diversity - Purpose: Very short answers give meaningless numbers
        } else if (tokens.len() as u64) < minimum_tokens {
            // Name a short reference - Purpose: Left out of diversity
            "short_reference_skipped"
        // Conditional block: otherwise it qualifies - Purpose: Keep its token set
        } else {
            // Keep the set - Purpose: Used for pairs
            sets.push(tokens.iter().collect::<BTreeSet<_>>());
            // Continue without a notice - Purpose: Nothing to report
            continue;
        };
        // Record the notice - Purpose: Position counts from one
        notices.push(Notice { code, position: Some(index + 1) });
    }
    // Measure the diversity - Purpose: Over qualifying pairs
    let diversity = reference_measures_diversity(&sets);
    // Conditional block: say when it could not be measured - Purpose: A silent gap would look like a pass
    if diversity.is_none() { notices.push(Notice { code: "diversity_not_measured", position: None }); }
    // Return the measures - Purpose: Hand them to the report
    Measures { reference_count: token_lists.len(), distinct_reference_count: distinct.len(), mean_pairwise_diversity: diversity, notices }
}
