// Load the shared helpers - Purpose: Fixtures and command runner
mod common;
// Import the helpers - Purpose: Run commands
use common::*;
// Import the error types - Purpose: Check exit codes
use reference_coverage_probe::error_model::error_model_exit_code;
// Import the input readers - Purpose: Test document checking
use reference_coverage_probe::input_documents::{input_documents_read_entries, input_documents_read_policy};
// Import the location parser - Purpose: Test address forms
use reference_coverage_probe::location::{location_parse, LocationPlatform};
// Import the metrics - Purpose: Hand-computed values
use reference_coverage_probe::metrics::{Metric, MetricKind};
// Import the measures - Purpose: Counts and diversity
use reference_coverage_probe::reference_measures::reference_measures_measure;
// Import the real local storage - Purpose: Chicago tests use real files
use reference_coverage_probe::storage_adapter::{LocalStorage, Storage};
// Import the strict check - Purpose: Repeated keys
use reference_coverage_probe::strict_json_checking::strict_json_checking_check_bytes;
// Import the tokenizer - Purpose: Split text
use reference_coverage_probe::tokenization::{tokenization_split, Tokenizer};
// Import the JSON type - Purpose: Inspect reports
use serde_json::Value;

// Define a function called words with a text - Purpose: Tokenize for metric tests
fn words(text: &str) -> Vec<String> { tokenization_split(text, Tokenizer::Words) }

