// Import the error helpers - Purpose: Report wrong documents
use crate::error_model::{error_model_new, ErrorKind, Outcome, ProbeError};
// Import the metric names - Purpose: The policy chooses one
use crate::metrics::{Metric, MetricKind};
// Import the strict check - Purpose: Repeated keys are refused
use crate::strict_json_checking::strict_json_checking_check_bytes;
// Import the tokenizers - Purpose: The policy chooses one
use crate::tokenization::{tokenization_name, Tokenizer};
// Import the JSON types - Purpose: Check shapes by hand
use serde_json::{Map, Value};

// State the file size limit - Purpose: Bound memory
pub const MAXIMUM_FILE_BYTES: u64 = 20_000_000;
// State the input limit - Purpose: Bound work
const MAXIMUM_INPUTS: usize = 100_000;
// State the per-input limit - Purpose: Bound pairs
const MAXIMUM_TEXTS: usize = 200;
// State the text length limit - Purpose: Bound the subsequence table, applied after the tokenizer is known
pub const MAXIMUM_TOKENS: usize = 2_000;

// Derive the usual traits - Purpose: Allow comparing and printing
#[derive(Clone, Debug, PartialEq)]
// Define the structure called Entry - Purpose: One input and its texts
pub struct Entry {
    // Field holding the identifier - Purpose: Name the input in reports
    pub id: String,
    // Field holding the texts - Purpose: References or paraphrases
    pub texts: Vec<String>,
}

// Derive the usual traits - Purpose: Allow printing
#[derive(Clone, Debug)]
// Define the structure called Policy - Purpose: The rules of the gate
pub struct Policy {
    // Field holding the metric - Purpose: How paraphrases are scored
    pub metric: MetricKind,
    // Field holding the tokenizer - Purpose: How text is cut
    pub tokenizer: Tokenizer,
    // Field holding the threshold - Purpose: Below it a paraphrase fails
    pub score_threshold: f64,
    // Field holding the minimum count - Purpose: Distinct references needed
    pub minimum_references: u64,
    // Field holding the lower bound - Purpose: References too alike
    pub diversity_minimum: f64,
    // Field holding the upper bound - Purpose: References unrelated
    pub diversity_maximum: f64,
    // Field holding the short length rule - Purpose: Skip very short answers
    pub minimum_tokens_for_diversity: u64,
    // Field holding the failing share limit - Purpose: Absent means only reported
    pub maximum_failing_paraphrase_share: Option<f64>,
}

// Define a function called input_documents_wrong with a file name and a reason - Purpose: One form of schema error
fn input_documents_wrong(name: &str, reason: impl std::fmt::Display) -> ProbeError {
    // Return the error - Purpose: Exit code two
    error_model_new(ErrorKind::Schema, format!("{name}: {reason}"))
}

// Define a function called input_documents_parse with bytes and a file name - Purpose: Turn one JSON document into a value
pub fn input_documents_parse(bytes: &[u8], name: &str) -> Outcome<Value> {
    // Refuse repeated keys - Purpose: A repeat hides one of two values
    strict_json_checking_check_bytes(bytes).map_err(|reason| input_documents_wrong(name, reason))?;
    // Parse the document - Purpose: Damaged text is unreadable input
    serde_json::from_slice(bytes).map_err(|error| error_model_new(ErrorKind::Input, format!("{name}: not readable as JSON: {error}")))
}

// Define a function called input_documents_object with a value, allowed members and a file name - Purpose: Require an object with no unknown member
fn input_documents_object<'a>(value: &'a Value, allowed: &[&str], name: &str) -> Outcome<&'a Map<String, Value>> {
    // Require an object - Purpose: A list must not stand in for one
    let object = value.as_object().ok_or_else(|| input_documents_wrong(name, "an object was expected"))?;
    // Conditional block: refuse unknown members - Purpose: A misspelled rule must not be ignored
    if let Some(key) = object.keys().find(|key| !allowed.contains(&key.as_str())) { return Err(input_documents_wrong(name, format!("unknown member {key:?}"))); }
    // Return the object - Purpose: Hand it to the caller
    Ok(object)
}

