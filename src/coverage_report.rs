// Import the error helpers - Purpose: Report unknown identifiers and too much work
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the input types - Purpose: Entries and policy
use crate::input_documents::{Entry, Policy, MAXIMUM_TOKENS};
// Import the metric seam - Purpose: Score paraphrases
use crate::metrics::{metrics_round, Metric, METRICS_IMPLEMENTATION_VERSION};
// Import the measures - Purpose: Counts and diversity
use crate::reference_measures::{reference_measures_measure, Measures};
// Import the tokenizer - Purpose: Cut texts
use crate::tokenization::{tokenization_name, tokenization_split, Tokenizer};
// Import the JSON tools - Purpose: Build the report document
use serde_json::{json, Value};
// Import the maps and sets - Purpose: Match paraphrases to inputs
use std::collections::{BTreeMap, HashSet};

// State the work limit - Purpose: Token comparisons above this are refused rather than run
const MAXIMUM_SCORING_WORK: u128 = 2_000_000_000;
// State the default short length rule for counting - Purpose: The count command has no policy
const COUNT_MINIMUM_TOKENS: u64 = 3;

// Derive a default for the totals - Purpose: Start every number at zero
#[derive(Default)]
// Define the structure called ReportParts - Purpose: Collect the report while walking the inputs
struct ReportParts {
    // Field holding one row per input - Purpose: Per-input numbers
    inputs: Vec<Value>,
    // Field holding failing paraphrases - Purpose: A person reviews them
    failing: Vec<Value>,
    // Field holding findings - Purpose: Why the gate failed
    findings: Vec<Value>,
    // Field holding notices - Purpose: What was skipped
    notices: Vec<Value>,
    // Field holding the number of references - Purpose: Total
    references: usize,
    // Field holding the number tested - Purpose: Denominator of the share
    tested: usize,
}

// Define a function called coverage_report_tool - Purpose: Name the program that made a report
fn coverage_report_tool() -> Value {
    // Return the name and version - Purpose: Reports can be traced
    json!({"name": "reference_coverage_probe", "version": env!("CARGO_PKG_VERSION")})
}

// Define a function called coverage_report_check_lengths with entries and a tokenizer - Purpose: Refuse texts longer than the limit as the metric will see them
fn coverage_report_check_lengths(entries: &[Entry], tokenizer: Tokenizer) -> Outcome<()> {
    // Find a text over the limit - Purpose: Name its input
    let long = entries.iter().find(|entry| entry.texts.iter().any(|text| tokenization_split(text, tokenizer).len() > MAXIMUM_TOKENS));
    // Conditional block: refuse it - Purpose: Bounded memory and time
    if let Some(entry) = long { return Err(error_model_new(ErrorKind::Schema, format!("input {:?} has a text of more than {MAXIMUM_TOKENS} tokens", entry.id))); }
    // Return success - Purpose: Every text is within bounds
    Ok(())
}

// Define a function called coverage_report_tokens with texts and a tokenizer - Purpose: Cut every text of one list
fn coverage_report_tokens(texts: &[String], tokenizer: Tokenizer) -> Vec<Vec<String>> {
    // Return the token lists - Purpose: Same order as the texts
    texts.iter().map(|text| tokenization_split(text, tokenizer)).collect()
}

// Define a function called coverage_report_notes with an input id and its measures - Purpose: Turn reference notices into report entries
fn coverage_report_notes(id: &str, measures: &Measures) -> Vec<Value> {
    // Return the entries - Purpose: Position only when one item is meant
    measures.notices.iter().map(|notice| match notice.position {
        // Arm for one item - Purpose: Include its position
        Some(position) => json!({"code": notice.code, "id": id, "kind": "reference", "position": position}),
        // Arm for a whole input - Purpose: No position
        None => json!({"code": notice.code, "id": id, "kind": "reference"}),
    // Collect the entries - Purpose: One list
    }).collect()
}