// Define a function called score with a metric, a candidate and references - Purpose: Short metric calls
fn score(metric: MetricKind, candidate: &str, references: &[&str]) -> f64 {
    // Tokenize the references - Purpose: The metric takes token lists
    let lists: Vec<Vec<String>> = references.iter().map(|text| words(text)).collect();
    // Return the rounded score - Purpose: Compare with hand values
    (metric.metrics_score(&words(candidate), &lists) * 1e6).round() / 1e6
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called words_tokenizer_lowercases_and_splits_punctuation - Purpose: Fix the tokenizer rule
fn words_tokenizer_lowercases_and_splits_punctuation() {
    // Check plain punctuation - Purpose: ASCII marks separate
    assert_eq!(words("Don't STOP, now!"), ["don", "t", "stop", "now"]);
    // Check other punctuation - Purpose: Curly quotes, dashes and ideographic stops separate
    assert_eq!(words("\u{201c}Hi\u{201d}\u{2014}there\u{3002}ok\u{ff0c}go"), ["hi", "there", "ok", "go"]);
    // Check combining marks stay - Purpose: Hindi words are not cut apart
    assert_eq!(words("\u{0928}\u{092e}\u{0938}\u{094d}\u{0924}\u{0947}").len(), 1);
    // Check the characters tokenizer - Purpose: Languages without spaces
    assert_eq!(tokenization_split("\u{4f60}\u{597d}\u{3002} A", Tokenizer::Characters), ["\u{4f60}", "\u{597d}", "a"]);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called overlap_metrics_match_hand_computed_values - Purpose: Pin both ROUGE forms
fn overlap_metrics_match_hand_computed_values() {
    // Check three of four words in order - Purpose: Six sevenths
    assert_eq!(score(MetricKind::RougeLongest, "the cat sat", &["the cat sat down"]), 0.857143);
    // Check reversed order under unigrams - Purpose: Order is ignored
    assert_eq!(score(MetricKind::RougeOne, "sat cat the", &["the cat sat down"]), 0.857143);
    // Check reversed order under longest subsequence - Purpose: Order counts
    assert_eq!(score(MetricKind::RougeLongest, "sat cat the", &["the cat sat down"]), 0.285714);
    // Check the best reference wins - Purpose: Multiple references
    assert_eq!(score(MetricKind::RougeLongest, "a b", &["x y", "a b"]), 1.0);
    // Check an empty candidate - Purpose: Nothing scores nothing
    assert_eq!(score(MetricKind::RougeOne, "", &["a"]), 0.0);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called bleu_matches_hand_computed_values - Purpose: Pin clipping, smoothing and brevity
fn bleu_matches_hand_computed_values() {
    // Check identity - Purpose: A reference scores one
    assert_eq!(score(MetricKind::Bleu, "the cat sat", &["the cat sat"]), 1.0);
    // Check clipping and smoothing - Purpose: Cube root of one eighteenth
    assert_eq!(score(MetricKind::Bleu, "the the the", &["the cat"]), 0.381571);
    // Check brevity - Purpose: Exponential of minus one
    assert_eq!(score(MetricKind::Bleu, "the cat", &["the cat sat down"]), 0.367879);
    // Check no shared word - Purpose: Zero, not a smoothed value
    assert_eq!(score(MetricKind::Bleu, "dog", &["the cat"]), 0.0);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called measures_count_flag_and_measure_diversity - Purpose: Pin the reference rules
fn measures_count_flag_and_measure_diversity() {
    // Build the token lists - Purpose: One duplicate, one empty, one short
    let lists: Vec<Vec<String>> = ["a b c", "a b d", "A, B, C!", "  ", "z"].iter().map(|text| words(text)).collect();
    // Measure them - Purpose: Default minimum of three tokens
    let found = reference_measures_measure(&lists, 3);
    // Check the counts - Purpose: Duplicate and empty do not add coverage
    assert_eq!((found.reference_count, found.distinct_reference_count), (5, 3));
    // Check the diversity - Purpose: Two shared of four
    assert_eq!(found.mean_pairwise_diversity, Some(0.5));
    // Check the notices - Purpose: Every skipped item is named with its position
    assert_eq!(found.notices.iter().map(|notice| (notice.code, notice.position)).collect::<Vec<_>>(), [("duplicate_reference", Some(3)), ("empty_reference", Some(4)), ("short_reference_skipped", Some(5))]);
    // Check a single reference - Purpose: Not measured rather than zero
    let single = reference_measures_measure(&lists[..1], 3);
    // Check the result - Purpose: Named in a notice
    assert_eq!((single.mean_pairwise_diversity, single.notices[0].code), (None, "diversity_not_measured"));
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called documents_are_checked_strictly - Purpose: Refuse every wrong shape with the right code
fn documents_are_checked_strictly() {
    // Define a closure that reads and returns the exit code - Purpose: Short assertions
    let code = |text: &str| input_documents_read_entries(text.as_bytes(), false, "references", "r").map(|_| 0).unwrap_or_else(|error| error_model_exit_code(error.kind));
    // Check a good document - Purpose: Baseline
    assert_eq!(code(REFERENCES), 0);
    // Check wrong shapes - Purpose: Schema errors
    for bad in [r#"{"inputs":[]}"#, r#"[]"#, r#"{"inputs":[["a",["x"]]]}"#, r#"{"inputs":[{"id":"","references":[]}]}"#, r#"{"inputs":[{"id":"a","references":[1]}]}"#, r#"{"inputs":[{"id":"a","references":[],"extra":1}]}"#, r#"{"inputs":[{"id":"a","references":[]},{"id":"a","references":[]}]}"#, r#"{"inputs":[{"id":"a","references":[]}],"x":1}"#, r#"{"inputs":[{"id":"a","id":"b","references":[]}]}"#] { assert_eq!(code(bad), 2, "{bad}"); }
    // Check damaged text - Purpose: Unreadable input
    assert_eq!(code("{"), 3);
    // Check the line form - Purpose: One object per line with blank lines skipped, sorted by id
    let entries = input_documents_read_entries(b"{\"id\":\"b\",\"references\":[\"x\"]}\n\n{\"id\":\"a\",\"references\":[]}\n", true, "references", "r.jsonl").unwrap();
    // Check the order - Purpose: Deterministic output
    assert_eq!(entries.iter().map(|entry| entry.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    // Check the per-input limit - Purpose: Bounded work
    assert_eq!(code(&format!("{{\"inputs\":[{{\"id\":\"a\",\"references\":[{}]}}]}}", vec!["\"x\""; 201].join(","))), 2);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called policy_is_checked - Purpose: A wrong policy must never weaken the gate silently
fn policy_is_checked() {
    // Check defaults - Purpose: Optional members
    let policy = input_documents_read_policy(br#"{"metric":"bleu","score_threshold":0.3,"minimum_references":1}"#, "p").unwrap();
    // Check the values - Purpose: Documented defaults
    assert_eq!((policy.diversity_minimum, policy.diversity_maximum, policy.minimum_tokens_for_diversity, policy.maximum_failing_paraphrase_share), (0.0, 1.0, 3, None));
    // Loop block: for each bad policy, expect exit two - Purpose: Unknown, missing, out of range and crossed values
    for bad in [r#"{"metric":"x","score_threshold":0.3,"minimum_references":1}"#, r#"{"score_threshold":0.3,"minimum_references":1}"#, r#"{"metric":"bleu","score_threshold":1.3,"minimum_references":1}"#, r#"{"metric":"bleu","score_threshold":0.3,"minimum_references":0}"#, r#"{"metric":"bleu","score_threshold":0.3,"minimum_references":1,"minimum_reference":1}"#, r#"{"metric":"bleu","score_threshold":0.3,"minimum_references":1,"diversity_minimum":0.9,"diversity_maximum":0.1}"#, r#"{"metric":"bleu","score_threshold":0.3,"score_threshold":0.0,"minimum_references":1}"#] {
        // Check the code - Purpose: Schema or configuration error
        assert_eq!(input_documents_read_policy(bad.as_bytes(), "p").map(|_| 0).unwrap_or_else(|error| error_model_exit_code(error.kind)), 2, "{bad}");
    }
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called repeated_keys_are_named - Purpose: The message says which key
fn repeated_keys_are_named() {
    // Check a nested repeat - Purpose: Named with position
    assert!(strict_json_checking_check_bytes(br#"[{"a":{"b":1,"b":2}}]"#).unwrap_err().contains("\"b\""));
    // Check malformed text passes on - Purpose: The parser reports it instead
    assert!(strict_json_checking_check_bytes(br#"{"a":1,"a":"#).is_ok());
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called locations_name_four_platforms - Purpose: Portability address forms
fn locations_name_four_platforms() {
    // Check each scheme - Purpose: Platform detection
    for (text, platform) in [("a/b.json", LocationPlatform::Local), ("gs://b/o", LocationPlatform::GoogleCloud), ("s3://b/o", LocationPlatform::AmazonWebServices), ("abfss://c@a.dfs.core.windows.net/o", LocationPlatform::MicrosoftAzure)] { assert_eq!(location_parse(text).unwrap().platform, platform); }
    // Check the account - Purpose: Azure names it in the address
    assert_eq!(location_parse("abfss://c@a.dfs.core.windows.net/o").unwrap().account, "a");
    // Check refusals - Purpose: Traversal, empty container and missing object
    for bad in ["", "s3://", "s3:///o", "s3://b", "s3://b/../x", "s3://b/a//c", "s3://u@b/o", "abfss://c@evil.example/o"] { assert!(location_parse(bad).is_err(), "{bad}"); }
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called local_storage_reads_writes_and_limits - Purpose: Real files
fn local_storage_reads_writes_and_limits() {
    // Make a fresh folder - Purpose: Isolation
    let folder = std::env::temp_dir().join(format!("reference_coverage_probe_local_{}", std::process::id()));
    // Create it - Purpose: Start clean
    std::fs::create_dir_all(&folder).unwrap();
    // Name a file - Purpose: Target
    let path = folder.join("f.txt").to_string_lossy().to_string();
    // Write and read back - Purpose: Round trip
    LocalStorage.storage_adapter_write(&path, b"hello").unwrap();
    // Check the bytes - Purpose: Same content
    assert_eq!(LocalStorage.storage_adapter_read(&path, 5).unwrap(), b"hello");
    // Check the size limit - Purpose: Too large is a schema error
    assert_eq!(error_model_exit_code(LocalStorage.storage_adapter_read(&path, 4).unwrap_err().kind), 2);
    // Check a missing file - Purpose: Unreadable location
    assert_eq!(error_model_exit_code(LocalStorage.storage_adapter_read("/no/such/file", 4).unwrap_err().kind), 3);
    // Remove the folder - Purpose: Leave nothing behind
    std::fs::remove_dir_all(&folder).unwrap();
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called check_fails_the_narrow_input_and_names_the_failing_text - Purpose: The main story end to end
fn check_fails_the_narrow_input_and_names_the_failing_text() {
    // Seed the files - Purpose: One narrow input
    let storage = FakeStorage::with(&[("r", REFERENCES), ("g", PARAPHRASES), ("p", POLICY)]);
    // Run the check - Purpose: Whole command
    let (code, out, _) = run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p"]);
    // Parse the report - Purpose: Inspect it
    let report: Value = serde_json::from_str(&out).unwrap();
    // Check the gate - Purpose: Failed with exit one
    assert_eq!((code, report["result"].as_str()), (1, Some("failed")));
    // Check the findings - Purpose: Both problems are reported
    assert_eq!(report["findings"].as_array().unwrap().iter().map(|item| item["code"].as_str().unwrap()).collect::<Vec<_>>(), ["too_few_references", "failing_paraphrase_share_above_limit"]);
    // Check the failing text - Purpose: A person can review it
    assert_eq!(report["failing_paraphrases"][0]["text"], "loaves straight out of the oven every morning");
    // Check the totals - Purpose: One of two failed
    assert_eq!(report["totals"]["failing_share"], 0.5);
    // Check the metric record - Purpose: Scores can be reproduced
    assert_eq!(report["metric"]["name"], "rouge_l");
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called useless_paraphrases_cannot_pass_the_gate - Purpose: Copies of references prove nothing
fn useless_paraphrases_cannot_pass_the_gate() {
    // Seed a paraphrase that copies the reference - Purpose: It would always score one
    let storage = FakeStorage::with(&[("r", REFERENCES), ("g", r#"{"inputs":[{"id":"narrow","paraphrases":["Fresh bread baked daily."]}]}"#), ("p", r#"{"metric":"rouge_l","score_threshold":0.5,"minimum_references":1,"maximum_failing_paraphrase_share":0.5}"#)]);
    // Run the check - Purpose: Nothing is testable
    let (code, out, _) = run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p"]);
    // Check the finding - Purpose: No silent pass
    assert!(code == 1 && out.contains("no_paraphrases_tested") && out.contains("paraphrase_equals_reference"), "{out}");
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called diversity_bounds_are_enforced - Purpose: Both sides of the range
fn diversity_bounds_are_enforced() {
    // Seed nearly equal and unrelated references - Purpose: One below and one above
    let storage = FakeStorage::with(&[("r", r#"{"inputs":[{"id":"same","references":["a b c d","a b c e"]},{"id":"apart","references":["a b c","x y z"]}]}"#), ("p", r#"{"metric":"rouge_1","score_threshold":0.5,"minimum_references":2,"diversity_minimum":0.5,"diversity_maximum":0.9}"#)]);
    // Run without paraphrases - Purpose: Allowed when no share limit is set
    let (code, out, _) = run(&storage, &["check", "--references", "r", "--policy", "p"]);
    // Check both findings - Purpose: Named
    assert!(code == 1 && out.contains("diversity_below_range") && out.contains("diversity_above_range"), "{out}");
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called command_errors_use_the_documented_exit_codes - Purpose: Configuration, schema and location
fn command_errors_use_the_documented_exit_codes() {
    // Seed the files - Purpose: Include an unknown paraphrase id
    let storage = FakeStorage::with(&[("r", REFERENCES), ("p", POLICY), ("g", r#"{"inputs":[{"id":"nobody","paraphrases":["x"]}]}"#)]);
    // Check a missing paraphrases file when a limit is set - Purpose: Configuration error
    assert_eq!(run(&storage, &["check", "--references", "r", "--policy", "p"]).0, 2);
    // Check an unknown id - Purpose: Schema error
    assert_eq!(run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p"]).0, 2);
    // Check a missing file - Purpose: Unreadable location
    assert_eq!(run(&storage, &["count", "--references", "nothing"]).0, 3);
    // Check a bad command line - Purpose: Configuration error
    assert_eq!(run(&storage, &["count"]).0, 2);
    // Check help - Purpose: Success
    assert_eq!(run(&storage, &["--help"]).0, 0);
    // Check a report that is not a report - Purpose: Schema error
    assert_eq!(run(&storage, &["report", "--input", "p"]).0, 2);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called scoring_work_is_bounded - Purpose: A huge request is refused, not run
fn scoring_work_is_bounded() {
    // Build one long text - Purpose: Just under the token limit
    let long = "w ".repeat(1900);
    // Build forty distinct texts - Purpose: About five billion comparisons across both files
    let list = (0..40).map(|number| format!("\"{long}{number}\"")).collect::<Vec<_>>().join(",");
    // Build both documents - Purpose: Under the size limit, over the work limit
    let (references, paraphrases) = (format!("{{\"inputs\":[{{\"id\":\"a\",\"references\":[{list}]}}]}}"), format!("{{\"inputs\":[{{\"id\":\"a\",\"paraphrases\":[{list}]}}]}}"));
    // Seed the files - Purpose: Ordinary policy
    let storage = FakeStorage::with(&[("r", references.as_str()), ("g", paraphrases.as_str()), ("p", POLICY)]);
    // Run the check - Purpose: Refused
    let (code, _, err) = run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p"]);
    // Check the message - Purpose: Say why
    assert!(code == 2 && err.contains("work limit"), "{code} {err}");
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called count_and_text_report - Purpose: The other two commands
fn count_and_text_report() {
    // Seed the files - Purpose: Ordinary input
    let storage = FakeStorage::with(&[("r", REFERENCES), ("g", PARAPHRASES), ("p", POLICY)]);
    // Count - Purpose: Exit zero
    let (code, out, _) = run(&storage, &["count", "--references", "r"]);
    // Check the count - Purpose: One input has a single reference
    assert!(code == 0 && out.contains("\"inputs_with_fewer_than_two_distinct_references\": 1"), "{out}");
    // Save a check report - Purpose: Input for report
    run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p", "--out", "c"]);
    // Render it - Purpose: Plain text and exit zero even though it failed
    let (code, text, _) = run(&storage, &["report", "--input", "c", "--format", "text"]);
    // Check the text - Purpose: Names the result, the input and the text
    assert!(code == 0 && text.contains("result: failed") && text.contains("narrow") && text.contains("loaves straight"), "{text}");
    // Check the direct text form - Purpose: Same rendering
    assert_eq!(run(&storage, &["check", "--references", "r", "--paraphrases", "g", "--policy", "p", "--format", "text"]).1, text);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called the_token_limit_follows_the_policy_tokenizer - Purpose: One long unspaced text must not slip past the limit under the characters tokenizer
fn the_token_limit_follows_the_policy_tokenizer() {
    // Build one word of many characters - Purpose: One token as words, three thousand as characters
    let text = "a".repeat(3000);
    // Seed the files - Purpose: A characters policy and a words policy
    let storage = FakeStorage::with(&[("r", &format!("{{\"inputs\":[{{\"id\":\"a\",\"references\":[\"{text}\"]}}]}}")), ("c", r#"{"metric":"rouge_l","tokenizer":"characters","score_threshold":0.5,"minimum_references":1}"#), ("w", r#"{"metric":"rouge_l","score_threshold":0.5,"minimum_references":1}"#)]);
    // Check the characters policy refuses - Purpose: The limit counts what the metric compares
    assert_eq!(run(&storage, &["check", "--references", "r", "--policy", "c"]).0, 2);
    // Check the words policy accepts - Purpose: One word is well under the limit
    assert_eq!(run(&storage, &["check", "--references", "r", "--policy", "w"]).0, 0);
}