// Define a function called input_documents_entry with a value, the list member and a file name - Purpose: Check one entry
fn input_documents_entry(value: &Value, member: &str, name: &str) -> Outcome<Entry> {
    // Require the two members only - Purpose: Strict shape
    let object = input_documents_object(value, &["id", member], name)?;
    // Read the identifier - Purpose: It must be non-empty text
    let id = object.get("id").and_then(Value::as_str).filter(|id| !id.is_empty()).ok_or_else(|| input_documents_wrong(name, "every entry needs a non-empty text id"))?;
    // Read the list - Purpose: It must be a list
    let list = object.get(member).and_then(Value::as_array).ok_or_else(|| input_documents_wrong(name, format!("input {id:?} needs a list named {member}")))?;
    // Conditional block: refuse too many texts - Purpose: Bound work
    if list.len() > MAXIMUM_TEXTS { return Err(input_documents_wrong(name, format!("input {id:?} has more than {MAXIMUM_TEXTS} {member}"))); }
    // Collect the texts - Purpose: Every item must be text
    let texts = list.iter().map(|item| item.as_str().map(str::to_string)).collect::<Option<Vec<_>>>().ok_or_else(|| input_documents_wrong(name, format!("every item of {member} must be text")))?;
    // Return the entry - Purpose: Hand it to the caller
    Ok(Entry { id: id.to_string(), texts })
}

// Define a function called input_documents_values with bytes, the line form flag and a file name - Purpose: Get the raw entries from either file form
fn input_documents_values(bytes: &[u8], lines: bool, name: &str) -> Outcome<Vec<Value>> {
    // Conditional block: one entry per line - Purpose: The line form
    if lines { return bytes.split(|byte| *byte == b'\n').enumerate().filter(|(_, line)| !line.trim_ascii().is_empty()).map(|(number, line)| input_documents_parse(line, &format!("{name} line {}", number + 1))).collect(); }
    // Parse the whole document - Purpose: The object form
    let mut document = input_documents_parse(bytes, name)?;
    // Require the one member - Purpose: Strict shape
    input_documents_object(&document, &["inputs"], name)?;
    // Take the list - Purpose: It must be a list
    match document["inputs"].take() { Value::Array(list) => Ok(list), _ => Err(input_documents_wrong(name, "the member inputs must be a list")) }
}

// Define a function called input_documents_read_entries with bytes, the line form flag, the list member and a file name - Purpose: Read references or paraphrases
pub fn input_documents_read_entries(bytes: &[u8], lines: bool, member: &str, name: &str) -> Outcome<Vec<Entry>> {
    // Get the raw entries - Purpose: Either form
    let values = input_documents_values(bytes, lines, name)?;
    // Conditional block: refuse too many inputs - Purpose: Bound work
    if values.len() > MAXIMUM_INPUTS { return Err(input_documents_wrong(name, format!("more than {MAXIMUM_INPUTS} inputs"))); }
    // Conditional block: an evaluation set with no inputs is refused - Purpose: A gate over nothing must not pass
    if values.is_empty() && member == "references" { return Err(input_documents_wrong(name, "the references hold no inputs")); }
    // Check each entry - Purpose: Strict shapes
    let mut entries = values.iter().map(|value| input_documents_entry(value, member, name)).collect::<Outcome<Vec<_>>>()?;
    // Sort by identifier - Purpose: Output does not depend on file order
    entries.sort_by(|first, second| first.id.cmp(&second.id));
    // Conditional block: refuse a repeated identifier - Purpose: Two lists for one input are ambiguous
    if let Some(pair) = entries.windows(2).find(|pair| pair[0].id == pair[1].id) { return Err(input_documents_wrong(name, format!("the id {:?} appears twice", pair[0].id))); }
    // Return the entries - Purpose: Hand them to the caller
    Ok(entries)
}

// Define a function called input_documents_share with the object, a member, a default and a file name - Purpose: Read an optional number from zero to one
fn input_documents_share(object: &Map<String, Value>, member: &str, name: &str) -> Outcome<Option<f64>> {
    // Conditional block: an absent member is fine - Purpose: The caller applies the default
    let Some(value) = object.get(member) else { return Ok(None) };
    // Return the number when in range - Purpose: Anything else is refused
    value.as_f64().filter(|number| (0.0..=1.0).contains(number)).map(Some).ok_or_else(|| input_documents_wrong(name, format!("{member} must be a number from 0 to 1")))
}