// Define a function called coverage_report_judge_references with the policy, an id, its measures and the parts - Purpose: Apply the count and diversity rules
fn coverage_report_judge_references(policy: &Policy, id: &str, measures: &Measures, parts: &mut ReportParts) {
    // Conditional block: too few distinct references - Purpose: First rule of the gate
    if (measures.distinct_reference_count as u64) < policy.minimum_references { parts.findings.push(json!({"code": "too_few_references", "id": id, "value": measures.distinct_reference_count, "limit": policy.minimum_references})); }
    // Conditional block: only a measured diversity is judged - Purpose: The notice already names the others
    let Some(diversity) = measures.mean_pairwise_diversity else { return };
    // Conditional block: references too alike - Purpose: Lower bound
    if diversity < policy.diversity_minimum { parts.findings.push(json!({"code": "diversity_below_range", "id": id, "value": diversity, "limit": policy.diversity_minimum})); }
    // Conditional block: references too far apart - Purpose: Upper bound
    if diversity > policy.diversity_maximum { parts.findings.push(json!({"code": "diversity_above_range", "id": id, "value": diversity, "limit": policy.diversity_maximum})); }
}

// Define a function called coverage_report_probe with the policy, the metric, the references, one paraphrase entry and the parts - Purpose: Score the known-good answers of one input
fn coverage_report_probe(policy: &Policy, metric: &dyn Metric, references: &[Vec<String>], entry: &Entry, parts: &mut ReportParts) -> (usize, usize) {
    // Remember reference lists and seen paraphrases - Purpose: Copies and repeats test nothing
    let (known, mut seen): (HashSet<&Vec<String>>, HashSet<Vec<String>>) = (references.iter().collect(), HashSet::new());
    // Start the counts - Purpose: Tested and failing for this input
    let (mut tested, mut failing) = (0, 0);
    // Loop block: for each paraphrase, skip or score it - Purpose: Every skip is named
    for (index, text) in entry.texts.iter().enumerate() {
        // Cut the text - Purpose: Same tokenizer as the references
        let tokens = tokenization_split(text, policy.tokenizer);
        // Name the odd cases - Purpose: Repeat, copy or empty
        let code = if seen.contains(&tokens) { Some("duplicate_paraphrase") } else if !tokens.is_empty() && known.contains(&tokens) { Some("paraphrase_equals_reference") } else if tokens.is_empty() { Some("empty_paraphrase") } else { None };
        // Conditional block: record the notice - Purpose: Never skip silently
        if let Some(code) = code { parts.notices.push(json!({"code": code, "id": entry.id, "kind": "paraphrase", "position": index + 1})); }
        // Conditional block: repeats and copies are not tested - Purpose: They would test nothing
        if matches!(code, Some("duplicate_paraphrase" | "paraphrase_equals_reference")) { continue; }
        // Score the paraphrase - Purpose: Rounded before comparing
        let score = metrics_round(metric.metrics_score(&tokens, references));
        // Remember it - Purpose: Later repeats are skipped
        seen.insert(tokens);
        // Count it - Purpose: Denominator
        tested += 1;
        // Conditional block: below the threshold it fails - Purpose: List it for review
        if score < policy.score_threshold {
            // Count the failure - Purpose: Numerator
            failing += 1;
            // Keep the text - Purpose: A person checks whether it is truly good
            parts.failing.push(json!({"id": entry.id, "position": index + 1, "score": score, "text": text}));
        }
    }
    // Return the counts - Purpose: Shown per input
    (tested, failing)
}

// Define a function called coverage_report_check_pairs with references and paraphrases - Purpose: Refuse unknown identifiers and excessive work
fn coverage_report_check_pairs<'a>(references: &[Entry], paraphrases: &'a [Entry], tokenizer: Tokenizer) -> Outcome<BTreeMap<&'a str, &'a Entry>> {
    // Index the references - Purpose: Fast lookup by id
    let index: BTreeMap<&str, &Entry> = references.iter().map(|entry| (entry.id.as_str(), entry)).collect();
    // Start the work estimate - Purpose: Candidate length times reference length
    let mut work: u128 = 0;
    // Loop block: for each paraphrase entry, check the id and add its work - Purpose: Before any scoring
    for entry in paraphrases {
        // Require a known id - Purpose: A misspelled id would silently test nothing
        let found = index.get(entry.id.as_str()).ok_or_else(|| error_model_new(ErrorKind::Schema, format!("the paraphrases name the id {:?}, which the references do not hold", entry.id)))?;
        // Add the lengths - Purpose: Count tokens as the metric will see them
        let total = |texts: &[String]| texts.iter().map(|text| tokenization_split(text, tokenizer).len() as u128 + 1).sum::<u128>();
        // Add the work - Purpose: Every paraphrase meets every reference
        work += total(&entry.texts) * total(&found.texts);
    }
    // Conditional block: refuse too much work - Purpose: Bounded run time
    if work > MAXIMUM_SCORING_WORK { return Err(error_model_new(ErrorKind::Schema, format!("the paraphrases and references exceed the work limit of {MAXIMUM_SCORING_WORK} token comparisons"))); }
    // Return the paraphrases by id - Purpose: Used while walking the references
    Ok(paraphrases.iter().map(|entry| (entry.id.as_str(), entry)).collect())
}

