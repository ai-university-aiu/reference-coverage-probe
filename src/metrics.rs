// Import the maps and sets - Purpose: Count token runs
use std::collections::{HashMap, HashSet};

// State the version of the built-in metrics - Purpose: A report must say which implementation made its scores
pub const METRICS_IMPLEMENTATION_VERSION: &str = "1";

// Derive the usual traits - Purpose: Allow comparing and printing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called MetricKind - Purpose: The built-in metrics
pub enum MetricKind {
    // Variant for unigram overlap - Purpose: Order is ignored
    RougeOne,
    // Variant for longest common subsequence overlap - Purpose: Order counts
    RougeLongest,
    // Variant for sentence BLEU - Purpose: Runs of one to four tokens
    Bleu,
}

// Define the trait called Metric - Purpose: The seam where a test puts a fake metric
pub trait Metric {
    // Declare the name - Purpose: Recorded in every report
    fn metrics_name(&self) -> &'static str;
    // Declare scoring - Purpose: One candidate against all references, from zero to one
    fn metrics_score(&self, candidate: &[String], references: &[Vec<String>]) -> f64;
}

// Define a function called metrics_round with a value - Purpose: Keep six decimals so platforms agree
pub fn metrics_round(value: f64) -> f64 {
    // Return the rounded value - Purpose: Used before every comparison and print
    (value * 1e6).round() / 1e6
}

// Define a function called metrics_shared_single with two token lists - Purpose: Count shared tokens with repeats
fn metrics_shared_single(candidate: &[String], reference: &[String]) -> usize {
    // Count the reference tokens - Purpose: Each may be matched once
    let mut left: HashMap<&String, usize> = HashMap::new();
    // Loop block: add each reference token - Purpose: Build the counts
    for token in reference { *left.entry(token).or_default() += 1; }
    // Count candidate tokens that still find a partner - Purpose: Clipped overlap
    candidate.iter().filter(|token| left.get_mut(token).filter(|count| **count > 0).map(|count| *count -= 1).is_some()).count()
}

// Define a function called metrics_longest_subsequence with two token lists - Purpose: Longest run found in the same order in both
fn metrics_longest_subsequence(candidate: &[String], reference: &[String]) -> usize {
    // Keep one row of the table - Purpose: Memory grows with one length only
    let mut row = vec![0usize; reference.len() + 1];
    // Loop block: for each candidate token, update the row - Purpose: Standard dynamic programming
    for token in candidate {
        // Remember the value up and to the left - Purpose: Needed for a match
        let mut diagonal = 0;
        // Loop block: for each reference token, extend or carry - Purpose: Fill the row
        for (index, other) in reference.iter().enumerate() {
            // Keep the value above - Purpose: It becomes the next diagonal
            let above = row[index + 1];
            // Set the cell - Purpose: Extend on a match, else carry the best neighbor
            row[index + 1] = if token == other { diagonal + 1 } else { above.max(row[index]) };
            // Move the diagonal - Purpose: Advance one column
            diagonal = above;
        }
    }
    // Return the last cell - Purpose: The length of the subsequence
    row[reference.len()]
}

// Define a function called metrics_overlap with candidate, references and a counting rule - Purpose: Best harmonic mean over the references
fn metrics_overlap(candidate: &[String], references: &[Vec<String>], shared: fn(&[String], &[String]) -> usize) -> f64 {
    // Return the best value - Purpose: Twice the overlap over both lengths
    references.iter().filter(|reference| !reference.is_empty()).map(|reference| 2.0 * shared(candidate, reference) as f64 / (candidate.len() + reference.len()) as f64).fold(0.0, f64::max)
}

// Define a function called metrics_runs with tokens and a length - Purpose: Count every run of that length
fn metrics_runs(tokens: &[String], length: usize) -> HashMap<&[String], usize> {
    // Create the counts - Purpose: Keyed by the run
    let mut counts = HashMap::new();
    // Loop block: count each run - Purpose: Windows of the given size
    for run in tokens.windows(length) { *counts.entry(run).or_insert(0) += 1; }
    // Return the counts - Purpose: Used for clipping
    counts
}

