// Allow unused helpers - Purpose: Each test file uses its own part of this module
#![allow(dead_code)]
// Import the error types - Purpose: The fake storage reports the same errors as the real one
use reference_coverage_probe::error_model::{error_model_new, ErrorKind, Outcome};
// Import the storage trait - Purpose: The fake stands in for it
use reference_coverage_probe::storage_adapter::Storage;
// Import the command entry - Purpose: Run whole commands
use reference_coverage_probe::command_line::command_line_execute;
// Import interior mutability - Purpose: The fake records calls through a shared reference
use std::cell::RefCell;
// Import the ordered map - Purpose: Hold the fake files
use std::collections::BTreeMap;

// Define the structure called FakeStorage - Purpose: A London School stand-in that records every call
#[derive(Default)]
// Define the public structure called FakeStorage - Purpose: Tests build it
pub struct FakeStorage {
    // Field holding the files - Purpose: What can be read
    pub files: RefCell<BTreeMap<String, Vec<u8>>>,
    // Field holding the call log - Purpose: What was asked, in order
    pub calls: RefCell<Vec<String>>,
}

// Implement helpers - Purpose: Keep tests short
impl FakeStorage {
    // Define a function called with a list of files - Purpose: Build a fake holding them
    pub fn with(files: &[(&str, &str)]) -> FakeStorage {
        // Create the fake - Purpose: Start empty
        let fake = FakeStorage::default();
        // Loop block: for each file, store it - Purpose: Seed the fake
        for (name, text) in files { fake.files.borrow_mut().insert(name.to_string(), text.as_bytes().to_vec()); }
        // Return the fake - Purpose: Hand it to the test
        fake
    }
}

// Implement the trait - Purpose: Record and answer
impl Storage for FakeStorage {
    // Define reading - Purpose: Log the call and return the stored bytes
    fn storage_adapter_read(&self, location: &str, _limit: u64) -> Outcome<Vec<u8>> {
        // Record the call - Purpose: Tests check the order
        self.calls.borrow_mut().push(format!("read {location}"));
        // Return the bytes or a location error - Purpose: Behave like a missing file
        self.files.borrow().get(location).cloned().ok_or_else(|| error_model_new(ErrorKind::Location, format!("cannot read {location}")))
    }
    // Define writing - Purpose: Log the call and keep the bytes
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Record the call - Purpose: Tests check the order
        self.calls.borrow_mut().push(format!("write {location}"));
        // Keep the bytes - Purpose: Tests read them back
        self.files.borrow_mut().insert(location.to_string(), bytes.to_vec());
        // Return success - Purpose: The fake never fails a write
        Ok(())
    }
}

// Define a function called run with a storage and arguments - Purpose: Execute a command and capture both streams
pub fn run(storage: &dyn Storage, arguments: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: The first item is the program name
    let list: Vec<String> = std::iter::once("reference_coverage_probe").chain(arguments.iter().copied()).map(String::from).collect();
    // Create the two streams - Purpose: Capture output
    let (mut out, mut err) = (Vec::new(), Vec::new());
    // Run the command - Purpose: Same entry as the program
    let code = command_line_execute(&list, storage, &mut out, &mut err);
    // Return the code and texts - Purpose: Tests inspect them
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

// Define constant text called REFERENCES - Purpose: One wide input and one narrow input
pub const REFERENCES: &str = r#"{"inputs":[{"id":"wide","references":["the cat sat on the mat","a feline rested upon a rug"]},{"id":"narrow","references":["fresh bread baked daily"]}]}"#;
// Define constant text called PARAPHRASES - Purpose: One matching and one differently worded answer
pub const PARAPHRASES: &str = r#"{"inputs":[{"id":"narrow","paraphrases":["daily baked fresh bread","loaves straight out of the oven every morning"]}]}"#;
// Define constant text called POLICY - Purpose: Ask for two references and allow a quarter to fail
pub const POLICY: &str = r#"{"metric":"rouge_l","score_threshold":0.5,"minimum_references":2,"maximum_failing_paraphrase_share":0.25}"#;