// Define a function called coverage_report_walk with all inputs - Purpose: Measure and probe each input in id order
fn coverage_report_walk(references: &[Entry], by_id: &BTreeMap<&str, &Entry>, policy: &Policy, metric: &dyn Metric) -> ReportParts {
    // Start the parts - Purpose: Empty report
    let mut parts = ReportParts::default();
    // Loop block: for each input, measure, judge and probe - Purpose: One row each
    for entry in references {
        // Cut the references - Purpose: Once per input
        let tokens = coverage_report_tokens(&entry.texts, policy.tokenizer);
        // Measure them - Purpose: Counts and diversity
        let measures = reference_measures_measure(&tokens, policy.minimum_tokens_for_diversity);
        // Keep the notices - Purpose: Reference oddities
        parts.notices.extend(coverage_report_notes(&entry.id, &measures));
        // Judge the references - Purpose: Count and diversity rules
        coverage_report_judge_references(policy, &entry.id, &measures, &mut parts);
        // Probe the paraphrases when there are any - Purpose: Known-good answers
        let (tested, failing) = by_id.get(entry.id.as_str()).map_or((0, 0), |found| coverage_report_probe(policy, metric, &tokens, found, &mut parts));
        // Add to the totals - Purpose: Share and counts
        (parts.references, parts.tested) = (parts.references + entry.texts.len(), parts.tested + tested);
        // Add the row - Purpose: Per-input numbers
        parts.inputs.push(json!({"id": entry.id, "reference_count": measures.reference_count, "distinct_reference_count": measures.distinct_reference_count, "mean_pairwise_diversity": measures.mean_pairwise_diversity, "paraphrases_tested": tested, "paraphrases_failing": failing}));
    }
    // Return the parts - Purpose: Hand them to the builder
    parts
}

