// Import the formatting traits - Purpose: Let errors print as short messages
use std::fmt;

// Derive the usual traits for the kind - Purpose: Allow comparing and printing
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Define the enumeration called ErrorKind - Purpose: A closed list so every failure has one exit code
pub enum ErrorKind {
    // Variant for bad settings or command lines - Purpose: The user can fix the configuration
    Configuration,
    // Variant for documents of the wrong shape - Purpose: The user can fix the document
    Schema,
    // Variant for content that cannot be read - Purpose: The input is damaged
    Input,
    // Variant for places that cannot be opened - Purpose: The address is wrong or unreachable
    Location,
    // Variant for faults of the tool itself - Purpose: Separate bugs from user mistakes
    Internal,
}

// Derive the usual traits for the error - Purpose: Let tests print and copy it
#[derive(Clone, Debug)]
// Define the structure called ProbeError - Purpose: Carry a kind and one plain sentence
pub struct ProbeError {
    // Field holding the kind - Purpose: Decide the exit code
    pub kind: ErrorKind,
    // Field holding the message - Purpose: Tell the user what to fix
    pub message: String,
}

// Define the alias called Outcome - Purpose: Shorten every fallible signature
pub type Outcome<T> = Result<T, ProbeError>;

// Define a function called error_model_new with a kind and a message - Purpose: Build every error in one place
pub fn error_model_new(kind: ErrorKind, message: impl Into<String>) -> ProbeError {
    // Return the error - Purpose: Hand it to the caller
    ProbeError { kind, message: message.into() }
}

// Define a function called error_model_exit_code with a kind - Purpose: Hold the only mapping from errors to exit codes
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Conditional block: choose by kind - Purpose: Follow the Specification table
    match kind {
        // Arm for configuration and schema errors - Purpose: Exit code two
        ErrorKind::Configuration | ErrorKind::Schema => 2,
        // Arm for input and location errors - Purpose: Exit code three
        ErrorKind::Input | ErrorKind::Location => 3,
        // Arm for internal errors - Purpose: Exit code four
        ErrorKind::Internal => 4,
    }
}

// Implement display for the error - Purpose: Print only the message and never a stack trace
impl fmt::Display for ProbeError {
    // Define the format function - Purpose: Satisfy the Display trait
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        // Write the message - Purpose: One short line
        formatter.write_str(&self.message)
    }
}
