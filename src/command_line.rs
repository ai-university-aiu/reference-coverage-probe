// Import the report builders - Purpose: The work of check and count
use crate::coverage_report::{coverage_report_build, coverage_report_count};
// Import the error helpers - Purpose: Exit codes and configuration errors
use crate::error_model::{error_model_exit_code, error_model_new, ErrorKind, Outcome};
// Import the input readers - Purpose: Check documents
use crate::input_documents::{input_documents_parse, input_documents_read_entries, input_documents_read_policy, Entry, MAXIMUM_FILE_BYTES};
// Import the storage seam - Purpose: All files go through it
use crate::storage_adapter::Storage;
// Import the renderer - Purpose: The text format
use crate::text_report::text_report_render;
// Import the argument parser - Purpose: Read the command line
use clap::{Parser, Subcommand, ValueEnum};
// Import the JSON type - Purpose: Reports
use serde_json::Value;
// Import writing - Purpose: Output streams
use std::io::Write;

// State the limit for saved reports - Purpose: A report can be larger than its inputs
const MAXIMUM_REPORT_BYTES: u64 = 200_000_000;

// Derive the argument choices - Purpose: Two output forms
#[derive(Clone, Copy, ValueEnum)]
// Define the enumeration called OutputFormat - Purpose: JSON for programs, text for people
enum OutputFormat {
    // Variant for JSON - Purpose: The default
    Json,
    // Variant for text - Purpose: Reading
    Text,
}

// Derive the parser - Purpose: Build the command line from the structure
#[derive(Parser)]
// Name the program - Purpose: Help and version text
#[command(name = "reference_coverage_probe", version, about = "Checks whether the reference answers of an evaluation set are wide enough.")]
// Define the structure called Arguments - Purpose: The whole command line
struct Arguments {
    // Mark the subcommand - Purpose: One command per run
    #[command(subcommand)]
    // Field holding the command - Purpose: Which work to do
    command: Command,
}

// Derive the subcommands - Purpose: The three commands of the Specification
#[derive(Subcommand)]
// Use the exact names - Purpose: Match the documented contract
#[command(rename_all = "snake_case")]
// Define the enumeration called Command - Purpose: One variant each
enum Command {
    // Describe the check command - Purpose: Shown in help
    /// Run the gate on references and known-good paraphrases.
    // Variant for check - Purpose: The gate
    Check {
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the references location - Purpose: Required
        references: String,
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the paraphrases location - Purpose: Required only when the policy limits the failing share
        paraphrases: Option<String>,
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the policy location - Purpose: Required
        policy: String,
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the output location - Purpose: Standard output when absent
        out: Option<String>,
        // Mark the flag - Purpose: Default JSON
        #[arg(long, value_enum, default_value = "json")]
        // Field holding the format - Purpose: Output form
        format: OutputFormat,
    },
    // Describe the count command - Purpose: Shown in help
    /// Count references and measure their diversity.
    // Variant for count - Purpose: Numbers only
    Count {
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the references location - Purpose: Required
        references: String,
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the output location - Purpose: Standard output when absent
        out: Option<String>,
        // Mark the flag - Purpose: Default JSON
        #[arg(long, value_enum, default_value = "json")]
        // Field holding the format - Purpose: Output form
        format: OutputFormat,
    },
    // Describe the report command - Purpose: Shown in help
    /// Print a saved report.
    // Variant for report - Purpose: Rendering
    Report {
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the report location - Purpose: Required
        input: String,
        // Mark the flag - Purpose: Long name only
        #[arg(long)]
        // Field holding the output location - Purpose: Standard output when absent
        out: Option<String>,
        // Mark the flag - Purpose: Default text
        #[arg(long, value_enum, default_value = "text")]
        // Field holding the format - Purpose: Output form
        format: OutputFormat,
    },
}

// Define the structure called Finished - Purpose: What a command wants written
struct Finished {
    // Field holding the document - Purpose: The report
    report: Value,
    // Field holding the format - Purpose: How to print it
    format: OutputFormat,
    // Field holding the output location - Purpose: Where to print it
    out: Option<String>,
    // Field holding the exit code - Purpose: One when the gate failed
    code: i32,
}

// Define a function called command_line_read_entries with storage, a location and the list member - Purpose: Read references or paraphrases
fn command_line_read_entries(storage: &dyn Storage, location: &str, member: &str) -> Outcome<Vec<Entry>> {
    // Fetch the bytes - Purpose: Bounded read
    let bytes = storage.storage_adapter_read(location, MAXIMUM_FILE_BYTES)?;
    // Return the checked entries - Purpose: The ending chooses the line form
    input_documents_read_entries(&bytes, location.ends_with(".jsonl"), member, location)
}