// Define a function called coverage_report_build with references, optional paraphrases, the policy and the metric - Purpose: Produce the check report
pub fn coverage_report_build(references: &[Entry], paraphrases: Option<&[Entry]>, policy: &Policy, metric: &dyn Metric) -> Outcome<Value> {
    // Conditional block: no inputs can pass no gate - Purpose: An empty file must not succeed
    if references.is_empty() { return Err(error_model_new(ErrorKind::Schema, "the references hold no inputs")); }
    // Check the text lengths - Purpose: Before any measuring
    for entries in [references, paraphrases.unwrap_or(&[])] { coverage_report_check_lengths(entries, policy.tokenizer)?; }
    // Check ids and work - Purpose: Before any scoring
    let by_id = coverage_report_check_pairs(references, paraphrases.unwrap_or(&[]), policy.tokenizer)?;
    // Walk the inputs - Purpose: Measure and probe
    let mut parts = coverage_report_walk(references, &by_id, policy, metric);
    // Compute the share - Purpose: Absent when nothing was tested
    let share = (parts.tested > 0).then(|| metrics_round(parts.failing.len() as f64 / parts.tested as f64));
    // Conditional block: apply the share limit when the policy sets one - Purpose: Nothing tested is not a pass
    if let Some(limit) = policy.maximum_failing_paraphrase_share {
        // Conditional block: choose the finding - Purpose: Untested or too many failures
        match share {
            // Arm for nothing tested - Purpose: Not a pass
            None => parts.findings.push(json!({"code": "no_paraphrases_tested"})),
            // Arm for too many failures - Purpose: Fail the gate
            Some(value) if value > limit => parts.findings.push(json!({"code": "failing_paraphrase_share_above_limit", "value": value, "limit": limit})),
            // Arm for an acceptable share - Purpose: No finding
            Some(_) => {}
        }
    }
    // Decide the result - Purpose: Passed only without findings
    let result = if parts.findings.is_empty() { "passed" } else { "failed" };
    // Return the report - Purpose: One open format document
    Ok(json!({
        // Member report_kind - Purpose: Part of the report document
        "report_kind": "coverage_check",
        // Member tool - Purpose: Part of the report document
        "tool": coverage_report_tool(),
        // Member metric - Purpose: Part of the report document
        "metric": {"name": metric.metrics_name(), "implementation_version": METRICS_IMPLEMENTATION_VERSION, "tokenizer": tokenization_name(policy.tokenizer)},
        // Member policy - Purpose: Part of the report document
        "policy": {"score_threshold": policy.score_threshold, "minimum_references": policy.minimum_references, "diversity_minimum": policy.diversity_minimum, "diversity_maximum": policy.diversity_maximum, "minimum_tokens_for_diversity": policy.minimum_tokens_for_diversity, "maximum_failing_paraphrase_share": policy.maximum_failing_paraphrase_share},
        // Member totals - Purpose: Part of the report document
        "totals": {"inputs": references.len(), "references": parts.references, "paraphrases_tested": parts.tested, "paraphrases_failing": parts.failing.len(), "failing_share": share},
        // Member inputs - Purpose: Part of the report document
        "inputs": parts.inputs,
        // Member failing_paraphrases - Purpose: Part of the report document
        "failing_paraphrases": parts.failing,
        // Member findings - Purpose: Part of the report document
        "findings": parts.findings,
        // Member notices - Purpose: Part of the report document
        "notices": parts.notices,
        // Member result - Purpose: Part of the report document
        "result": result,
    }))
}

// Define a function called coverage_report_count with references - Purpose: Counts and diversity without a policy
pub fn coverage_report_count(references: &[Entry]) -> Outcome<Value> {
    // Conditional block: refuse an empty set - Purpose: Same rule as check
    if references.is_empty() { return Err(error_model_new(ErrorKind::Schema, "the references hold no inputs")); }
    // Check the text lengths - Purpose: Same limit as check
    coverage_report_check_lengths(references, Tokenizer::Words)?;
    // Start the collections - Purpose: Rows, notices and totals
    let (mut rows, mut notices, mut total, mut thin) = (Vec::new(), Vec::new(), 0, 0);
    // Loop block: measure each input - Purpose: One row each
    for entry in references {
        // Measure the references - Purpose: Words tokenizer and default length rule
        let measures = reference_measures_measure(&coverage_report_tokens(&entry.texts, Tokenizer::Words), COUNT_MINIMUM_TOKENS);
        // Keep the notices - Purpose: Never skip silently
        notices.extend(coverage_report_notes(&entry.id, &measures));
        // Add to the totals - Purpose: References and narrow inputs
        (total, thin) = (total + measures.reference_count, thin + usize::from(measures.distinct_reference_count < 2));
        // Add the row - Purpose: Per-input numbers
        rows.push(json!({"id": entry.id, "reference_count": measures.reference_count, "distinct_reference_count": measures.distinct_reference_count, "mean_pairwise_diversity": measures.mean_pairwise_diversity}));
    }
    // Return the report - Purpose: One open format document
    Ok(json!({
        // Member report_kind - Purpose: Part of the report document
        "report_kind": "reference_count",
        // Member tool - Purpose: Part of the report document
        "tool": coverage_report_tool(),
        // Member tokenizer - Purpose: Part of the report document
        "tokenizer": tokenization_name(Tokenizer::Words),
        // Member minimum_tokens_for_diversity - Purpose: Part of the report document
        "minimum_tokens_for_diversity": COUNT_MINIMUM_TOKENS,
        // Member totals - Purpose: Part of the report document
        "totals": {"inputs": references.len(), "references": total, "inputs_with_fewer_than_two_distinct_references": thin},
        // Member inputs - Purpose: Part of the report document
        "inputs": rows,
        // Member notices - Purpose: Part of the report document
        "notices": notices,
    }))
}
