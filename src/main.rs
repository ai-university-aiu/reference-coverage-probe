// Import the command entry - Purpose: All behavior lives in the library
use reference_coverage_probe::command_line::command_line_execute;
// Import the local adapter - Purpose: The default build
use reference_coverage_probe::storage_adapter::Storage;

// Apply the attribute below to the next item - Purpose: Default builds use local files only
#[cfg(not(feature = "cloud_storage"))]
// Define a function called main_storage - Purpose: Choose the adapter
fn main_storage() -> Box<dyn Storage> {
    // Return the local adapter - Purpose: No cloud code exists in this build
    Box::new(reference_coverage_probe::storage_adapter::LocalStorage)
}

// Apply the attribute below to the next item - Purpose: Cloud builds add the adapters
#[cfg(feature = "cloud_storage")]
// Define a function called main_storage - Purpose: Choose the adapter
fn main_storage() -> Box<dyn Storage> {
    // Return the adapter for all address forms - Purpose: Stores are opened only when used
    Box::new(reference_coverage_probe::cloud_storage::CloudStorage::cloud_storage_new(Box::new(reference_coverage_probe::cloud_storage::EnvironmentStoreFactory)))
}

// Define the program entry - Purpose: Run and exit with the documented code
fn main() {
    // Collect the arguments - Purpose: Text that is not valid Unicode is replaced and then refused as a path
    let arguments: Vec<String> = std::env::args_os().map(|argument| argument.to_string_lossy().into_owned()).collect();
    // Run the command and catch faults of the tool - Purpose: A bug exits with four
    let code = std::panic::catch_unwind(|| command_line_execute(&arguments, main_storage().as_ref(), &mut std::io::stdout(), &mut std::io::stderr())).unwrap_or(4);
    // Exit - Purpose: Report the code to the caller
    std::process::exit(code);
}
