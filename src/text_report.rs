// Import the error helpers - Purpose: Refuse documents that are not reports
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the JSON type - Purpose: Read the report
use serde_json::Value;

// Define a function called text_report_safe with a value - Purpose: Print any value without letting control characters reach the terminal
fn text_report_safe(value: &Value) -> String {
    // Take the text itself or the JSON form - Purpose: Text without quotes
    let text = value.as_str().map_or_else(|| value.to_string(), str::to_string);
    // Replace control and direction characters - Purpose: Report text cannot forge lines
    text.chars().map(|letter| if letter.is_control() || matches!(letter, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { ' ' } else { letter }).collect()
}

// Define a function called text_report_list with a report and a member - Purpose: Require a list of objects
fn text_report_list<'a>(report: &'a Value, member: &str) -> Outcome<&'a Vec<Value>> {
    // Return the list when well formed - Purpose: Anything else is not a report
    report[member].as_array().filter(|list| list.iter().all(Value::is_object)).ok_or_else(|| error_model_new(ErrorKind::Schema, format!("the report needs a list of objects named {member}")))
}

// Define a function called text_report_line with a title, an object and member names - Purpose: One line of name and value pairs
fn text_report_line(title: &str, object: &Value, members: &[&str]) -> String {
    // Collect the pairs that exist - Purpose: Absent members are left out
    let pairs: Vec<String> = members.iter().filter(|member| !object[**member].is_null()).map(|member| format!("{member} {}", text_report_safe(&object[*member]))).collect();
    // Return the line - Purpose: Readable form
    format!("{title}: {}\n", pairs.join(", "))
}

// Define a function called text_report_render with a report - Purpose: Plain text for a person
pub fn text_report_render(report: &Value) -> Outcome<String> {
    // Conditional block: only the two report kinds are rendered - Purpose: Refuse other documents
    let kind = report["report_kind"].as_str().filter(|kind| matches!(*kind, "coverage_check" | "reference_count")).ok_or_else(|| error_model_new(ErrorKind::Schema, "the input is not a report of this tool"))?;
    // Start the text - Purpose: Name the kind
    let mut text = format!("reference_coverage_probe {kind}\n");
    // Add the totals - Purpose: Overview
    text.push_str(&text_report_line("totals", &report["totals"], &["inputs", "references", "paraphrases_tested", "paraphrases_failing", "failing_share", "inputs_with_fewer_than_two_distinct_references"]));
    // Loop block: one line per input - Purpose: Per-input numbers
    for row in text_report_list(report, "inputs")? { text.push_str(&text_report_line("input", row, &["id", "reference_count", "distinct_reference_count", "mean_pairwise_diversity", "paraphrases_tested", "paraphrases_failing"])); }
    // Conditional block: check reports have more sections - Purpose: Gate details
    if kind == "coverage_check" {
        // Add the metric - Purpose: State how scores were made
        text.push_str(&text_report_line("metric", &report["metric"], &["name", "implementation_version", "tokenizer"]));
        // Loop block: one line per finding - Purpose: Why it failed
        for finding in text_report_list(report, "findings")? { text.push_str(&text_report_line("finding", finding, &["code", "id", "value", "limit"])); }
        // Loop block: one line per failing paraphrase - Purpose: For review
        for failing in text_report_list(report, "failing_paraphrases")? { text.push_str(&text_report_line("failing paraphrase", failing, &["id", "position", "score", "text"])); }
    }
    // Loop block: one line per notice - Purpose: What was skipped
    for notice in text_report_list(report, "notices")? { text.push_str(&text_report_line("notice", notice, &["code", "id", "kind", "position"])); }
    // Conditional block: end with the result - Purpose: The verdict last
    if kind == "coverage_check" {
        // Require a known result - Purpose: Never print a blank verdict
        let result = report["result"].as_str().filter(|result| matches!(*result, "passed" | "failed")).ok_or_else(|| error_model_new(ErrorKind::Schema, "the report has no result"))?;
        // Add the line - Purpose: Verdict
        text.push_str(&format!("result: {result}\n"));
    }
    // Return the text - Purpose: Hand it to the command
    Ok(text)
}
