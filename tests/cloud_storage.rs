// Build these tests only with a cloud feature - Purpose: The default build has no cloud code
#![cfg(feature = "cloud_storage")]
// Load the shared helpers - Purpose: Fixtures and command runner
mod common;
// Import the helpers - Purpose: Run commands
use common::*;
// Import the adapter - Purpose: Unit under test
use reference_coverage_probe::cloud_storage::{CloudStorage, CloudStoreFactory};
// Import the error model - Purpose: Check exit codes
use reference_coverage_probe::error_model::{error_model_exit_code, Outcome};
// Import the location type - Purpose: The factory receives it
use reference_coverage_probe::location::ParsedLocation;
// Import the storage trait - Purpose: Same door as the core
use reference_coverage_probe::storage_adapter::Storage;
// Import the in-memory store - Purpose: A stand-in for a real platform
use object_store::{memory::InMemory, ObjectStore};
// Import shared pointers and locks - Purpose: Share the store and record calls
use std::sync::{Arc, Mutex};

// Define the structure called MemoryFactory - Purpose: A London School stand-in that records which container was opened
struct MemoryFactory { store: Arc<InMemory>, opened: Arc<Mutex<Vec<String>>> }

// Implement the factory - Purpose: Record and answer
impl CloudStoreFactory for MemoryFactory {
    // Define opening - Purpose: Log the container
    fn cloud_storage_open_store(&self, location: &ParsedLocation) -> Outcome<Arc<dyn ObjectStore>> {
        // Record the call - Purpose: Tests check it
        self.opened.lock().unwrap().push(format!("{:?} {} {}", location.platform, location.container, location.account));
        // Return the shared store - Purpose: Holds the objects
        Ok(self.store.clone())
    }
}

// Define a function called memory_storage - Purpose: Build the adapter over the stand-in
fn memory_storage() -> (CloudStorage, Arc<Mutex<Vec<String>>>) {
    // Create the log - Purpose: Shared with the factory
    let opened = Arc::new(Mutex::new(Vec::new()));
    // Return the adapter and the log - Purpose: Tests use both
    (CloudStorage::cloud_storage_new(Box::new(MemoryFactory { store: Arc::new(InMemory::new()), opened: opened.clone() })), opened)
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called each_address_form_opens_its_container_once - Purpose: Fix the conversation with the factory
fn each_address_form_opens_its_container_once() {
    // Build the adapter - Purpose: Stand-in store
    let (storage, opened) = memory_storage();
    // Write and read one object per form - Purpose: All three platforms
    for address in ["gs://one/a", "s3://two/a", "abfss://three@acct.dfs.core.windows.net/a"] {
        // Write it - Purpose: Seed
        storage.storage_adapter_write(address, b"xyz").unwrap();
        // Read it back - Purpose: Same bytes
        assert_eq!(storage.storage_adapter_read(address, 3).unwrap(), b"xyz");
    }
    // Check the calls - Purpose: One opening per container, with the account
    assert_eq!(*opened.lock().unwrap(), ["GoogleCloud one ", "AmazonWebServices two ", "MicrosoftAzure three acct"]);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called limits_missing_objects_and_local_paths_behave - Purpose: Same codes as the local adapter
fn limits_missing_objects_and_local_paths_behave() {
    // Build the adapter - Purpose: Stand-in store
    let (storage, opened) = memory_storage();
    // Seed an object - Purpose: Four bytes
    storage.storage_adapter_write("s3://b/four", b"four").unwrap();
    // Check the size limit - Purpose: Too large is exit two
    assert_eq!(error_model_exit_code(storage.storage_adapter_read("s3://b/four", 3).unwrap_err().kind), 2);
    // Check a missing object - Purpose: Exit three
    assert_eq!(error_model_exit_code(storage.storage_adapter_read("s3://b/none", 3).unwrap_err().kind), 3);
    // Check a local path - Purpose: No store is opened for it
    assert_eq!(error_model_exit_code(storage.storage_adapter_read("/no/such/file", 3).unwrap_err().kind), 3);
    // Check the calls - Purpose: Only the one container
    assert_eq!(opened.lock().unwrap().len(), 1);
}

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called a_whole_check_runs_from_cloud_addresses - Purpose: The core does not care where files live
fn a_whole_check_runs_from_cloud_addresses() {
    // Build the adapter - Purpose: Stand-in store
    let (storage, _) = memory_storage();
    // Seed the objects - Purpose: Three inputs
    for (address, text) in [("s3://b/r", REFERENCES), ("gs://b/g", PARAPHRASES), ("abfss://c/p", POLICY)] { storage.storage_adapter_write(address, text.as_bytes()).unwrap(); }
    // Run the check with a cloud output - Purpose: End to end
    let (code, _, err) = run(&storage, &["check", "--references", "s3://b/r", "--paraphrases", "gs://b/g", "--policy", "abfss://c/p", "--out", "s3://b/out"]);
    // Check the gate - Purpose: Same result as local
    assert_eq!(code, 1, "{err}");
    // Read the report back - Purpose: It was written
    assert!(String::from_utf8(storage.storage_adapter_read("s3://b/out", 1_000_000).unwrap()).unwrap().contains("too_few_references"));
}