// Define a function called input_documents_whole with the object, a member and a file name - Purpose: Read an optional whole number of one or more
fn input_documents_whole(object: &Map<String, Value>, member: &str, name: &str) -> Outcome<Option<u64>> {
    // Conditional block: an absent member is fine - Purpose: The caller applies the default
    let Some(value) = object.get(member) else { return Ok(None) };
    // Return the number when valid - Purpose: Anything else is refused
    value.as_u64().filter(|number| *number >= 1).map(Some).ok_or_else(|| input_documents_wrong(name, format!("{member} must be a whole number of 1 or more")))
}

// Define a function called input_documents_read_policy with bytes and a file name - Purpose: Read the rules of the gate
pub fn input_documents_read_policy(bytes: &[u8], name: &str) -> Outcome<Policy> {
    // Parse the document - Purpose: Strict parsing
    let document = input_documents_parse(bytes, name)?;
    // List the allowed members - Purpose: A misspelled rule must not be ignored
    let allowed = ["metric", "tokenizer", "score_threshold", "minimum_references", "diversity_minimum", "diversity_maximum", "minimum_tokens_for_diversity", "maximum_failing_paraphrase_share"];
    // Require an object - Purpose: Strict shape
    let object = input_documents_object(&document, &allowed, name)?;
    // Choose the metric - Purpose: Only built-in names
    let metric = [MetricKind::RougeOne, MetricKind::RougeLongest, MetricKind::Bleu].into_iter().find(|kind| object.get("metric").and_then(Value::as_str) == Some(kind.metrics_name())).ok_or_else(|| input_documents_wrong(name, "metric must be rouge_1, rouge_l or bleu"))?;
    // Choose the tokenizer - Purpose: Words unless stated
    let tokenizer = match object.get("tokenizer") { None => Tokenizer::Words, Some(value) => [Tokenizer::Words, Tokenizer::Characters].into_iter().find(|kind| value.as_str() == Some(tokenization_name(*kind))).ok_or_else(|| input_documents_wrong(name, "tokenizer must be words or characters"))? };
    // Build the policy - Purpose: Required members have no default
    let policy = Policy {
        // Set the field metric - Purpose: The checked value of the policy
        metric,
        // Set the field tokenizer - Purpose: The checked value of the policy
        tokenizer,
        // Set the field score_threshold - Purpose: The checked value of the policy
        score_threshold: input_documents_share(object, "score_threshold", name)?.ok_or_else(|| input_documents_wrong(name, "score_threshold is required"))?,
        // Set the field minimum_references - Purpose: The checked value of the policy
        minimum_references: input_documents_whole(object, "minimum_references", name)?.ok_or_else(|| input_documents_wrong(name, "minimum_references is required"))?,
        // Set the field diversity_minimum - Purpose: The checked value of the policy
        diversity_minimum: input_documents_share(object, "diversity_minimum", name)?.unwrap_or(0.0),
        // Set the field diversity_maximum - Purpose: The checked value of the policy
        diversity_maximum: input_documents_share(object, "diversity_maximum", name)?.unwrap_or(1.0),
        // Set the field minimum_tokens_for_diversity - Purpose: The checked value of the policy
        minimum_tokens_for_diversity: input_documents_whole(object, "minimum_tokens_for_diversity", name)?.unwrap_or(3),
        // Set the field maximum_failing_paraphrase_share - Purpose: The checked value of the policy
        maximum_failing_paraphrase_share: input_documents_share(object, "maximum_failing_paraphrase_share", name)?,
    };
    // Conditional block: the range must not be crossed - Purpose: A crossed range could never pass
    if policy.diversity_minimum > policy.diversity_maximum { return Err(input_documents_wrong(name, "diversity_minimum is above diversity_maximum")); }
    // Return the policy - Purpose: Hand it to the caller
    Ok(policy)
}