// Define a function called command_line_check with storage and the three locations - Purpose: Read the policy first, then the data
fn command_line_check(storage: &dyn Storage, references: &str, paraphrases: Option<&str>, policy: &str) -> Outcome<Value> {
    // Read the policy - Purpose: A broken policy stops before any data
    let rules = input_documents_read_policy(&storage.storage_adapter_read(policy, MAXIMUM_FILE_BYTES)?, policy)?;
    // Conditional block: a share limit needs paraphrases - Purpose: Never pass a check that was not run
    if rules.maximum_failing_paraphrase_share.is_some() && paraphrases.is_none() { return Err(error_model_new(ErrorKind::Configuration, "the policy limits the failing paraphrase share, so --paraphrases is required")); }
    // Read the references - Purpose: The evaluation set
    let entries = command_line_read_entries(storage, references, "references")?;
    // Read the paraphrases when given - Purpose: Known-good answers
    let good = paraphrases.map(|location| command_line_read_entries(storage, location, "paraphrases")).transpose()?;
    // Build the report - Purpose: Measure and judge
    coverage_report_build(&entries, good.as_deref(), &rules, &rules.metric)
}

// Define a function called command_line_run with storage and a command - Purpose: Do the work of one command
fn command_line_run(storage: &dyn Storage, command: Command) -> Outcome<Finished> {
    // Conditional block: choose the command - Purpose: One arm each
    match command {
        // Arm for check - Purpose: Exit one when the gate fails
        Command::Check { references, paraphrases, policy, out, format } => {
            // Build the report - Purpose: The gate
            let report = command_line_check(storage, &references, paraphrases.as_deref(), &policy)?;
            // Choose the code - Purpose: Follow the result
            let code = i32::from(report["result"] != "passed");
            // Return the work - Purpose: Written by the caller
            Ok(Finished { report, format, out, code })
        }
        // Arm for count - Purpose: Always zero when readable
        Command::Count { references, out, format } => Ok(Finished { report: coverage_report_count(&command_line_read_entries(storage, &references, "references")?)?, format, out, code: 0 }),
        // Arm for report - Purpose: Rendering succeeds whatever the saved result
        Command::Report { input, out, format } => {
            // Read the saved report - Purpose: Larger limit than inputs
            let report = input_documents_parse(&storage.storage_adapter_read(&input, MAXIMUM_REPORT_BYTES)?, &input)?;
            // Check that it is a report - Purpose: Both formats refuse other documents
            text_report_render(&report)?;
            // Return the work - Purpose: Written by the caller
            Ok(Finished { report, format, out, code: 0 })
        }
    }
}

// Define a function called command_line_write with storage, the work and the output stream - Purpose: Print in the chosen form
fn command_line_write(storage: &dyn Storage, finished: &Finished, out: &mut dyn Write) -> Outcome<()> {
    // Format the document - Purpose: Pretty JSON or plain text
    let text = match finished.format {
        // Arm for JSON - Purpose: Indented with a final line break
        OutputFormat::Json => format!("{}\n", serde_json::to_string_pretty(&finished.report).map_err(|_| error_model_new(ErrorKind::Internal, "the report could not be written as JSON"))?),
        // Arm for text - Purpose: The readable form
        OutputFormat::Text => text_report_render(&finished.report)?,
    };
    // Conditional block: write to the location or the stream - Purpose: The out flag decides
    match &finished.out {
        // Arm for a location - Purpose: Write through the storage seam
        Some(location) => storage.storage_adapter_write(location, text.as_bytes()),
        // Arm for no location - Purpose: Standard output
        None => out.write_all(text.as_bytes()).map_err(|_| error_model_new(ErrorKind::Location, "cannot write to standard output")),
    }
}

// Define a function called command_line_execute with arguments, storage and both streams - Purpose: The whole program as a testable function
pub fn command_line_execute(arguments: &[String], storage: &dyn Storage, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    // Parse the arguments - Purpose: Help and version succeed, mistakes are configuration errors
    let parsed = match Arguments::try_parse_from(arguments) {
        // Arm for a good command line - Purpose: Continue
        Ok(parsed) => parsed,
        // Arm for a problem - Purpose: Report it and stop
        Err(problem) => {
            // Choose the stream - Purpose: Help goes to standard output
            let (stream, code): (&mut dyn Write, i32) = if problem.use_stderr() { (err, 2) } else { (out, 0) };
            // Print the message - Purpose: A closed stream changes nothing
            let _ = write!(stream, "{problem}");
            // Return the code - Purpose: Documented exit
            return code;
        }
    };
    // Run and write - Purpose: One error path
    match command_line_run(storage, parsed.command).and_then(|finished| command_line_write(storage, &finished, out).map(|()| finished.code)) {
        // Arm for success - Purpose: Return the command code
        Ok(code) => code,
        // Arm for a problem - Purpose: Report it and stop
        Err(problem) => {
            // Print the message - Purpose: One plain sentence
            let _ = writeln!(err, "error: {problem}");
            // Return the code - Purpose: By error kind
            error_model_exit_code(problem.kind)
        }
    }
}
