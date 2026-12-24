// Declare the error module - Purpose: One place for error kinds and exit codes
pub mod error_model;
// Declare the strict JSON module - Purpose: Refuse repeated keys
pub mod strict_json_checking;
// Declare the location module - Purpose: Parse local and cloud addresses
pub mod location;
// Declare the storage module - Purpose: The boundary between the core and files
pub mod storage_adapter;
// Declare the input module - Purpose: Read and check the input documents
pub mod input_documents;
// Declare the tokenizer module - Purpose: Turn text into comparable units
pub mod tokenization;
// Declare the metric module - Purpose: The built-in overlap metrics
pub mod metrics;
// Declare the measure module - Purpose: Counts and diversity of one input
pub mod reference_measures;
// Declare the report module - Purpose: The gate and the report document
pub mod coverage_report;
// Declare the text module - Purpose: Plain-text rendering of reports
pub mod text_report;
// Declare the command module - Purpose: The three commands
pub mod command_line;
// Apply the attribute below to the next item - Purpose: Cloud code exists only when its feature is built
#[cfg(feature = "cloud_storage")]
// Declare the cloud module - Purpose: Optional object storage adapters
pub mod cloud_storage;
