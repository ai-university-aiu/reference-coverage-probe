// Import the path type - Purpose: Walk the case folders
use std::path::PathBuf;
// Import the process type - Purpose: Run the built program
use std::process::Command;

// Mark the next function as a test - Purpose: Run it
#[test]
// Define a test called every_conformance_case_matches_byte_for_byte - Purpose: The shared contract of the tool
fn every_conformance_case_matches_byte_for_byte() {
    // Find the cases folder - Purpose: Relative to the crate
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("conformance");
    // Collect the case folders - Purpose: Sorted order
    let mut cases: Vec<PathBuf> = std::fs::read_dir(root.join("cases")).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Stable report
    cases.sort();
    // Check there are cases - Purpose: An empty folder must not pass
    assert!(cases.len() >= 10, "only {} cases", cases.len());
    // Loop block: for each case, run and compare - Purpose: Exit code and standard output
    for case in cases {
        // Read the arguments - Purpose: One argument per line
        let arguments = std::fs::read_to_string(case.join("arguments.txt")).unwrap();
        // Run the program inside the inputs folder - Purpose: Relative paths keep output location independent
        let output = Command::new(env!("CARGO_BIN_EXE_reference_coverage_probe")).args(arguments.lines()).current_dir(root.join("inputs")).output().unwrap();
        // Read the expected code - Purpose: Compare
        let code: i32 = std::fs::read_to_string(case.join("exit_code.txt")).unwrap().trim().parse().unwrap();
        // Check the code - Purpose: Documented exit
        assert_eq!(output.status.code(), Some(code), "{}: {}", case.display(), String::from_utf8_lossy(&output.stderr));
        // Check the output - Purpose: Byte for byte
        assert_eq!(String::from_utf8(output.stdout).unwrap(), std::fs::read_to_string(case.join("expected_output.txt")).unwrap(), "{}", case.display());
    }
}