// Define a function called metrics_bleu with candidate and references - Purpose: Sentence BLEU with add-one smoothing above single tokens
fn metrics_bleu(candidate: &[String], references: &[Vec<String>]) -> f64 {
    // Sum the logarithms - Purpose: For the geometric mean
    let (mut sum, mut orders) = (0.0, 0u32);
    // Loop block: for each run length that fits - Purpose: One to four
    for length in 1..=candidate.len().min(4) {
        // Find the largest reference count of each run - Purpose: Clip the candidate by it
        let mut limit: HashMap<&[String], usize> = HashMap::new();
        // Loop block: merge every reference - Purpose: Keep the maximum
        for reference in references {
            // Loop block: update the maximum per run - Purpose: Multiple references
            for (run, count) in metrics_runs(reference, length) { let best = limit.entry(run).or_insert(0); *best = (*best).max(count); }
        }
        // Count the clipped matches - Purpose: Numerator of this precision
        let matched: usize = metrics_runs(candidate, length).into_iter().map(|(run, count)| count.min(limit.get(run).copied().unwrap_or(0))).sum();
        // Conditional block: no shared single token scores zero - Purpose: Smoothing must not invent credit
        if length == 1 && matched == 0 { return 0.0; }
        // Choose the smoothing - Purpose: Only runs of two or more get it
        let added = if length == 1 { 0.0 } else { 1.0 };
        // Add the logarithm of the precision - Purpose: Build the mean
        sum += ((matched as f64 + added) / ((candidate.len() - length + 1) as f64 + added)).ln();
        // Count the order - Purpose: Divide by the number used
        orders += 1;
    }
    // Find the closest reference length, shorter on a tie - Purpose: Brevity penalty
    let closest = references.iter().filter(|reference| !reference.is_empty()).map(Vec::len).min_by_key(|length| (length.abs_diff(candidate.len()), *length)).unwrap_or(0);
    // Compute the penalty - Purpose: Short answers lose credit
    let brevity = if candidate.len() > closest { 1.0 } else { (1.0 - closest as f64 / candidate.len() as f64).exp() };
    // Return the score within bounds - Purpose: Guard against rounding above one
    (brevity * (sum / f64::from(orders)).exp()).clamp(0.0, 1.0)
}

// Implement the trait for the built-in metrics - Purpose: One arm each
impl Metric for MetricKind {
    // Define the name - Purpose: As written in the policy
    fn metrics_name(&self) -> &'static str {
        // Conditional block: choose by variant - Purpose: Stable names
        match self { MetricKind::RougeOne => "rouge_1", MetricKind::RougeLongest => "rouge_l", MetricKind::Bleu => "bleu" }
    }
    // Define scoring - Purpose: Empty inputs score zero
    fn metrics_score(&self, candidate: &[String], references: &[Vec<String>]) -> f64 {
        // Collect the tokens of all references - Purpose: Detect a candidate with nothing to compare
        let known: HashSet<&String> = references.iter().flatten().collect();
        // Conditional block: nothing to compare scores zero - Purpose: Avoid dividing by zero
        if candidate.is_empty() || known.is_empty() { return 0.0; }
        // Conditional block: choose the computation - Purpose: One per metric
        match self {
            // Arm for unigram overlap - Purpose: Count shared tokens
            MetricKind::RougeOne => metrics_overlap(candidate, references, metrics_shared_single),
            // Arm for subsequence overlap - Purpose: Respect order
            MetricKind::RougeLongest => metrics_overlap(candidate, references, metrics_longest_subsequence),
            // Arm for BLEU - Purpose: Runs of tokens
            MetricKind::Bleu => metrics_bleu(candidate, references),
        }
    }
}
